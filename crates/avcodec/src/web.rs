//! The shim in a browser: the same `shim/oag_av.c` and FFmpeg, built as a
//! WebAssembly module of its own (`scripts/build-web-avcodec.sh`) that
//! `web/avcodec.js` loads into this thread's realm on the first open and keeps.
//!
//! Each call is the page's global function of the shim's name, synchronous:
//! bytes are copied into the decoder module's memory and its output copied
//! back. A handle belongs to the realm that opened it (the page or one Web
//! Worker), which is where its owner is dropped too: nothing here moves a
//! decoder between threads. See `docs/tools/web.md`, "Codecs".

use std::ffi::{CStr, c_int};

use wasm_bindgen::{JsCast, JsValue};

use crate::{Error, ffmpeg_error};

/// A handle into the realm's decoder module, never 0.
#[derive(Debug)]
pub(crate) struct Raw(u32);

fn function(name: &str) -> Option<js_sys::Function> {
    js_sys::Reflect::get(&js_sys::global(), &name.into())
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()
}

/// Calls the page's `name` (`web/avcodec.js`); a missing bridge or a throw is
/// [`Error::Unavailable`].
fn call(name: &str, args: &[JsValue]) -> Result<JsValue, Error> {
    let function = function(name)
        .ok_or_else(|| Error::Unavailable(format!("this page has no {name} (web/avcodec.js)")))?;
    let array = args.iter().collect::<js_sys::Array>();
    function
        .apply(&js_sys::global(), &array)
        .map_err(|why| Error::Unavailable(format!("{name}: {}", describe(&why))))
}

fn describe(value: &JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            value
                .dyn_ref::<js_sys::Error>()
                .map(|e| String::from(e.message()))
        })
        .unwrap_or_else(|| format!("{value:?}"))
}

/// A call whose answer is the shim's `int`.
fn int(name: &str, args: &[JsValue]) -> c_int {
    match call(name, args) {
        Ok(value) => value.as_f64().map_or(-22, |n| n as c_int),
        // EINVAL: the handle was valid when the decoder opened, so this is a
        // page that lost its bridge.
        Err(_) => -22,
    }
}

/// A copy: the game's memory is shared, and the bridge copies into the
/// decoder module's memory from an ordinary buffer.
fn bytes(data: &[u8]) -> JsValue {
    js_sys::Uint8Array::from(data).into()
}

fn name(name: &CStr) -> JsValue {
    name.to_str().unwrap_or_default().into()
}

/// What an open answered: a handle above 0, an `AVERROR` below, or a string
/// saying why the module would not load.
fn opened(value: JsValue) -> Result<Raw, Error> {
    match (value.as_f64(), value.as_string()) {
        (Some(id), _) if id >= 1.0 => Ok(Raw(id as u32)),
        (Some(code), _) => Err(ffmpeg_error("open", code as c_int)),
        (None, Some(why)) => Err(Error::Unavailable(why)),
        (None, None) => Err(Error::Unavailable(format!("an open returned {value:?}"))),
    }
}

/// Process-wide natively; here this realm's decoders, which are all C paths
/// anyway (the module is built with `--disable-asm`).
pub(crate) fn force_c_paths() {}

pub(crate) fn strerror(code: c_int) -> String {
    call("oag_av_strerror", &[code.into()])
        .ok()
        .and_then(|text| text.as_string())
        .unwrap_or_else(|| format!("error {code}"))
}

pub(crate) fn open_audio(
    codec: &CStr,
    channels: c_int,
    sample_rate: c_int,
    block_align: c_int,
    extradata: &[u8],
) -> Result<Raw, Error> {
    opened(call(
        "oag_av_open",
        &[
            name(codec),
            channels.into(),
            sample_rate.into(),
            block_align.into(),
            bytes(extradata),
        ],
    )?)
}

pub(crate) fn open_video(
    codec: &CStr,
    width: c_int,
    height: c_int,
    codec_tag: u32,
    extradata: &[u8],
    threads: c_int,
) -> Result<Raw, Error> {
    opened(call(
        "oag_av_open_video",
        &[
            name(codec),
            width.into(),
            height.into(),
            codec_tag.into(),
            bytes(extradata),
            threads.into(),
        ],
    )?)
}

pub(crate) fn send(raw: &mut Raw, data: &[u8]) -> c_int {
    int("oag_av_send", &[raw.0.into(), bytes(data)])
}

pub(crate) fn send_video(raw: &mut Raw, data: &[u8], key: bool) -> c_int {
    int(
        "oag_av_send_video",
        &[raw.0.into(), bytes(data), key.into()],
    )
}

/// The bridge answers the shim's `int` or, for a frame, its samples.
pub(crate) fn receive_audio(raw: &mut Raw, out: &mut [f32]) -> c_int {
    let Ok(value) = call("oag_av_receive_audio", &[raw.0.into(), out.len().into()]) else {
        return -22;
    };
    match value.dyn_into::<js_sys::Float32Array>() {
        Ok(samples) => {
            let n = samples.length() as usize;
            if n > out.len() {
                return -28;
            }
            samples.copy_to(&mut out[..n]);
            // Interleaved floats, so per channel is the caller's division;
            // the bridge returns its sample count per channel beside them.
            let per_channel = js_sys::Reflect::get(&samples, &"perChannel".into())
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            per_channel as c_int
        }
        Err(value) => value.as_f64().map_or(-22, |n| n as c_int),
    }
}

/// The bridge answers the shim's `int` or a picture's planes and size.
pub(crate) fn receive_video(raw: &mut Raw, out: &mut [u8]) -> (c_int, c_int, c_int) {
    let Ok(value) = call("oag_av_receive_video", &[raw.0.into(), out.len().into()]) else {
        return (-22, 0, 0);
    };
    if let Some(code) = value.as_f64() {
        return (code as c_int, 0, 0);
    }
    let field = |name: &str| js_sys::Reflect::get(&value, &name.into()).unwrap_or(JsValue::NULL);
    let Ok(planes) = field("planes").dyn_into::<js_sys::Uint8Array>() else {
        return (-22, 0, 0);
    };
    let n = planes.length() as usize;
    if n > out.len() {
        return (-28, 0, 0);
    }
    planes.copy_to(&mut out[..n]);
    let size = |name| field(name).as_f64().unwrap_or(0.0) as c_int;
    (n as c_int, size("width"), size("height"))
}

pub(crate) fn flush(raw: &mut Raw) {
    let _ = call("oag_av_flush", &[raw.0.into()]);
}

pub(crate) fn close(raw: &mut Raw) {
    let _ = call("oag_av_close", &[raw.0.into()]);
}

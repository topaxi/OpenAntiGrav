//! The shim linked into this binary: `shim/oag_av.c` over the static FFmpeg
//! libraries the build script compiled.
// An FFI is the point of this module. Every `unsafe` block says what it relies on.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int};
use std::ptr::NonNull;

use crate::{Error, ffmpeg_error};

/// Opaque to Rust: `struct oag_av` in `shim/oag_av.c`.
#[repr(C)]
struct RawDecoder {
    _private: [u8; 0],
}

// SAFETY: the signatures mirror `shim/oag_av.c`, which is compiled by this
// crate's build script against the headers of the libraries it links.
unsafe extern "C" {
    fn oag_av_force_c_paths();
    fn oag_av_strerror(err: c_int, buf: *mut c_char, len: usize);
    fn oag_av_open(
        name: *const c_char,
        channels: c_int,
        sample_rate: c_int,
        block_align: c_int,
        extradata: *const u8,
        extradata_size: c_int,
        err: *mut c_int,
    ) -> *mut RawDecoder;
    fn oag_av_send(decoder: *mut RawDecoder, data: *const u8, len: c_int) -> c_int;
    fn oag_av_receive_audio(decoder: *mut RawDecoder, out: *mut f32, cap: usize) -> c_int;
    #[allow(clippy::too_many_arguments)]
    fn oag_av_open_video(
        name: *const c_char,
        width: c_int,
        height: c_int,
        codec_tag: u32,
        extradata: *const u8,
        extradata_size: c_int,
        threads: c_int,
        err: *mut c_int,
    ) -> *mut RawDecoder;
    fn oag_av_send_video(
        decoder: *mut RawDecoder,
        data: *const u8,
        len: c_int,
        key: c_int,
    ) -> c_int;
    fn oag_av_flush(decoder: *mut RawDecoder);
    fn oag_av_receive_video(
        decoder: *mut RawDecoder,
        out: *mut u8,
        cap: usize,
        width: *mut c_int,
        height: *mut c_int,
    ) -> c_int;
    fn oag_av_close(decoder: *mut RawDecoder);
}

/// One open decoder, owned by one `AudioDecoder` or `VideoDecoder` and closed
/// by it.
#[derive(Debug)]
pub(crate) struct Raw(NonNull<RawDecoder>);

// SAFETY: the decoder is owned by one wrapper and only reached through
// `&mut self`; FFmpeg's own frame threads are internal to it.
unsafe impl Send for Raw {}

pub(crate) fn force_c_paths() {
    // SAFETY: takes no pointers; FFmpeg's flag store is atomic.
    unsafe { oag_av_force_c_paths() }
}

pub(crate) fn strerror(code: c_int) -> String {
    let mut buf = [0 as c_char; 128];
    // SAFETY: `buf` is writable for the length passed, and `av_strerror`
    // always leaves it nul-terminated.
    unsafe {
        oag_av_strerror(code, buf.as_mut_ptr(), buf.len());
        CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned()
    }
}

/// `extradata.len()` fits a `c_int`: the caller checked.
pub(crate) fn open_audio(
    name: &CStr,
    channels: c_int,
    sample_rate: c_int,
    block_align: c_int,
    extradata: &[u8],
) -> Result<Raw, Error> {
    let mut err: c_int = 0;
    // SAFETY: `name` is nul-terminated and outlives the call, `extradata`
    // is readable for its length and copied, `err` is a valid out-pointer.
    let raw = unsafe {
        oag_av_open(
            name.as_ptr(),
            channels,
            sample_rate,
            block_align,
            extradata.as_ptr(),
            extradata.len() as c_int,
            &raw mut err,
        )
    };
    NonNull::new(raw)
        .map(Raw)
        .ok_or_else(|| ffmpeg_error("open", err))
}

/// As [`open_audio`], for a picture decoder.
pub(crate) fn open_video(
    name: &CStr,
    width: c_int,
    height: c_int,
    codec_tag: u32,
    extradata: &[u8],
    threads: c_int,
) -> Result<Raw, Error> {
    let mut err: c_int = 0;
    // SAFETY: the name is nul-terminated and outlives the call, `extradata` is
    // readable for its length and copied, `err` is a valid out-pointer.
    let raw = unsafe {
        oag_av_open_video(
            name.as_ptr(),
            width,
            height,
            codec_tag,
            extradata.as_ptr(),
            extradata.len() as c_int,
            threads,
            &raw mut err,
        )
    };
    NonNull::new(raw)
        .map(Raw)
        .ok_or_else(|| ffmpeg_error("open", err))
}

/// `data.len()` fits a `c_int`: the caller checked. An empty packet is the
/// flush request.
pub(crate) fn send(raw: &mut Raw, data: &[u8]) -> c_int {
    // SAFETY: `raw` is live; the shim copies the bytes into its own padded
    // buffer before returning.
    unsafe { oag_av_send(raw.0.as_ptr(), data.as_ptr(), data.len() as c_int) }
}

/// As [`send`], marking a keyframe.
pub(crate) fn send_video(raw: &mut Raw, data: &[u8], key: bool) -> c_int {
    // SAFETY: as `send`.
    unsafe {
        oag_av_send_video(
            raw.0.as_ptr(),
            data.as_ptr(),
            data.len() as c_int,
            c_int::from(key),
        )
    }
}

pub(crate) fn receive_audio(raw: &mut Raw, out: &mut [f32]) -> c_int {
    // SAFETY: `raw` is live; `out` is writable for its length and the shim
    // refuses a frame larger than that.
    unsafe { oag_av_receive_audio(raw.0.as_ptr(), out.as_mut_ptr(), out.len()) }
}

/// The shim's return value and the picture's size.
pub(crate) fn receive_video(raw: &mut Raw, out: &mut [u8]) -> (c_int, c_int, c_int) {
    let (mut width, mut height) = (0, 0);
    // SAFETY: `raw` is live; `out` is writable for its length and the shim
    // refuses a picture that does not fit; the sizes are out-pointers.
    let written = unsafe {
        oag_av_receive_video(
            raw.0.as_ptr(),
            out.as_mut_ptr(),
            out.len(),
            &raw mut width,
            &raw mut height,
        )
    };
    (written, width, height)
}

pub(crate) fn flush(raw: &mut Raw) {
    // SAFETY: `raw` is live.
    unsafe { oag_av_flush(raw.0.as_ptr()) }
}

/// Closes a decoder; called once, from its owner's `Drop`.
pub(crate) fn close(raw: &mut Raw) {
    // SAFETY: `raw` came from an `oag_av_open*` and its owner calls this once.
    unsafe { oag_av_close(raw.0.as_ptr()) }
}

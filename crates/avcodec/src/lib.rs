//! FFmpeg's `libavcodec`, linked in process: ATRAC3+ and Bink audio
//! (`docs/formats/atrac3plus.md`, "libavcodec in process"; ADR-0101).
//!
//! Empty unless the `libavcodec` feature is on.
#![cfg(feature = "libavcodec")]
// An FFI is the point of this crate. Every `unsafe` block says what it relies on.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int};
use std::fmt;
use std::ptr::NonNull;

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
    #[cfg(feature = "stretch")]
    fn oag_av_receive_video(
        decoder: *mut RawDecoder,
        out: *mut u8,
        cap: usize,
        width: *mut c_int,
        height: *mut c_int,
    ) -> c_int;
    fn oag_av_close(decoder: *mut RawDecoder);
}

/// Whether the linked build has FFmpeg's assembly, which bit-identity with the
/// `ffmpeg` executable on x86-64 depends on. `false` only for an x86-64 build
/// made without NASM.
pub const HAS_ASSEMBLY: bool = matches!(env!("OAG_AVCODEC_X86ASM").as_bytes(), b"1");

/// Floats one `receive` may write: four times ATRAC3+'s 2,048 samples of 8 channels.
const FRAME_CAP: usize = 4 * 2048 * 8;

/// A refusal from FFmpeg or from this wrapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// FFmpeg's own error, with its `av_strerror` text.
    Ffmpeg {
        /// What was being done.
        doing: &'static str,
        /// The negative `AVERROR` value.
        code: i32,
        /// `av_strerror`'s text.
        text: String,
    },
    /// The block size is zero, or the stream is not a whole number of blocks.
    NotWholeBlocks {
        /// Bytes given.
        len: usize,
        /// Bytes per block.
        block_align: u16,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ffmpeg { doing, code, text } => write!(f, "libavcodec, {doing}: {text} ({code})"),
            Self::NotWholeBlocks { len, block_align } => {
                write!(
                    f,
                    "{len} bytes is not a whole number of {block_align}-byte blocks"
                )
            }
        }
    }
}

impl std::error::Error for Error {}

fn ffmpeg_error(doing: &'static str, code: c_int) -> Error {
    let mut buf = [0 as c_char; 128];
    // SAFETY: `buf` is writable for the length passed, and `av_strerror`
    // always leaves it nul-terminated.
    let text = unsafe {
        oag_av_strerror(code, buf.as_mut_ptr(), buf.len());
        CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned()
    };
    Error::Ffmpeg { doing, code, text }
}

/// Makes every later decoder use the C paths only, as `ffmpeg -cpuflags 0` does.
///
/// For measuring which part of a difference comes from SIMD. Process-wide.
pub fn force_c_paths() {
    // SAFETY: takes no pointers; FFmpeg's flag store is atomic.
    unsafe { oag_av_force_c_paths() }
}

/// One audio stream's decoder, fed one packet at a time.
#[derive(Debug)]
pub struct AudioDecoder {
    raw: NonNull<RawDecoder>,
    scratch: Vec<f32>,
    channels: u16,
}

impl AudioDecoder {
    /// Opens the decoder FFmpeg calls `name` (`atrac3p` is the one this trial
    /// is for; any other must be among the build's `--enable-decoder`s).
    ///
    /// # Errors
    ///
    /// A decoder the build does not carry, or a geometry it refuses.
    pub fn open(
        name: &CStr,
        channels: u16,
        sample_rate: u32,
        block_align: u16,
        extradata: &[u8],
    ) -> Result<Self, Error> {
        let mut err: c_int = 0;
        let extradata_len =
            c_int::try_from(extradata.len()).map_err(|_| ffmpeg_error("extradata", -22))?;
        // SAFETY: `name` is nul-terminated and outlives the call, `extradata`
        // is readable for its length and copied, `err` is a valid out-pointer.
        let raw = unsafe {
            oag_av_open(
                name.as_ptr(),
                c_int::from(channels),
                c_int::try_from(sample_rate).map_err(|_| ffmpeg_error("sample rate", -22))?,
                c_int::from(block_align),
                extradata.as_ptr(),
                extradata_len,
                &raw mut err,
            )
        };
        let raw = NonNull::new(raw).ok_or_else(|| ffmpeg_error("open", err))?;
        Ok(Self {
            raw,
            scratch: vec![0.0; FRAME_CAP],
            channels,
        })
    }

    /// Feeds one packet and appends the interleaved samples it yields.
    ///
    /// # Errors
    ///
    /// A packet the decoder refuses.
    pub fn decode_packet(&mut self, packet: &[u8], out: &mut Vec<f32>) -> Result<(), Error> {
        let len = c_int::try_from(packet.len()).map_err(|_| ffmpeg_error("packet size", -22))?;
        // SAFETY: `raw` is live (owned by `self`); the shim copies `len` bytes
        // of `packet` into its own padded buffer before returning. An empty
        // packet is the flush request.
        let ret = unsafe { oag_av_send(self.raw.as_ptr(), packet.as_ptr(), len) };
        if ret < 0 {
            return Err(ffmpeg_error("send packet", ret));
        }
        self.receive(out)
    }

    /// Drains the decoder.
    ///
    /// # Errors
    ///
    /// As [`Self::decode_packet`].
    pub fn finish(mut self, out: &mut Vec<f32>) -> Result<(), Error> {
        self.decode_packet(&[], out)
    }

    fn receive(&mut self, out: &mut Vec<f32>) -> Result<(), Error> {
        loop {
            // SAFETY: `raw` is live; `scratch` is writable for `len` floats and
            // the shim refuses a frame larger than that.
            let n = unsafe {
                oag_av_receive_audio(
                    self.raw.as_ptr(),
                    self.scratch.as_mut_ptr(),
                    self.scratch.len(),
                )
            };
            match usize::try_from(n) {
                Ok(0) => return Ok(()),
                Ok(n) => out.extend_from_slice(&self.scratch[..n * usize::from(self.channels)]),
                Err(_) => return Err(ffmpeg_error("receive frame", n)),
            }
        }
    }
}

impl Drop for AudioDecoder {
    fn drop(&mut self) {
        // SAFETY: `raw` came from `oag_av_open` and is closed only here.
        unsafe { oag_av_close(self.raw.as_ptr()) }
    }
}

/// Decodes bare ATRAC3+ blocks (no RIFF, no `.PMF` frame headers) to
/// interleaved floats, one `block_align`-byte packet per block.
///
/// # Errors
///
/// Bytes that are not whole blocks, or anything [`AudioDecoder`] refuses.
pub fn decode_atrac3p(
    blocks: &[u8],
    channels: u16,
    sample_rate: u32,
    block_align: u16,
) -> Result<Vec<f32>, Error> {
    let size = usize::from(block_align);
    if size == 0 || !blocks.len().is_multiple_of(size) {
        return Err(Error::NotWholeBlocks {
            len: blocks.len(),
            block_align,
        });
    }
    let mut decoder = AudioDecoder::open(c"atrac3plus", channels, sample_rate, block_align, &[])?;
    let mut out = Vec::new();
    for block in blocks.chunks_exact(size) {
        decoder.decode_packet(block, &mut out)?;
    }
    decoder.finish(&mut out)?;
    Ok(out)
}

/// Decodes one Bink audio track to interleaved floats.
///
/// `extradata` is the file's first four bytes (the `BIK` magic and revision),
/// which is what FFmpeg's `bink` demuxer hands its audio decoder, and
/// `packets` are the track's chunks in frame order, each starting with its
/// 32-bit decoded-length word.
///
/// # Errors
///
/// A geometry or a packet the decoder refuses.
pub fn decode_bink_audio<'a>(
    dct: bool,
    channels: u16,
    sample_rate: u32,
    extradata: &[u8],
    packets: impl IntoIterator<Item = &'a [u8]>,
) -> Result<Vec<f32>, Error> {
    let name = if dct {
        c"binkaudio_dct"
    } else {
        c"binkaudio_rdft"
    };
    let mut decoder = AudioDecoder::open(name, channels, sample_rate, 0, extradata)?;
    let mut out = Vec::new();
    for packet in packets {
        // An empty packet is the flush request, never data.
        if !packet.is_empty() {
            decoder.decode_packet(packet, &mut out)?;
        }
    }
    decoder.finish(&mut out)?;
    Ok(out)
}

/// One decoded 4:2:0 picture: the luma plane, then both chroma planes.
#[cfg(feature = "stretch")]
#[derive(Debug, Clone)]
pub struct Picture {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// The planes, tightly packed.
    pub planes: Vec<u8>,
}

/// The first picture an H.264 Annex B stream yields, fed one access unit at a
/// time.
///
/// # Errors
///
/// A stream the decoder refuses, or one that yields no picture.
#[cfg(feature = "stretch")]
pub fn first_h264_picture<'a>(
    access_units: impl IntoIterator<Item = &'a [u8]>,
) -> Result<Picture, Error> {
    let mut err: c_int = 0;
    // SAFETY: as `AudioDecoder::open`, with no audio geometry or extradata.
    let raw = unsafe { oag_av_open(c"h264".as_ptr(), 0, 0, 0, std::ptr::null(), 0, &raw mut err) };
    let raw = NonNull::new(raw).ok_or_else(|| ffmpeg_error("open", err))?;
    let decoder = AudioDecoder {
        raw,
        scratch: Vec::new(),
        channels: 0,
    };
    let mut planes = vec![0u8; 1920 * 1088 * 3 / 2];
    let units = access_units.into_iter().map(Some).chain([None]);
    for unit in units {
        let unit = unit.unwrap_or_default();
        let len = c_int::try_from(unit.len()).map_err(|_| ffmpeg_error("packet size", -22))?;
        // SAFETY: as `decode_packet`.
        let ret = unsafe { oag_av_send(decoder.raw.as_ptr(), unit.as_ptr(), len) };
        if ret < 0 {
            return Err(ffmpeg_error("send packet", ret));
        }
        let (mut width, mut height) = (0, 0);
        // SAFETY: `raw` is live; `planes` is writable for its length and the
        // shim refuses a picture that does not fit; the sizes are out-pointers.
        let written = unsafe {
            oag_av_receive_video(
                decoder.raw.as_ptr(),
                planes.as_mut_ptr(),
                planes.len(),
                &raw mut width,
                &raw mut height,
            )
        };
        let written =
            usize::try_from(written).map_err(|_| ffmpeg_error("receive frame", written))?;
        if written > 0 {
            planes.truncate(written);
            return Ok(Picture {
                width: width as u32,
                height: height as u32,
                planes,
            });
        }
    }
    Err(ffmpeg_error("no picture", -22))
}

/// Float to signed 16-bit as `libswresample` converts it, which is what the
/// `ffmpeg -f s16le` child path writes: scale by 32,768, round to nearest with
/// ties to even (`lrintf`), saturate.
#[must_use]
pub fn to_s16(sample: f32) -> i16 {
    // `as` saturates a float to the integer's range.
    (sample * 32768.0).round_ties_even() as i16
}

//! FFmpeg's `libavcodec`, linked in process: ATRAC3+ and Bink audio, and the
//! movies' pictures (`docs/formats/atrac3plus.md`, "libavcodec in process";
//! ADR-0101).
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

/// The picture codecs the game's movies carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    /// Pulse's and Pure's `.PMF`, 2048's `.mp4`.
    H264,
    /// The PS2's `.PSS`.
    Mpeg2,
    /// The PS2's `.IPF` backdrops: Sony's intra-only MPEG-2 subset.
    Ipu,
    /// HD's `.bik`.
    Bink,
}

impl VideoCodec {
    /// Every codec, for a test that opens each.
    pub const ALL: [Self; 4] = [Self::H264, Self::Mpeg2, Self::Ipu, Self::Bink];

    /// `avcodec_find_decoder_by_name`'s name, which is not always configure's.
    fn name(self) -> &'static CStr {
        match self {
            Self::H264 => c"h264",
            Self::Mpeg2 => c"mpeg2video",
            Self::Ipu => c"ipu",
            Self::Bink => c"binkvideo",
        }
    }
}

/// What a container tells a picture decoder before the first packet.
#[derive(Debug, Clone, Default)]
pub struct VideoParams<'a> {
    /// Coded width, which the IPU and Bink decoders take from here.
    pub width: u32,
    /// Coded height.
    pub height: u32,
    /// The container's codec tag: a Bink file's first four bytes.
    pub codec_tag: u32,
    /// Codec setup the container carries: an `.mp4`'s `avcC`, a Bink file's
    /// video flags word.
    pub extradata: &'a [u8],
    /// Decoding threads; above 1, frame threading, which delays each picture
    /// by that many packets and changes no pixel.
    pub threads: u32,
}

/// One decoded 4:2:0 picture: the luma plane, then both chroma planes, each
/// tightly packed.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// The planes.
    pub planes: Vec<u8>,
}

/// What [`VideoDecoder::receive`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Received {
    /// A picture was written.
    Picture,
    /// The decoder needs another packet first.
    NeedsInput,
    /// Drained: every picture has come out.
    Drained,
}

/// `OAG_AV_DRAINED` in `shim/oag_av.c`.
const DRAINED: c_int = -0x7fff;

/// `AVERROR(EAGAIN)` on every platform FFmpeg builds for here.
fn is_again(code: c_int) -> bool {
    code == -11 || code == -35
}

/// One movie's picture decoder, fed one packet (one picture's bytes) at a time.
#[derive(Debug)]
pub struct VideoDecoder {
    raw: NonNull<RawDecoder>,
    /// Bytes of one picture at the declared size, the most `receive` writes.
    cap: usize,
}

// SAFETY: the decoder is owned by one `VideoDecoder` and only reached through
// `&mut self`; FFmpeg's own frame threads are internal to it.
unsafe impl Send for VideoDecoder {}

impl VideoDecoder {
    /// Opens `codec` with what the container declares.
    ///
    /// # Errors
    ///
    /// A decoder the build does not carry, or parameters it refuses.
    pub fn open(codec: VideoCodec, params: &VideoParams<'_>) -> Result<Self, Error> {
        let invalid = |what| ffmpeg_error(what, -22);
        let width = c_int::try_from(params.width).map_err(|_| invalid("width"))?;
        let height = c_int::try_from(params.height).map_err(|_| invalid("height"))?;
        let extradata_len =
            c_int::try_from(params.extradata.len()).map_err(|_| invalid("extradata"))?;
        let threads = c_int::try_from(params.threads).map_err(|_| invalid("threads"))?;
        let mut err: c_int = 0;
        // SAFETY: the name is nul-terminated and static, `extradata` is
        // readable for its length and copied, `err` is a valid out-pointer.
        let raw = unsafe {
            oag_av_open_video(
                codec.name().as_ptr(),
                width,
                height,
                params.codec_tag,
                params.extradata.as_ptr(),
                extradata_len,
                threads,
                &raw mut err,
            )
        };
        let raw = NonNull::new(raw).ok_or_else(|| ffmpeg_error("open", err))?;
        // Rounded up to whole macroblocks, which is what a decoder may report
        // for a size that is not a multiple of 16.
        let (w, h) = (
            (params.width as usize).next_multiple_of(16),
            (params.height as usize).next_multiple_of(16),
        );
        Ok(Self {
            raw,
            cap: w * h * 3 / 2,
        })
    }

    /// Sends one packet, `key` when it is a keyframe; an empty packet asks the
    /// decoder to drain. `Ok(false)` means it is full: receive a picture first
    /// and send the same packet again.
    ///
    /// # Errors
    ///
    /// A packet the decoder refuses.
    pub fn send(&mut self, packet: &[u8], key: bool) -> Result<bool, Error> {
        let len = c_int::try_from(packet.len()).map_err(|_| ffmpeg_error("packet size", -22))?;
        // SAFETY: `raw` is live; the shim copies `len` bytes of `packet` into
        // its own padded buffer before returning.
        let ret =
            unsafe { oag_av_send_video(self.raw.as_ptr(), packet.as_ptr(), len, c_int::from(key)) };
        match ret {
            0.. => Ok(true),
            code if is_again(code) => Ok(false),
            code => Err(ffmpeg_error("send packet", code)),
        }
    }

    /// Takes the next picture in display order into `out`.
    ///
    /// # Errors
    ///
    /// A picture the decoder failed on, or one in a pixel format other than
    /// 8-bit 4:2:0.
    pub fn receive(&mut self, out: &mut Picture) -> Result<Received, Error> {
        out.planes.resize(self.cap, 0);
        let (mut width, mut height) = (0, 0);
        // SAFETY: `raw` is live; `planes` is writable for its length and the
        // shim refuses a picture that does not fit; the sizes are out-pointers.
        let written = unsafe {
            oag_av_receive_video(
                self.raw.as_ptr(),
                out.planes.as_mut_ptr(),
                out.planes.len(),
                &raw mut width,
                &raw mut height,
            )
        };
        match written {
            DRAINED => Ok(Received::Drained),
            0 => Ok(Received::NeedsInput),
            n if n > 0 => {
                out.planes.truncate(n as usize);
                out.width = width as u32;
                out.height = height as u32;
                Ok(Received::Picture)
            }
            code => Err(ffmpeg_error("receive frame", code)),
        }
    }

    /// Drops every buffered packet and picture, for a restart from the first
    /// packet.
    pub fn flush(&mut self) {
        // SAFETY: `raw` is live.
        unsafe { oag_av_flush(self.raw.as_ptr()) }
    }
}

impl Drop for VideoDecoder {
    fn drop(&mut self) {
        // SAFETY: `raw` came from `oag_av_open_video` and is closed only here.
        unsafe { oag_av_close(self.raw.as_ptr()) }
    }
}

/// Float to signed 16-bit as `libswresample` converts it, which is what the
/// `ffmpeg -f s16le` child path writes: scale by 32,768, round to nearest with
/// ties to even (`lrintf`), saturate.
#[must_use]
pub fn to_s16(sample: f32) -> i16 {
    // `as` saturates a float to the integer's range.
    (sample * 32768.0).round_ties_even() as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Configure ignores a decoder name it does not know without a word, so a
    /// misspelt or dropped one would only show as a movie with no picture.
    #[test]
    fn every_picture_decoder_the_game_opens_is_built_in() {
        for codec in VideoCodec::ALL {
            let params = VideoParams {
                width: 64,
                height: 64,
                // Bink's decoder refuses to open without its flags word and
                // reads its revision from the tag.
                codec_tag: u32::from_le_bytes(*b"BIKi"),
                extradata: &[0; 4],
                threads: 1,
            };
            if let Err(e) = VideoDecoder::open(codec, &params) {
                panic!("{codec:?}: {e}");
            }
        }
    }

    #[test]
    fn every_audio_decoder_the_game_opens_is_built_in() {
        for name in [c"atrac3plus", c"binkaudio_dct", c"binkaudio_rdft"] {
            let extradata = u32::from_le_bytes(*b"BIKi").to_le_bytes();
            if let Err(e) = AudioDecoder::open(name, 2, 44_100, 2048, &extradata) {
                panic!("{name:?}: {e}");
            }
        }
    }
}

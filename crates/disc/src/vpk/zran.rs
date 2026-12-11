//! Raw inflate that can stop at every deflate block and start again mid-byte:
//! the two things a seek index needs (zlib's `zran` method), which `flate2` and
//! `zlib_rs::Inflate` do not offer.
//!
//! The only `unsafe` in this crate: `libz-rs-sys` is the pure-Rust zlib behind
//! its C-shaped functions. The stream is boxed so it never moves once
//! initialised.

#![allow(unsafe_code)]

use libz_rs_sys as z;

/// Where a block ended: [`Step::data_type`]'s bit for "a block just ended".
const AT_BLOCK: i32 = 128;
/// The block that just ended was the stream's last.
const LAST_BLOCK: i32 = 64;

/// What one [`Inflater::step`] did.
#[derive(Debug, Clone, Copy)]
pub(super) struct Step {
    /// Input bytes taken.
    pub(super) consumed: usize,
    /// Output bytes written.
    pub(super) produced: usize,
    /// The stream ended.
    pub(super) end: bool,
    data_type: i32,
}

impl Step {
    /// The inflater stopped between two blocks, with another still to come.
    pub(super) fn at_block_boundary(&self) -> bool {
        self.data_type & AT_BLOCK != 0 && self.data_type & LAST_BLOCK == 0
    }

    /// Bits taken from the input and not yet used, at a block boundary.
    pub(super) fn unused_bits(&self) -> u64 {
        u64::from((self.data_type & 63) as u32)
    }
}

/// A raw (headerless) inflate stream.
pub(super) struct Inflater {
    stream: Box<z::z_stream>,
}

impl std::fmt::Debug for Inflater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Inflater")
    }
}

impl Inflater {
    pub(super) fn new() -> Result<Self, String> {
        let mut stream = Box::new(z::z_stream::default());
        // SAFETY: `stream` is a zeroed-by-default `z_stream` with the default
        // allocator; the version string and size are the library's own.
        let code = unsafe {
            z::inflateInit2_(
                &raw mut *stream,
                -15,
                z::zlibVersion(),
                size_of::<z::z_stream>() as i32,
            )
        };
        if code != z::Z_OK {
            return Err(format!("inflate could not start ({code})"));
        }
        Ok(Self { stream })
    }

    /// Hands the stream the `bits` high bits of the byte before the next input
    /// byte, as the first bits to decode.
    pub(super) fn prime(&mut self, bits: u8, byte: u8) -> Result<(), String> {
        // SAFETY: the stream was initialised by `new`.
        let code = unsafe {
            z::inflatePrime(
                &raw mut *self.stream,
                i32::from(bits),
                i32::from(byte) >> (8 - i32::from(bits)),
            )
        };
        (code == z::Z_OK)
            .then_some(())
            .ok_or_else(|| format!("inflatePrime failed ({code})"))
    }

    /// The output that came before the point being resumed.
    pub(super) fn set_window(&mut self, window: &[u8]) -> Result<(), String> {
        // SAFETY: the stream was initialised by `new` and `window` is read for
        // exactly its length, during this call only.
        let code = unsafe {
            z::inflateSetDictionary(&raw mut *self.stream, window.as_ptr(), window.len() as u32)
        };
        (code == z::Z_OK)
            .then_some(())
            .ok_or_else(|| format!("inflateSetDictionary failed ({code})"))
    }

    /// Inflates from `input` into `output`; with `by_block`, returns at the next
    /// block boundary.
    pub(super) fn step(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        by_block: bool,
    ) -> Result<Step, String> {
        let avail_in = input.len().min(u32::MAX as usize) as u32;
        let avail_out = output.len().min(u32::MAX as usize) as u32;
        self.stream.next_in = input.as_ptr().cast_mut();
        self.stream.avail_in = avail_in;
        self.stream.next_out = output.as_mut_ptr();
        self.stream.avail_out = avail_out;
        let flush = if by_block { z::Z_BLOCK } else { z::Z_NO_FLUSH };
        // SAFETY: both pointers cover the `avail_*` bytes given, for the length
        // of this call, and inflate only reads `next_in`.
        let code = unsafe { z::inflate(&raw mut *self.stream, flush) };
        let step = Step {
            consumed: (avail_in - self.stream.avail_in) as usize,
            produced: (avail_out - self.stream.avail_out) as usize,
            end: code == z::Z_STREAM_END,
            data_type: self.stream.data_type,
        };
        match code {
            z::Z_OK | z::Z_STREAM_END | z::Z_BUF_ERROR => Ok(step),
            _ => Err(format!("inflate failed ({code})")),
        }
    }
}

impl Drop for Inflater {
    fn drop(&mut self) {
        // SAFETY: initialised by `new`, ended once.
        unsafe { z::inflateEnd(&raw mut *self.stream) };
    }
}

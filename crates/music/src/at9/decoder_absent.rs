//! Stands in for `decoder.rs` on the console targets (`psp`, `horizon`): no ATRAC9 decodes.

use std::convert::Infallible;
use std::fmt;

/// Why a stream did not decode.
#[derive(Debug)]
pub(super) struct Unread;

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("this build decodes no ATRAC9")
    }
}

pub(super) struct CodecInfo {
    pub(super) channels: usize,
    pub(super) sampling_rate: u32,
    pub(super) superframe_size: usize,
    pub(super) frame_samples: usize,
    pub(super) frames_in_superframe: usize,
}

/// A decoder, of which these targets have none.
pub(super) struct Atrac9Decoder {
    never: Infallible,
}

impl Atrac9Decoder {
    pub(super) fn new(_config: &[u8; 4]) -> Result<Self, Unread> {
        Err(Unread)
    }

    pub(super) fn codec_info(&self) -> CodecInfo {
        match self.never {}
    }

    pub(super) fn decode(&mut self, _superframe: &[u8], _block: &mut [i16]) -> Result<(), Unread> {
        match self.never {}
    }
}

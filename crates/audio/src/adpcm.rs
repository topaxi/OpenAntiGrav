//! A waveform kept in the console's own compressed form, for a port whose sound hardware
//! decodes it. The mixer only moves such a voice; nothing of it is read or mixed.

/// Bytes of one PS-ADPCM block, and the samples it holds.
const BLOCK: usize = 16;
const BLOCK_SAMPLES: usize = 28;

/// The alignment hardware DMA wants the bytes to start on.
const ALIGN: usize = 64;

/// PS-ADPCM bytes, aligned, as the bank holds them.
#[derive(Debug, PartialEq)]
pub struct Adpcm {
    /// Never moved or resized after construction, so `start` stays aligned.
    padded: Vec<u8>,
    start: usize,
    len: usize,
}

impl Adpcm {
    /// Copies the whole blocks of `data`.
    #[must_use]
    pub fn new(data: &[u8]) -> Self {
        let len = data.len() - data.len() % BLOCK;
        let mut padded = vec![0; len + ALIGN - 1];
        let start = padded.as_ptr().align_offset(ALIGN).min(ALIGN - 1);
        padded[start..start + len].copy_from_slice(&data[..len]);
        Self { padded, start, len }
    }

    /// The bytes, starting on a 64 byte boundary.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.padded[self.start..self.start + self.len]
    }

    /// The samples the blocks decode to.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.len / BLOCK * BLOCK_SAMPLES
    }
}

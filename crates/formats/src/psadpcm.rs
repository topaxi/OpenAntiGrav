//! PS-ADPCM one block at a time, both ways: the sound banks' codec
//! ([`crate::sblk::decode_adpcm`]), and the music a console port converts from the disc and
//! streams off its card.
//!
//! A block is 16 bytes: the shift in the low nibble of the first, the filter in its high one, a
//! flag byte, then 28 four-bit residuals, low nibble first.

/// Bytes of one block.
pub const BLOCK_LEN: usize = 16;

/// Samples one block holds.
pub const BLOCK_SAMPLES: usize = 28;

/// The prediction filters, as `(previous, previous but one)`: Sony's published coefficients, over
/// 64. A filter above 4 is out of spec; the hardware falls back to the flat one and so does this.
pub(crate) const FILTERS: [(i32, i32); 5] = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)];

/// Every this many blocks, [`Encoder`] writes one that predicts from nothing, so a reader may
/// start there.
pub const ENTRY_BLOCKS: usize = 64;

/// The last two samples decoded, which the next block predicts from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct History(pub i32, pub i32);

impl History {
    /// The sample the residual `nibble` makes under `shift` and `filter`.
    fn step(&mut self, nibble: u8, shift: u32, filter: usize) -> i16 {
        let (f0, f1) = FILTERS[filter];
        // Sign-extend the 4-bit residual from the top of a 16-bit word, where the shift applies.
        let residual = i32::from(i16::from(nibble) << 12) >> shift;
        let predicted = (self.0 * f0 + self.1 * f1) >> 6;
        let sample = (residual + predicted).clamp(-32768, 32767);
        *self = Self(sample, self.0);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "clamped to i16 on the line above"
        )]
        {
            sample as i16
        }
    }
}

/// Decodes one block.
pub fn decode_block(block: &[u8; BLOCK_LEN], history: &mut History) -> [i16; BLOCK_SAMPLES] {
    let mut shift = u32::from(block[0] & 0x0f);
    let filter = usize::from(block[0] >> 4).min(FILTERS.len() - 1);
    // Out of spec on 224 of 530,916 bank blocks; the hardware does not fault, so neither does
    // this.
    if shift > 12 {
        shift = 9;
    }
    core::array::from_fn(|i| {
        let byte = block[2 + i / 2];
        let nibble = if i % 2 == 0 { byte & 0x0f } else { byte >> 4 };
        history.step(nibble, shift, filter)
    })
}

/// One channel being encoded.
#[derive(Debug, Clone, Default)]
pub struct Encoder {
    history: History,
    blocks: usize,
}

impl Encoder {
    /// The block nearest `samples`, tried with every filter and shift.
    pub fn block(&mut self, samples: &[i16; BLOCK_SAMPLES]) -> [u8; BLOCK_LEN] {
        let filters = if self.blocks.is_multiple_of(ENTRY_BLOCKS) {
            1
        } else {
            FILTERS.len()
        };
        self.blocks += 1;
        let mut best = (u64::MAX, [0; BLOCK_LEN], self.history);
        for filter in 0..filters {
            for shift in 0..=12_u32 {
                let (error, block, history) = self.trial(samples, shift, filter, best.0);
                if error < best.0 {
                    best = (error, block, history);
                }
            }
        }
        self.history = best.2;
        best.1
    }

    /// `samples` encoded one way: the squared error, the block and the history it leaves. Gives
    /// up once the error passes `limit`.
    fn trial(
        &self,
        samples: &[i16; BLOCK_SAMPLES],
        shift: u32,
        filter: usize,
        limit: u64,
    ) -> (u64, [u8; BLOCK_LEN], History) {
        let (f0, f1) = FILTERS[filter];
        let unit = 1_i32 << (12 - shift);
        let mut history = self.history;
        let mut block = [0; BLOCK_LEN];
        block[0] = u8::try_from((filter << 4) as u32 | shift).unwrap_or(0);
        let mut error = 0_u64;
        for (i, &sample) in samples.iter().enumerate() {
            let predicted = (history.0 * f0 + history.1 * f1) >> 6;
            let wanted = i32::from(sample) - predicted;
            let residual = (wanted + unit / 2).div_euclid(unit).clamp(-8, 7);
            #[expect(clippy::cast_sign_loss, reason = "the low four bits are wanted")]
            let nibble = (residual & 0x0f) as u8;
            block[2 + i / 2] |= nibble << (4 * (i % 2));
            let heard = history.step(nibble, shift, filter);
            error += u64::from((i32::from(sample) - i32::from(heard)).unsigned_abs()).pow(2);
            if error >= limit {
                break;
            }
        }
        (error, block, history)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A triangle wave of `period` samples reaching `peak`.
    fn triangle(i: usize, period: usize, peak: i32) -> i32 {
        let at = (i % period) as i32 * 4 * peak / period as i32;
        peak - (at - 2 * peak).abs()
    }

    fn wave() -> Vec<i16> {
        (0..BLOCK_SAMPLES * 200)
            .map(|i| (triangle(i, 203, 9000) + triangle(i, 37, 1500)) as i16)
            .collect()
    }

    #[test]
    fn what_is_encoded_decodes_close_to_itself() {
        let samples = wave();
        let mut encoder = Encoder::default();
        let mut history = History::default();
        let (mut signal, mut noise) = (0.0_f64, 0.0_f64);
        for chunk in samples.as_chunks::<BLOCK_SAMPLES>().0 {
            let block = encoder.block(chunk);
            for (&was, is) in chunk.iter().zip(decode_block(&block, &mut history)) {
                let (was, off) = (f64::from(was), f64::from(was) - f64::from(is));
                signal += was * was;
                noise += off * off;
            }
        }
        // 30 dB of signal over noise.
        assert!(noise * 1000.0 < signal, "{noise} of {signal}");
    }

    #[test]
    fn an_entry_block_decodes_the_same_whatever_came_before() {
        let samples = wave();
        let mut encoder = Encoder::default();
        let blocks: Vec<_> = samples
            .as_chunks::<BLOCK_SAMPLES>()
            .0
            .iter()
            .map(|chunk| encoder.block(chunk))
            .collect();
        let mut whole = History::default();
        let from_start: Vec<_> = blocks
            .iter()
            .flat_map(|block| decode_block(block, &mut whole))
            .collect();
        let mut fresh = History(12_345, -20_000);
        let from_entry: Vec<_> = blocks[ENTRY_BLOCKS..]
            .iter()
            .flat_map(|block| decode_block(block, &mut fresh))
            .collect();
        assert_eq!(from_start[ENTRY_BLOCKS * BLOCK_SAMPLES..], from_entry[..]);
    }
}

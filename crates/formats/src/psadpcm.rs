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
        let mut best = (
            usize::MAX,
            u32::MAX,
            u64::MAX,
            [0_u8; BLOCK_SAMPLES],
            self.history,
        );
        for (filter, &(f0, f1)) in FILTERS.iter().enumerate().take(filters) {
            // Estimate the smallest shift whose signed 4-bit range covers the open-loop peak,
            // so the tightest bound is usually established on the first trial.
            let mut max_err = 0_u32;
            let (mut p0, mut p1) = (self.history.0, self.history.1);
            for &sample in samples {
                let s = i32::from(sample);
                let pred = (p0 * f0 + p1 * f1) >> 6;
                max_err = max_err.max((s - pred).unsigned_abs());
                p1 = p0;
                p0 = s;
            }
            let mut s0 = 12_u32;
            while s0 > 0 && max_err > (7_u32 << (12 - s0)) {
                s0 -= 1;
            }
            for shift in core::iter::once(s0).chain((0..=12_u32).filter(|&s| s != s0)) {
                // Preserve exact tie-breaking with ascending `(filter, shift)` search order.
                let earlier = (filter, shift) < (best.0, best.1);
                let limit = if earlier {
                    best.2.saturating_add(1)
                } else {
                    best.2
                };
                let (error, nibbles, history) = self.trial(samples, shift, filter, limit);
                if error < best.2 || (error == best.2 && earlier) {
                    best = (filter, shift, error, nibbles, history);
                }
            }
        }
        self.history = best.4;
        let mut block = [0_u8; BLOCK_LEN];
        block[0] = u8::try_from((best.0 << 4) as u32 | best.1).unwrap_or(0);
        for (i, &nibble) in best.3.iter().enumerate() {
            block[2 + i / 2] |= nibble << (4 * (i % 2));
        }
        block
    }

    /// `samples` encoded one way: the squared error, the 28 four-bit nibbles and the history it
    /// leaves. Gives up once the error reaches `limit`.
    fn trial(
        &self,
        samples: &[i16; BLOCK_SAMPLES],
        shift: u32,
        filter: usize,
        limit: u64,
    ) -> (u64, [u8; BLOCK_SAMPLES], History) {
        let (f0, f1) = FILTERS[filter];
        let k = 12 - shift;
        let half = (1_i32 << k) >> 1;
        let mut history = self.history;
        let mut nibbles = [0_u8; BLOCK_SAMPLES];
        let mut error = 0_u64;
        for (i, &sample) in samples.iter().enumerate() {
            let s = i32::from(sample);
            let predicted = (history.0 * f0 + history.1 * f1) >> 6;
            let wanted = s - predicted;
            // `unit = 1 << k` is a positive power of two, so arithmetic shift equals `div_euclid`.
            let residual = ((wanted + half) >> k).clamp(-8, 7);
            #[expect(clippy::cast_sign_loss, reason = "the low four bits are wanted")]
            {
                nibbles[i] = (residual & 0x0f) as u8;
            }
            let heard = ((residual << k) + predicted).clamp(-32768, 32767);
            history = History(heard, history.0);
            let diff = (s - heard).unsigned_abs();
            error += u64::from(diff * diff);
            if error >= limit {
                break;
            }
        }
        (error, nibbles, history)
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

    /// Reference brute-force encoder matching the original implementation bit-for-bit.
    fn brute_encode(samples: &[i16]) -> Vec<[u8; BLOCK_LEN]> {
        let mut history = History::default();
        samples
            .as_chunks::<BLOCK_SAMPLES>()
            .0
            .iter()
            .enumerate()
            .map(|(idx, chunk)| {
                let filters = if idx.is_multiple_of(ENTRY_BLOCKS) {
                    1
                } else {
                    FILTERS.len()
                };
                let mut best = (u64::MAX, [0; BLOCK_LEN], history);
                for (filter, &(f0, f1)) in FILTERS.iter().enumerate().take(filters) {
                    for shift in 0..=12_u32 {
                        let unit = 1_i32 << (12 - shift);
                        let mut h = history;
                        let mut block = [0; BLOCK_LEN];
                        block[0] = u8::try_from((filter << 4) as u32 | shift).unwrap_or(0);
                        let mut error = 0_u64;
                        for (i, &sample) in chunk.iter().enumerate() {
                            let predicted = (h.0 * f0 + h.1 * f1) >> 6;
                            let wanted = i32::from(sample) - predicted;
                            let residual = (wanted + unit / 2).div_euclid(unit).clamp(-8, 7);
                            #[expect(
                                clippy::cast_sign_loss,
                                reason = "the low four bits are wanted"
                            )]
                            let nibble = (residual & 0x0f) as u8;
                            block[2 + i / 2] |= nibble << (4 * (i % 2));
                            let heard = h.step(nibble, shift, filter);
                            error +=
                                u64::from((i32::from(sample) - i32::from(heard)).unsigned_abs())
                                    .pow(2);
                            if error >= best.0 {
                                break;
                            }
                        }
                        if error < best.0 {
                            best = (error, block, h);
                        }
                    }
                }
                history = best.2;
                best.1
            })
            .collect()
    }

    #[test]
    fn fast_encoder_matches_brute_force_bit_for_bit() {
        let mut samples = wave();
        // Silence (exercises ties across shifts and filters).
        samples.extend(core::iter::repeat_n(0_i16, BLOCK_SAMPLES * 40));
        // Extreme values.
        for i in 0..(BLOCK_SAMPLES * 40) {
            samples.push(if i % 2 == 0 { i16::MIN } else { i16::MAX });
        }
        // Pseudo-random samples crossing multiple ENTRY_BLOCKS boundaries.
        let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..(BLOCK_SAMPLES * 150) {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            samples.push((rng & 0xffff) as i16);
        }
        let expected = brute_encode(&samples);
        let mut encoder = Encoder::default();
        let actual: Vec<_> = samples
            .as_chunks::<BLOCK_SAMPLES>()
            .0
            .iter()
            .map(|chunk| encoder.block(chunk))
            .collect();
        assert_eq!(actual, expected);
    }
}

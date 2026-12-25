//! The least of the last `len` gains, at a cost that does not grow with `len`.

use std::collections::VecDeque;

/// Only gains below one are kept: each with its frame, the values rising from front to back.
/// The front is the window's minimum.
#[derive(Debug, Clone)]
pub(super) struct Lowest {
    len: u32,
    frame: u32,
    kept: VecDeque<(u32, f32)>,
}

impl Lowest {
    pub(super) fn new(len: usize) -> Self {
        Self {
            len: len as u32,
            frame: 0,
            kept: VecDeque::with_capacity(len),
        }
    }

    pub(super) fn reset(&mut self) {
        self.kept.clear();
    }

    /// Moves the window one frame on and returns its minimum, at most one.
    pub(super) fn push(&mut self, gain: f32) -> f32 {
        self.frame = self.frame.wrapping_add(1);
        if let Some(&(at, _)) = self.kept.front()
            && self.frame.wrapping_sub(at) >= self.len
        {
            self.kept.pop_front();
        }
        if gain < 1.0 {
            // A later gain no higher outlasts these: they can never be the minimum again.
            while self.kept.back().is_some_and(|&(_, kept)| kept >= gain) {
                self.kept.pop_back();
            }
            self.kept.push_back((self.frame, gain));
        }
        self.kept.front().map_or(1.0, |&(_, gain)| gain)
    }
}

#[cfg(test)]
mod tests {
    use super::Lowest;

    /// Against a fold over the whole ring, on random gains in runs of quiet, rising, falling
    /// and repeated values, across a reset.
    #[test]
    fn the_running_minimum_is_the_fold_over_the_window() {
        let mut state = 0x2545_f491_u32;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for len in [2_usize, 3, 88, 96] {
            let mut lowest = Lowest::new(len);
            for _ in 0..2 {
                let mut ring = vec![1.0_f32; len];
                let mut slot = 0;
                let mut gain = 1.0_f32;
                let mut kind = 0;
                for frame in 0..40_000 {
                    if frame % 64 == 0 {
                        kind = random() % 5;
                    }
                    gain = match kind {
                        0 => 1.0,
                        1 => (random() % 1000) as f32 / 1000.0,
                        2 => (gain + 0.004).min(0.999),
                        3 => (gain - 0.004).max(0.001),
                        _ => [0.25, 0.5, 1.0][(random() % 3) as usize],
                    };
                    ring[slot] = gain;
                    slot = (slot + 1) % len;
                    let folded = ring.iter().fold(1.0_f32, |m, g| m.min(*g));
                    assert_eq!(
                        lowest.push(gain).to_bits(),
                        folded.to_bits(),
                        "{len} {frame}"
                    );
                }
                lowest.reset();
            }
        }
    }
}

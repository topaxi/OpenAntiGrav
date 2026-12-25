//! The activity bars a layout's `bars` element draws (`docs/formats/screen-layout.md`).
//!
//! Each step a bar may take a new length to make for, and always closes part of the way to
//! the one it has (`docs/ghidra/functions/psp-pure-eu/loading-screen.md`).

use oag_core::rng::Rng;

/// Screen frames to one step of the bars: they move at 30 a second.
const STEP: u32 = 2;
/// One bar in this many takes a new length in a step.
const ODDS: u32 = 8;
/// The share of its length a bar keeps in a step; the rest comes from the one it makes for.
const KEEP: f32 = 0.7;

/// The bars' lengths, in the layout's grid.
#[derive(Debug)]
pub(super) struct Bars {
    rng: Rng,
    widths: Vec<f32>,
    targets: Vec<f32>,
}

impl Bars {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            widths: Vec::new(),
            targets: Vec::new(),
        }
    }

    /// One screen frame: `count` bars, none longer than `longest`, still until frame `after`.
    pub(super) fn advance(&mut self, frames: u32, count: usize, longest: f32, after: u32) {
        self.widths.resize(count, 0.0);
        self.targets.resize(count, 0.0);
        if frames <= after || !frames.is_multiple_of(STEP) {
            return;
        }
        for (width, target) in self.widths.iter_mut().zip(&mut self.targets) {
            if self.rng.below(ODDS) == 0 {
                *target = self.rng.next_f32() * longest;
            }
            *width = *width * KEEP + *target * (1.0 - KEEP);
        }
    }

    pub(super) fn widths(&self) -> &[f32] {
        &self.widths
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_wait_then_move_and_stay_inside_their_longest() {
        let mut bars = Bars::new(1);
        for frame in 1..=70 {
            bars.advance(frame, 10, 416.0, 70);
        }
        assert!(bars.widths().iter().all(|width| *width == 0.0));
        for frame in 71..=600 {
            bars.advance(frame, 10, 416.0, 70);
        }
        assert!(bars.widths().iter().any(|width| *width > 0.0));
        assert!(bars.widths().iter().all(|width| *width < 416.0));
    }
}

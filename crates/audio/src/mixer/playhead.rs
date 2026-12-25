//! A voice's place in its source: how far a frame moves it, and where it is read from.

use super::RELEASE_FRAMES;

/// Source frames per output frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Step(f64);

impl Step {
    pub(super) fn new(frames: f64) -> Self {
        Self(frames)
    }
}

/// A position in source frames, fractional.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Playhead(f64);

impl Playhead {
    /// At `frames` into the source, which is not negative.
    pub(super) fn at(frames: f64) -> Self {
        Self(frames)
    }

    pub(super) fn frames(self) -> f64 {
        self.0
    }

    /// The source frame the position is in.
    pub(super) fn index(self) -> usize {
        self.0 as usize
    }

    /// How far past [`Self::index`], in `0..1`.
    pub(super) fn frac(self) -> f32 {
        (self.0 - self.index() as f64) as f32
    }

    pub(super) fn advance(&mut self, step: Step) {
        self.0 += step.0;
    }

    /// Whether the position has reached the end of a source of `frames`.
    pub(super) fn past(self, frames: usize) -> bool {
        self.0 >= frames as f64
    }

    /// Back into a looped source of `frames`, keeping the overshoot.
    pub(super) fn wrap(&mut self, frames: usize) {
        // Modulo rather than reset: at a step above one frame the overshoot is real time, and
        // dropping it makes a looped bed drift slow.
        self.0 %= frames as f64;
    }

    /// Whether `ahead` more steps stay short of the end of a source of `frames`.
    pub(super) fn stays_within(self, step: Step, ahead: usize, frames: usize) -> bool {
        step.0 >= 0.0 && self.0 + step.0 * (ahead as f64) < frames as f64
    }
}

/// The ramp over the last stretch of a one-shot's source.
#[derive(Debug, Clone, Copy)]
pub(super) struct Closing {
    frames: usize,
    length: f64,
}

impl Closing {
    /// [`RELEASE_FRAMES`] of output in the source's own clock, and never more than a quarter of
    /// the source, so that a cue shorter than the fade is shortened rather than swallowed.
    pub(super) fn new(step: Step, frames: usize) -> Self {
        let length = (f64::from(RELEASE_FRAMES) * step.0.abs()).min(frames as f64 / 4.0);
        Self { frames, length }
    }

    /// The level at `position`.
    pub(super) fn level(self, position: Playhead) -> f32 {
        let left = self.frames as f64 - position.0;
        if self.length > 0.0 && left < self.length {
            (left / self.length).clamp(0.0, 1.0) as f32
        } else {
            1.0
        }
    }
}

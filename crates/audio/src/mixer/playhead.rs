//! A voice's place in its source: how far a frame moves it, and where it is read from.
//!
//! A PSP has no double-precision unit, so it walks the source in 32.32 fixed point; the
//! `integer-playhead` feature puts the same code on a desktop for comparison.

#[cfg(any(target_os = "psp", feature = "integer-playhead"))]
pub(super) use fixed::{Closing, Playhead, Step};
#[cfg(not(any(target_os = "psp", feature = "integer-playhead")))]
pub(super) use float::{Closing, Playhead, Step};

#[cfg(any(test, not(any(target_os = "psp", feature = "integer-playhead"))))]
mod float {
    use crate::mixer::RELEASE_FRAMES;

    /// Source frames per output frame.
    #[derive(Debug, Clone, Copy)]
    pub(in crate::mixer) struct Step(f64);

    impl Step {
        pub(in crate::mixer) fn new(frames: f64) -> Self {
            Self(frames)
        }
    }

    /// A position in source frames, fractional.
    #[derive(Debug, Clone, Copy, Default)]
    pub(in crate::mixer) struct Playhead(f64);

    impl Playhead {
        /// At `frames` into the source, which is not negative.
        pub(in crate::mixer) fn at(frames: f64) -> Self {
            Self(frames)
        }

        pub(in crate::mixer) fn frames(self) -> f64 {
            self.0
        }

        /// The source frame the position is in.
        pub(in crate::mixer) fn index(self) -> usize {
            self.0 as usize
        }

        /// How far past [`Self::index`], in `0..1`.
        pub(in crate::mixer) fn frac(self) -> f32 {
            (self.0 - self.index() as f64) as f32
        }

        pub(in crate::mixer) fn advance(&mut self, step: Step) {
            self.0 += step.0;
        }

        /// `times` calls of [`Self::advance`] at once, but for the rounding.
        pub(in crate::mixer) fn advance_by(&mut self, step: Step, times: usize) {
            self.0 += step.0 * times as f64;
        }

        /// Whether the position has reached the end of a source of `frames`.
        pub(in crate::mixer) fn past(self, frames: usize) -> bool {
            self.0 >= frames as f64
        }

        /// Back into a looped source of `frames`, keeping the overshoot.
        pub(in crate::mixer) fn wrap(&mut self, frames: usize) {
            // Modulo rather than reset: at a step above one frame the overshoot is real time, and
            // dropping it makes a looped bed drift slow.
            self.0 %= frames as f64;
        }

        /// Whether `ahead` more steps stay short of the end of a source of `frames`.
        pub(in crate::mixer) fn stays_within(
            self,
            step: Step,
            ahead: usize,
            frames: usize,
        ) -> bool {
            step.0 >= 0.0 && self.0 + step.0 * (ahead as f64) < frames as f64
        }
    }

    /// The ramp over the last stretch of a one-shot's source.
    #[derive(Debug, Clone, Copy)]
    pub(in crate::mixer) struct Closing {
        frames: usize,
        length: f64,
    }

    impl Closing {
        /// [`RELEASE_FRAMES`] of output in the source's own clock, and never more than a quarter of
        /// the source, so that a cue shorter than the fade is shortened rather than swallowed.
        pub(in crate::mixer) fn new(step: Step, frames: usize) -> Self {
            let length = (f64::from(RELEASE_FRAMES) * step.0.abs()).min(frames as f64 / 4.0);
            Self { frames, length }
        }

        /// Whether `count` frames from `position` stay short of the source's last frame, and
        /// of the closing fade unless the source loops.
        pub(in crate::mixer) fn clear_of(
            self,
            position: Playhead,
            step: Step,
            count: usize,
            looping: bool,
        ) -> bool {
            let ramp = if looping {
                0
            } else {
                self.length.ceil() as usize + 1
            };
            position.stays_within(step, count + 1, self.frames.saturating_sub(ramp + 1))
        }

        /// The level at `position`.
        pub(in crate::mixer) fn level(self, position: Playhead) -> f32 {
            let left = self.frames as f64 - position.0;
            if self.length > 0.0 && left < self.length {
                (left / self.length).clamp(0.0, 1.0) as f32
            } else {
                1.0
            }
        }
    }
}

#[cfg(any(test, target_os = "psp", feature = "integer-playhead"))]
mod fixed {
    use crate::mixer::RELEASE_FRAMES;

    /// Source frames per output frame, in 32.32 fixed point.
    #[derive(Debug, Clone, Copy)]
    pub(in crate::mixer) struct Step(u64);

    impl Step {
        pub(in crate::mixer) fn new(frames: f64) -> Self {
            // Once per voice per buffer. A negative step saturates to zero.
            Self((frames * ONE) as u64)
        }
    }

    /// A position in source frames, in 32.32 fixed point.
    #[derive(Debug, Clone, Copy, Default)]
    pub(in crate::mixer) struct Playhead(u64);

    impl Playhead {
        /// At `frames` into the source, which is not negative.
        pub(in crate::mixer) fn at(frames: f64) -> Self {
            Self((frames * ONE) as u64)
        }

        pub(in crate::mixer) fn frames(self) -> f64 {
            self.0 as f64 / ONE
        }

        /// The source frame the position is in.
        pub(in crate::mixer) fn index(self) -> usize {
            (self.0 >> 32) as usize
        }

        /// How far past [`Self::index`], in `0..1`, to the 24 bits an `f32` holds.
        pub(in crate::mixer) fn frac(self) -> f32 {
            ((self.0 as u32 >> 8) as i32) as f32 * (1.0 / 16_777_216.0)
        }

        pub(in crate::mixer) fn advance(&mut self, step: Step) {
            self.0 += step.0;
        }

        /// `times` calls of [`Self::advance`] at once.
        pub(in crate::mixer) fn advance_by(&mut self, step: Step, times: usize) {
            self.0 += step.0 * times as u64;
        }

        /// Whether the position has reached the end of a source of `frames`.
        pub(in crate::mixer) fn past(self, frames: usize) -> bool {
            self.0 >= whole(frames)
        }

        /// Back into a looped source of `frames`, keeping the overshoot.
        pub(in crate::mixer) fn wrap(&mut self, frames: usize) {
            self.0 %= whole(frames);
        }

        /// Whether `ahead` more steps stay short of the end of a source of `frames`.
        pub(in crate::mixer) fn stays_within(
            self,
            step: Step,
            ahead: usize,
            frames: usize,
        ) -> bool {
            self.0 + step.0 * (ahead as u64) < whole(frames)
        }
    }

    /// The ramp over the last stretch of a one-shot's source.
    #[derive(Debug, Clone, Copy)]
    pub(in crate::mixer) struct Closing {
        end: u64,
        length: u64,
    }

    impl Closing {
        /// As the floating-point one: [`RELEASE_FRAMES`] of output, at most a quarter of the source.
        pub(in crate::mixer) fn new(step: Step, frames: usize) -> Self {
            let length = step.0.saturating_mul(u64::from(RELEASE_FRAMES));
            Self {
                end: whole(frames),
                length: length.min(whole(frames) / 4),
            }
        }

        /// As the floating-point one.
        pub(in crate::mixer) fn clear_of(
            self,
            position: Playhead,
            step: Step,
            count: usize,
            looping: bool,
        ) -> bool {
            let ramp = if looping {
                0
            } else {
                (self.length >> 32) as usize + 2
            };
            let frames = (self.end >> 32) as usize;
            position.stays_within(step, count + 1, frames.saturating_sub(ramp + 1))
        }

        /// The level at `position`.
        pub(in crate::mixer) fn level(self, position: Playhead) -> f32 {
            let left = self.end.saturating_sub(position.0);
            if left >= self.length {
                return 1.0;
            }
            // Sixteen bits down both fit a `u32`: the ramp is at most a few thousand frames.
            (left >> 16) as u32 as f32 / ((self.length >> 16).max(1)) as u32 as f32
        }
    }

    const ONE: f64 = 4_294_967_296.0;

    fn whole(frames: usize) -> u64 {
        (frames as u64) << 32
    }
}

#[cfg(test)]
mod tests {
    use super::{fixed, float};

    /// [`fixed::Playhead::advance_by`] is exact; the floating-point one is out by its rounding.
    #[test]
    fn many_steps_at_once_land_where_one_at_a_time_does() {
        let step = 8_247.0 / 44_100.0 * 1.013;
        let (a, b) = (float::Step::new(step), fixed::Step::new(step));
        let (mut x, mut y) = (float::Playhead::at(3.5), fixed::Playhead::at(3.5));
        let (mut at_once_x, mut at_once_y) = (x, y);
        for _ in 0..735 {
            x.advance(a);
            y.advance(b);
        }
        at_once_x.advance_by(a, 735);
        at_once_y.advance_by(b, 735);
        assert_eq!(y.frames(), at_once_y.frames());
        assert!((x.frames() - at_once_x.frames()).abs() < 1e-9);
    }

    /// A looped and a one-shot walk, at the resampling steps a race uses: both arithmetics read
    /// the same source frames, at the same level.
    #[test]
    fn the_fixed_point_walk_follows_the_floating_point_one() {
        for rate in [8_247.0, 22_050.0, 44_100.0, 48_000.0] {
            let step = rate / 44_100.0 * 1.013;
            let frames = 20_000;
            assert_eq!(
                float::Playhead::at(3.5).frames(),
                fixed::Playhead::at(3.5).frames()
            );
            let (a, b) = (float::Step::new(step), fixed::Step::new(step));
            let (ca, cb) = (
                float::Closing::new(a, frames),
                fixed::Closing::new(b, frames),
            );
            let (mut x, mut y) = (float::Playhead::default(), fixed::Playhead::default());
            for _ in 0..200_000 {
                assert_eq!(x.past(frames), y.past(frames));
                if x.past(frames) {
                    x.wrap(frames);
                    y.wrap(frames);
                }
                let there = x.index() as f64 + f64::from(x.frac());
                let here = y.index() as f64 + f64::from(y.frac());
                assert!(
                    (there - here).abs() < 2e-3,
                    "{rate}: {there} against {here}"
                );
                assert!(
                    (ca.level(x) - cb.level(y)).abs() < 1e-3,
                    "{rate} at {there}"
                );
                assert_eq!(
                    x.stays_within(a, 800, frames),
                    y.stays_within(b, 800, frames),
                    "{rate} at {there}"
                );
                // Clear of the ramp, a buffer's frames are read at full level.
                if ca.clear_of(x, a, 800, false) {
                    assert_eq!(ca.level(x), 1.0, "{rate} at {there}");
                }
                if cb.clear_of(y, b, 800, false) {
                    assert_eq!(cb.level(y), 1.0, "{rate} at {here}");
                }
                x.advance(a);
                y.advance(b);
            }
        }
    }
}

//! Timed motion for the front end, driven by the tick rather than by the clock.
//!
//! # Why a module rather than a `lerp` where it is needed
//!
//! There was no time-based interpolation anywhere in this workspace before
//! this: `fog::lerp` blends colour bands and `vex`'s UV interpolation walks
//! keyframes, and neither is reachable from a draw list. Menu motion needs one
//! shape used the same way in three places - a page change, the cursor, and
//! whatever comes next - so it is worth the module.
//!
//! # The clock rule
//!
//! **Nothing here reads the wall clock**, and the reason is not that menus are
//! part of the simulation - they are not. It is that `--screenshot`, `--until`
//! and `--ticks` have to produce the same picture twice. A tween advanced by
//! `Instant::now` would make a captured frame depend on how fast the machine
//! that captured it happened to be, and two runs of the same command would
//! differ for a reason nothing in the command says. So [`Tween::advance`] takes
//! the same fixed `dt` the stage above it is already stepping with. See
//! `docs/architecture/determinism.md`, whose rules this follows even though it
//! is outside what they bind.

/// A value on its way from one number to another.
///
/// Holds no start and end of its own: a page change animates several quantities
/// at once - scale, alpha, offset - and they share one clock. So this is the
/// clock, and callers read [`Self::eased`] to shape whatever they are moving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tween {
    elapsed: f32,
    duration: f32,
}

impl Tween {
    /// A tween that will run for `duration` seconds, starting now.
    ///
    /// A duration of zero or less is allowed and lands [`Self::done`]
    /// immediately, which is what the disc's own `transition="0"` screens want:
    /// they cut rather than move, and expressing that as "a transition of no
    /// length" keeps one code path instead of two.
    #[must_use]
    pub fn new(duration: f32) -> Self {
        Self {
            elapsed: 0.0,
            duration: duration.max(0.0),
        }
    }

    /// Moves it on by one tick's worth of time.
    ///
    /// `dt` is the fixed step the caller is already using. Clamped at the
    /// duration rather than allowed to overshoot, so [`Self::progress`] is
    /// always in `0..=1` and a caller cannot read a scale past the one the
    /// transition ends on.
    pub fn advance(&mut self, dt: f32) {
        self.elapsed = (self.elapsed + dt.max(0.0)).min(self.duration);
    }

    /// Whether it has arrived.
    #[must_use]
    pub fn done(&self) -> bool {
        self.elapsed >= self.duration
    }

    /// How far along, linearly, in `0..=1`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.duration <= 0.0 {
            return 1.0;
        }
        (self.elapsed / self.duration).clamp(0.0, 1.0)
    }

    /// How far along, shaped.
    ///
    /// **The curve is invented.** Nothing in the disc's data states one, and a
    /// capture of the original's page change gives only its shape: the outgoing
    /// page's scale grows by 0.026, 0.027, 0.026, 0.026, 0.035, 0.053 over its
    /// first six frames, so the motion *accelerates* rather than running
    /// linearly or easing out. This is the simplest curve with that property,
    /// picked to match the measurement's shape rather than derived from
    /// anything. See `docs/ui/menus-original.md`, which scores it accordingly.
    ///
    /// If someone later reads the real curve out of the executable, this is the
    /// one function to change.
    #[must_use]
    pub fn eased(&self) -> f32 {
        let t = self.progress();
        t * t
    }

    /// [`Self::eased`] as it stood `back` seconds ago, never before the start: what a draw that
    /// lands between two fixed steps shows, `back` being the part of a step it is short of the
    /// next one.
    #[must_use]
    pub fn eased_back(&self, back: f32) -> f32 {
        let earlier = Self {
            elapsed: (self.elapsed - back.max(0.0)).max(0.0),
            duration: self.duration,
        };
        earlier.eased()
    }

    /// [`Self::eased`] of the time still to run, as it stood `back` seconds ago: the curve a motion
    /// played in reverse follows, one at the start and zero on arrival.
    #[must_use]
    pub fn eased_reversed(&self, back: f32) -> f32 {
        let elapsed = (self.elapsed - back.max(0.0)).max(0.0);
        let mirrored = Self {
            elapsed: self.duration - elapsed,
            duration: self.duration,
        };
        if self.duration <= 0.0 {
            0.0
        } else {
            mirrored.eased()
        }
    }

    /// `from` to `to`, along [`Self::eased`].
    #[must_use]
    pub fn between(&self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.eased()
    }
}

/// How long a value marquee sits still at each end before it moves again.
///
/// **Ours**, picked rather than measured: the front end's value column is
/// this build's own invention (see `menu::VALUE_RIGHT`), so there is no
/// original marquee to time this against. A second is long enough to start
/// and finish reading a short overflow before it moves, and short enough that
/// a long device name does not feel stuck.
pub const MARQUEE_HOLD: f32 = 1.0;

/// How fast a value marquee's text moves once it is moving, in pixels a
/// second of the 480x272 space the rows are laid out in.
///
/// **Ours**, for the same reason [`MARQUEE_HOLD`] is. Picked to cross a
/// typical adapter label's overflow - a few hundred pixels - in a couple of
/// seconds, which read faster than a hold and slower than a blur in manual
/// testing.
pub const MARQUEE_SPEED: f32 = 60.0;

/// How far left an overflowing value's text should sit right now, given how
/// long it has held focus.
///
/// A pure function of elapsed time instead of a stateful player: *when* to
/// reset that elapsed time back to zero - a row losing focus, or its value
/// changing under an unmoved cursor - is a decision about which row is
/// focused, not about the clock, so it belongs to the caller
/// (`MenuStage::tick`) and not here.
///
/// `overflow` is how many pixels too wide the text is for its column
/// (`text_width - column_width`, zero or less meaning it already fits).
/// Holds at each end for [`MARQUEE_HOLD`] seconds, slides between them at
/// [`MARQUEE_SPEED`] pixels a second, and bounces back rather than cutting -
/// a jump-reset mid-word is exactly the kind of motion that reads as broken.
/// Returns `0.0`, unconditionally, for text that already fits: there is
/// nothing to scroll, and a caller that skipped the `overflow <= 0.0` check
/// itself still gets the resting position rather than a division by zero.
#[must_use]
pub fn marquee_offset(elapsed: f32, overflow: f32) -> f32 {
    if overflow <= 0.0 {
        return 0.0;
    }
    let scroll = overflow / MARQUEE_SPEED;
    let cycle = 2.0 * MARQUEE_HOLD + 2.0 * scroll;
    let t = elapsed.max(0.0) % cycle;
    if t < MARQUEE_HOLD {
        0.0
    } else if t < MARQUEE_HOLD + scroll {
        (t - MARQUEE_HOLD) * MARQUEE_SPEED
    } else if t < 2.0 * MARQUEE_HOLD + scroll {
        overflow
    } else {
        overflow - (t - 2.0 * MARQUEE_HOLD - scroll) * MARQUEE_SPEED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 60 Hz step lands exactly on the end rather than a hair short of it.
    #[test]
    fn a_tween_arrives_and_stops() {
        let mut tween = Tween::new(0.5);
        for _ in 0..30 {
            tween.advance(1.0 / 60.0);
        }
        assert!(tween.done(), "half a second of 60 Hz ticks is 0.5 s");
        assert!((tween.progress() - 1.0).abs() < f32::EPSILON);
    }

    /// Overshooting a tick does not overshoot the value, which is what lets a
    /// caller read the scale without clamping at every site.
    #[test]
    fn a_late_tick_cannot_push_it_past_the_end() {
        let mut tween = Tween::new(0.5);
        tween.advance(10.0);
        assert!((tween.progress() - 1.0).abs() < f32::EPSILON);
        assert!((tween.between(1.0, 2.0) - 2.0).abs() < f32::EPSILON);
    }

    /// A draw between two steps reads the tween part-way back from the last step: strictly
    /// before it while it is moving, the step itself at no distance, never before the start.
    #[test]
    fn a_draw_between_steps_reads_the_tween_part_way_back() {
        let mut tween = Tween::new(0.5);
        for _ in 0..10 {
            tween.advance(1.0 / 60.0);
        }
        let mut before = tween;
        before.advance(-1.0);
        let mut earlier = Tween::new(0.5);
        for _ in 0..9 {
            earlier.advance(1.0 / 60.0);
        }
        let half = tween.eased_back(0.5 / 60.0);
        assert!(half > earlier.eased() && half < tween.eased(), "{half}");
        assert_eq!(tween.eased_back(0.0), tween.eased());
        assert_eq!(Tween::new(0.5).eased_back(1.0), 0.0);
    }

    /// The endpoints are exact. An eased curve that misses them by a rounding
    /// error leaves a page permanently a fraction of a pixel out of place.
    #[test]
    fn the_ends_are_exact() {
        let tween = Tween::new(0.5);
        assert!((tween.between(4.0, 9.0) - 4.0).abs() < f32::EPSILON);

        let mut arrived = Tween::new(0.5);
        arrived.advance(0.5);
        assert!((arrived.between(4.0, 9.0) - 9.0).abs() < f32::EPSILON);
    }

    /// It only ever moves forwards, which is what a caller reading a scale off
    /// it depends on to avoid a visible stutter.
    #[test]
    fn it_is_monotonic_in_between() {
        let mut tween = Tween::new(0.5);
        let mut last = tween.eased();
        for _ in 0..30 {
            tween.advance(1.0 / 60.0);
            let now = tween.eased();
            assert!(now >= last, "went backwards: {last} then {now}");
            last = now;
        }
    }

    /// A zero-length transition is a cut, not a division by zero. The disc
    /// authors `transition="0"` on several screens.
    #[test]
    fn a_transition_of_no_length_is_already_over() {
        let tween = Tween::new(0.0);
        assert!(tween.done());
        assert!((tween.progress() - 1.0).abs() < f32::EPSILON);
        assert!((tween.between(0.0, 5.0) - 5.0).abs() < f32::EPSILON);
    }

    /// Text that already fits never moves, at any elapsed time.
    #[test]
    fn a_value_that_fits_does_not_scroll() {
        assert_eq!(marquee_offset(0.0, 0.0), 0.0);
        assert_eq!(marquee_offset(100.0, 0.0), 0.0);
        assert_eq!(marquee_offset(100.0, -20.0), 0.0);
    }

    /// The first second is a hold at the start, so a reader gets a beat before
    /// anything moves.
    #[test]
    fn an_overflowing_value_holds_at_the_start() {
        assert_eq!(marquee_offset(0.0, 120.0), 0.0);
        assert_eq!(marquee_offset(MARQUEE_HOLD - 0.01, 120.0), 0.0);
    }

    /// Past the starting hold it slides at exactly [`MARQUEE_SPEED`].
    #[test]
    fn it_slides_at_the_stated_speed() {
        let offset = marquee_offset(MARQUEE_HOLD + 0.5, 120.0);
        assert!(
            (offset - 0.5 * MARQUEE_SPEED).abs() < f32::EPSILON,
            "{offset}"
        );
    }

    /// It reaches the full overflow and holds there, rather than overshooting
    /// or bouncing early.
    #[test]
    fn it_holds_at_the_end_once_it_arrives() {
        let overflow = 120.0;
        let scroll = overflow / MARQUEE_SPEED;
        let at_arrival = marquee_offset(MARQUEE_HOLD + scroll, overflow);
        assert!((at_arrival - overflow).abs() < f32::EPSILON, "{at_arrival}");
        let mid_hold = marquee_offset(MARQUEE_HOLD + scroll + MARQUEE_HOLD - 0.01, overflow);
        assert!((mid_hold - overflow).abs() < f32::EPSILON, "{mid_hold}");
    }

    /// A full cycle bounces back to zero rather than jump-cutting: the offset
    /// just past the end hold is less than the offset just before it, and the
    /// whole cycle repeats identically.
    #[test]
    fn it_bounces_back_rather_than_cutting() {
        let overflow = 120.0;
        let scroll = overflow / MARQUEE_SPEED;
        let cycle = 2.0 * MARQUEE_HOLD + 2.0 * scroll;
        let just_after_end_hold = marquee_offset(2.0 * MARQUEE_HOLD + scroll + 0.5, overflow);
        assert!(
            just_after_end_hold < overflow,
            "{just_after_end_hold} should have started easing back"
        );
        let one_cycle_later = marquee_offset(0.3 + cycle, overflow);
        let first_time = marquee_offset(0.3, overflow);
        assert!(
            (one_cycle_later - first_time).abs() < 0.01,
            "the cycle should repeat: {first_time} then {one_cycle_later}"
        );
    }

    /// The curve accelerates, which is the one property the capture actually
    /// shows: the outgoing page's scale steps grow rather than shrink.
    #[test]
    fn the_curve_accelerates_the_way_the_capture_does() {
        let mut tween = Tween::new(1.0);
        let mut steps = Vec::new();
        let mut last = tween.eased();
        for _ in 0..10 {
            tween.advance(0.1);
            steps.push(tween.eased() - last);
            last = tween.eased();
        }
        for pair in steps.windows(2) {
            assert!(pair[1] > pair[0], "steps must grow: {steps:?}");
        }
    }
}

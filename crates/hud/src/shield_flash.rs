//! The shield bar's post-hit flash and blink, Pulse's and HD's pairs of timers: what a HUD
//! remembers between ticks to dim its energy bar after a hit. Display state, never hashed.

use crate::Readout;

/// One craft's timers.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldFlash {
    /// `Hud_UpdateEnergyBar`'s `hud+0x118`: the shield percentage as of the
    /// previous tick. Seeded `0.0`.
    prev: f32,
    /// `Hud_UpdateEnergyBar`'s `hud+0x11c`, the post-hit flash accumulator:
    /// `0.0` is "not flashing", it counts up while running and wraps to `0.0` at
    /// `1.0`. See [`shield_flash_step`].
    timer: f32,
    /// `Hud_UpdateEnergyBar`'s `hud+0x1dc`, the blink accumulator: freezes
    /// rather than resets when nothing blinks. See [`shield_blink_step`].
    blink: f32,
    /// HD's `hud+0x10c`: the previous tick's percentage, for [`Self::timer_whole`].
    prev_whole: f32,
    /// HD's `hud+0x110`, the post-hit timer, armed by a drop of the truncated
    /// whole percentage. See [`shield_flash_step_whole`].
    timer_whole: f32,
    /// HD's `hud+0x1e8`, the flash accumulator gated on [`Self::timer_whole`].
    blink_whole: f32,
}

impl ShieldFlash {
    /// One tick: the flash, then the blink that reads it, then HD's twin of the pair.
    /// `percent` is the shield pool as a percentage and `absorbing` whether the
    /// pickup-absorb window is open. **After every writer of the shield pool this tick has
    /// run**, so a hit flashes on the tick it lands rather than one late.
    pub fn advance(&mut self, percent: f32, absorbing: bool, dt: f32) {
        let critical = percent <= oag_physics::damage::CRITICAL_PERCENT;
        (self.timer, self.prev) = shield_flash_step(self.timer, self.prev, percent, dt);
        self.blink = shield_blink_step(self.blink, critical || self.timer > 0.0 || absorbing, dt);
        (self.timer_whole, self.prev_whole) =
            shield_flash_step_whole(self.timer_whole, self.prev_whole, percent, dt);
        let blinking = critical || self.timer_whole > 0.0 || absorbing;
        self.blink_whole = shield_blink_step(self.blink_whole, blinking, dt);
    }

    /// Puts what the bar shows into `readout`.
    pub fn show(&self, readout: &mut Readout) {
        readout.shield_flashing = self.timer > 0.0;
        readout.shield_blink_phase = crate::live::Live::new(self.blink);
        readout.shield_flashing_whole = self.timer_whole > 0.0;
        readout.shield_blink_phase_whole = crate::live::Live::new(self.blink_whole);
    }
}

/// The shield bar's post-hit flash, one tick of `Hud_UpdateEnergyBar`'s own
/// `hud+0x118`/`hud+0x11c` pair.
///
/// **Ported literally as an up-counter that wraps, not rewritten as a
/// down-counting timer.** The decompiled branch is `if (dropped ||
/// timer_running) { timer += dt; if (timer >= 1.0) timer = 0.0; }` - so once
/// the timer is already running, a *further* drop during the window changes
/// nothing, because `timer_running` alone already satisfies the `||`.
/// [shield.md]'s own prose calls this "re-armed by any further drop before it
/// expires", but that describes the *outcome* under sustained contact (every
/// tick re-tests the drop condition, so the window effectively never lapses
/// while the pool keeps falling), not a literal reset - the branch itself
/// never re-arms an already-running timer early. This follows the branch.
///
/// Returns `(next_timer, next_prev)`. `next_timer > 0.0` is "flashing this
/// frame"; `next_prev` is this tick's percentage, threaded back in as next
/// tick's "previous".
///
/// [shield.md]: ../../../docs/ghidra/functions/psp-pulse-usa/shield.md#hud_updateenergybar-0x0881c638-tints-the-bar-from-a-20-threshold-not-a-gradient
pub fn shield_flash_step(timer: f32, prev: f32, current: f32, dt: f32) -> (f32, f32) {
    flash_step(timer, current, dt, current < prev)
}

/// [`shield_flash_step`] with HD's drop test: the percentages compared after
/// truncation to whole numbers, as `Hud_UpdateShieldReadout`'s `fctiwz` pair
/// does. A fall inside one whole percent arms nothing.
pub fn shield_flash_step_whole(timer: f32, prev: f32, current: f32, dt: f32) -> (f32, f32) {
    flash_step(timer, current, dt, current.trunc() < prev.trunc())
}

fn flash_step(timer: f32, current: f32, dt: f32, dropped: bool) -> (f32, f32) {
    let mut timer = timer;
    if dropped || timer > 0.0 {
        timer += dt;
        if timer >= 1.0 {
            timer = 0.0;
        }
    }
    (timer, current)
}

/// The shield bar's blink accumulator, one tick of `Hud_UpdateEnergyBar`'s
/// own `hud+0x1dc`.
///
/// **Freezes rather than resets when `blinking` is false** - the decompiled
/// branch only advances `hud+0x1dc` inside the blink condition at all, so a
/// tick where nothing blinks leaves the accumulator exactly where it was,
/// and the next blink resumes from that phase rather than starting fresh.
/// Wraps to `0.0` once it exceeds `1.0`, the same up-counting shape
/// [`shield_flash_step`] uses for `hud+0x11c`. See
/// `docs/ghidra/functions/psp-pulse-usa/shield.md` ("HUD_UpdateEnergyBar: the absorb flash").
pub fn shield_blink_step(timer: f32, blinking: bool, dt: f32) -> f32 {
    if !blinking {
        return timer;
    }
    let timer = timer + dt;
    if timer > 1.0 { 0.0 } else { timer }
}

#[cfg(test)]
mod shield_flash_tests {
    use super::{shield_flash_step, shield_flash_step_whole};

    /// One 60 Hz tick, the fixed step a race runs at.
    const DT: f32 = 1.0 / 60.0;

    /// A drop arms the flash on the very tick it happens.
    #[test]
    fn a_drop_arms_the_flash_immediately() {
        let (timer, prev) = shield_flash_step(0.0, 100.0, 60.0, DT);
        assert!(timer > 0.0);
        assert_eq!(prev, 60.0);
    }

    /// No drop, and no flash already running, leaves the timer at zero - a
    /// rising or level percentage never arms it.
    #[test]
    fn holding_or_rising_does_not_arm_it() {
        let (timer, _) = shield_flash_step(0.0, 60.0, 60.0, DT);
        assert_eq!(timer, 0.0);
        let (timer, _) = shield_flash_step(0.0, 60.0, 80.0, DT);
        assert_eq!(timer, 0.0);
    }

    /// The window is roughly a second: still flashing at half a second in,
    /// expired past 1.1 - bounds rather than an exact tick count, since
    /// accumulating `1.0 / 60.0` sixty times in `f32` may land either side of
    /// `1.0`.
    #[test]
    fn the_window_is_about_one_second() {
        // Tick 0 is the drop itself; every tick after holds the percentage
        // level, so only the timer's own "already running" arm keeps it
        // going - exactly what a single isolated hit looks like.
        let (mut timer, mut prev) = shield_flash_step(0.0, 100.0, 60.0, DT);
        for _ in 0..29 {
            (timer, prev) = shield_flash_step(timer, prev, prev, DT);
        }
        assert!(timer > 0.0, "still flashing half a second after the drop");

        for _ in 0..40 {
            (timer, prev) = shield_flash_step(timer, prev, prev, DT);
        }
        assert_eq!(
            timer, 0.0,
            "expired: 1.1s have passed since the drop with no further one"
        );
    }

    /// HD arms on a drop of the truncated whole percentage: 60.9 to 60.2 is a
    /// fall inside one whole percent and arms nothing, 60.2 to 59.9 crosses
    /// one and does. Pulse's step arms on both. Measured on the running
    /// original through the HUD's own timer, three reps each.
    #[test]
    fn hd_arms_only_on_a_whole_percent_drop() {
        let (timer, _) = shield_flash_step_whole(0.0, 60.9, 60.2, DT);
        assert_eq!(timer, 0.0, "inside one whole percent");
        let (timer, _) = shield_flash_step_whole(0.0, 60.2, 59.9, DT);
        assert!(timer > 0.0, "across one");
        let (timer, _) = shield_flash_step(0.0, 60.9, 60.2, DT);
        assert!(timer > 0.0, "Pulse's float compare arms on the same fall");
        let (timer, _) = shield_flash_step_whole(0.0, 30.0, 40.0, DT);
        assert_eq!(timer, 0.0, "a rise arms nothing");
    }

    /// A further drop mid-window changes nothing, per the branch rather than
    /// the prose - see [`shield_flash_step`]'s own doc comment.
    #[test]
    fn a_further_drop_mid_window_does_not_reset_it() {
        let (timer_a, prev_a) = shield_flash_step(0.0, 100.0, 60.0, DT);
        let (timer_b, _) = shield_flash_step(timer_a, prev_a, 40.0, DT);
        // Both branches of the `||` are satisfied on this second tick, and
        // the accumulation is the same either way: one `dt` further on from
        // `timer_a`, not reset to it.
        assert_eq!(timer_b, timer_a + DT);
    }
}

#[cfg(test)]
mod shield_blink_tests {
    use super::shield_blink_step;

    /// One 60 Hz tick, the fixed step a race runs at.
    const DT: f32 = 1.0 / 60.0;

    /// Not blinking: the accumulator does not move at all.
    #[test]
    fn not_blinking_leaves_the_timer_alone() {
        assert_eq!(shield_blink_step(0.4, false, DT), 0.4);
    }

    /// Blinking: the accumulator advances by `dt`, same as the flash's own.
    #[test]
    fn blinking_advances_by_dt() {
        assert_eq!(shield_blink_step(0.4, true, DT), 0.4 + DT);
    }

    /// Freezes rather than resets: a run that stops blinking mid-cycle and
    /// starts again later resumes from where it left off, not from zero -
    /// the discriminating behaviour against [`shield_flash_step`], which
    /// this shares the up-counting shape with but not the reset rule.
    #[test]
    fn a_gap_in_blinking_does_not_reset_the_phase() {
        let mut timer = 0.0;
        for _ in 0..10 {
            timer = shield_blink_step(timer, true, DT);
        }
        let frozen = timer;
        for _ in 0..20 {
            timer = shield_blink_step(timer, false, DT);
        }
        assert_eq!(timer, frozen, "not blinking must not move the accumulator");
        timer = shield_blink_step(timer, true, DT);
        assert_eq!(
            timer,
            frozen + DT,
            "resumes from the frozen phase, not zero"
        );
    }

    /// Wraps to zero once it exceeds one second, not at exactly one second -
    /// `1.0 < accum`, not `<=`, in the decompile. A `0.3` step lands the
    /// crossing well clear of `f32` rounding at the boundary, unlike
    /// accumulating sixty `1.0 / 60.0` ticks would.
    #[test]
    fn wraps_past_one_second() {
        let mut timer = 0.0;
        for _ in 0..3 {
            timer = shield_blink_step(timer, true, 0.3);
        }
        assert!((0.89..0.91).contains(&timer), "0.9s in: {timer}");
        timer = shield_blink_step(timer, true, 0.3);
        assert_eq!(timer, 0.0, "1.2s crosses 1.0 and wraps: {timer}");
    }
}

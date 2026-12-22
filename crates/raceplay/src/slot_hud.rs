//! The HUD state one craft's screen animates from, kept per slot.
//!
//! A full-screen HUD reads one craft's, the primary slot's. A split-screen race
//! draws a HUD per view, and each of those needs its own flash timers and bar
//! chases, so the state is an array indexed by slot rather than a handful of
//! `RaceView` fields. Every field is render-side and out of the hash.
//!
//! The primary slot's entry is exactly what the fields it replaced were, advanced
//! at the same point of the tick; the other slots' entries are advanced only while
//! a split is drawn ([`crate::RaceView::advance_slot_huds`]), so a race with one view does
//! what it always did.

use super::*;

/// The shield bar's and the other bars' memory, plus a split view's reticle.
#[derive(Clone, Debug, Default)]
pub(super) struct SlotHud {
    /// Each other craft's multiplayer-tag fade as this view sees it, `0..=1`
    /// (`oag_hud::player_tags::step_fade`). Display only.
    pub(super) tag_fade: [f32; oag_gameplay::MAX_SHIPS],
    /// `Hud_UpdateEnergyBar`'s `hud+0x118`: the shield percentage as of the
    /// previous tick. Seeded `0.0`.
    pub(super) shield_flash_prev: f32,
    /// `Hud_UpdateEnergyBar`'s `hud+0x11c`, the post-hit flash accumulator:
    /// `0.0` is "not flashing", it counts up while running and wraps to `0.0` at
    /// `1.0`. See [`shield_flash_step`].
    pub(super) shield_flash_timer: f32,
    /// `Hud_UpdateEnergyBar`'s `hud+0x1dc`, the blink accumulator: freezes
    /// rather than resets when nothing blinks. See [`shield_blink_step`].
    pub(super) shield_blink_timer: f32,
    /// HD's `hud+0x10c`: the previous tick's percentage, for [`Self::shield_flash_timer_whole`].
    pub(super) shield_flash_prev_whole: f32,
    /// HD's `hud+0x110`, the post-hit timer, armed by a drop of the truncated
    /// whole percentage. See [`shield_flash_step_whole`].
    pub(super) shield_flash_timer_whole: f32,
    /// HD's `hud+0x1e8`, the flash accumulator gated on
    /// [`Self::shield_flash_timer_whole`].
    pub(super) shield_blink_timer_whole: f32,
    /// The running Shield's seconds left last tick, and what it started with: a rise of the
    /// timer is a new shield. See [`Self::watch_shield`].
    pub(super) shield_seconds_prev: f32,
    pub(super) shield_seconds_started: f32,
    /// 2048's `EnergyBarDelay`, the lagging shield fraction
    /// ([`oag_hud::Readout::energy_bar_delay_fraction`]).
    pub(super) energy_bar_delay_fraction: f32,
    /// 2048's `ThrustBar` chase in percent
    /// ([`oag_hud::Readout::thrust_chase_percent`]).
    pub(super) thrust_chase_percent: f32,
    /// 2048's `hud+0x230`: the held weapon the pickup icon last showed, `None` for nothing.
    pub(super) pickup_held_prev: Option<oag_tables::weapons::Weapon>,
    /// The weapon the pickup icon last showed, kept after release so the icon's collapse can
    /// draw it ([`oag_hud::Readout::pickup_releasing`]).
    pub(super) pickup_last: Option<oag_tables::weapons::Weapon>,
    /// 2048's `hud+0x228`: seconds of the grant announcement left
    /// ([`oag_hud::Readout::pickup_announcing`]).
    pub(super) pickup_announce_left: f32,
    /// How far 2048's `PickupParent` has flown along y since the announcement ended, in layout
    /// pixels: `dt * 1800.0` a frame (`Hud_UpdatePickupIcon`). `0.0` while announcing or holding
    /// nothing. Unclamped; the draw stops at the slot ([`oag_hud::Readout::pickup_fly`]).
    pub(super) pickup_fly_travel: f32,
    /// 2048's pop-in, as `[hud+0x220 - 1, hud+0x224]`: the icon's width above its table width,
    /// `9` falling to `0`, and its height over its table height, `0` rising to `1`
    /// ([`oag_hud::Readout::pickup_pop`]). Only the frame where nothing is held and the height
    /// has run out re-arms it, so a swap of one held weapon for another does not pop again.
    pub(super) pickup_pop: [f32; 2],
    /// Seconds the slot has held a weapon, `None` while it is empty: the gifted Cannon's grant
    /// blink ([`oag_hud::GiftBar::held_for`]).
    pub(super) held_for: Option<f32>,
    /// The held pickup's backdrop and icon fade ([`oag_hud::Readout::pickup_fade`]).
    pub(super) pickup_fade: oag_hud::pickup_fade::Fade,
    /// The look of the mod pickup last held, kept so its fade-out after use draws what its
    /// fade-in drew ([`oag_hud::ext_draws::Outputs::pickup_look`]). Display only.
    pub(super) pickup_look: Option<oag_tables::pickup_look::PickupLook>,
    /// The fade's timer rate in units per second, `0.0` for a title that plays none. Set by
    /// `Race::watch_laps` from the title's art, the one place a loaded race meets it.
    pub(super) pickup_fade_rate: f32,
    /// Pilot Assist's HUD indicator timers, off this slot's own assist state.
    pub(super) assist_indicator: oag_hud::assist::Indicator,
    /// The reticle of a split-screen view on a slot that is not the primary.
    /// **Display only**: the primary's sight is `RaceView::sight`, and the
    /// weapons code reads that one, so a second person's fire does not wait on
    /// this lock. Unused in the primary's entry.
    pub(super) sight: sight::Sight,
    /// What [`Self::sight`] said last tick.
    pub(super) sight_state: sight::State,
    /// `RaceView::sight_aim` for this slot's reticle.
    pub(super) sight_aim: Option<(u8, sight::Projected)>,
    /// This view's HUD message lines. One per slot so that each person's own
    /// perfect-lap, lap-record and final-lap lines show in their own view; a
    /// slot nobody flies never has one raised. Render-side, out of the hash.
    pub(super) messages: oag_hud::messages::MessageBoard,
    /// This slot's lap-crossing lines, or `None` for a title with no message
    /// slots. Set for every slot by `Race::watch_laps`, fed only for the slots a
    /// person on this machine flies.
    pub(super) lap_watch: Option<super::lap_messages::LapWatch>,
    /// The incoming-weapon warnings ([`oag_hud::incoming`]); only the viewer's own slot is
    /// ever raised.
    pub(super) incoming: oag_hud::incoming::Warnings,
    /// Whether this title raises them ([`oag_title::HudArt::incoming_warnings`]). Set by
    /// `Race::watch_laps`, which is where a loaded race meets the title's art.
    pub(super) incoming_enabled: bool,
    /// Detonator's streak line and recoloured pips, off this slot's cannon.
    pub(super) chain: super::detonator_hud::ChainWatch,
    /// 2048's `+N` award line, fed from the event tally on the primary slot.
    pub(super) xp: super::xp_tally::XpLines,
    /// Zone Battle's bar effects ([`oag_hud::zone_battle::effects`]); the primary slot's alone.
    pub(super) bar_effects: oag_hud::zone_battle::effects::Effects,
    /// The tick of the last spend [`Self::bar_effects`] was told of.
    pub(super) bar_spend_seen: Option<u64>,
}

/// 2048's `EnergyBarDelay` factor, `Hud_UpdateEnergyBar`'s own `0.1`, applied
/// once per tick and not `dt`-scaled: a literal per-tick port at the fixed 60 Hz.
const ENERGY_BAR_DELAY_RATE: f32 = 0.1;

/// 2048's `ThrustBar` rise rate: `100 * 1.4` percent per second, the
/// `0x3fb33333` the HUD update multiplies its `dt * 100` by.
const THRUST_CHASE_RISE_PER_SECOND: f32 = 140.0;

/// 2048's `ThrustBar` fall rate, percent per second: the bare `dt * 100`.
const THRUST_CHASE_FALL_PER_SECOND: f32 = 100.0;

/// How long the pickup grant announcement stays up: `Hud_UpdatePickupIcon`'s `1.0` stored at
/// `hud+0x228` when the held weapon changes (`0x3f800000`).
pub(super) const PICKUP_ANNOUNCE_SECONDS: f32 = 1.0;

/// The speed of the grant's fly to the slot along y, layout pixels a second: the `0x44e10000`
/// (1800.0) `Hud_UpdatePickupIcon` multiplies `dt` by.
pub(super) const PICKUP_FLY_PIXELS_PER_SECOND: f32 = 1800.0;

/// The width multiplier's start above its rest value of `1`, and its fall per second
/// (`Hud_UpdatePickupIcon`: `10.0` and `70.0`).
const POP_WIDE_START: f32 = 9.0;
const POP_WIDE_PER_SECOND: f32 = 70.0;
/// The height multiplier's rise per second when held, and its fall when nothing is.
const POP_HIGH_RISE_PER_SECOND: f32 = 7.0;
const POP_HIGH_FALL_PER_SECOND: f32 = 10.0;

impl SlotHud {
    /// One tick of every bar, in the order the original's update runs them:
    /// the flash, then the blink that reads it, HD's twin of the pair, 2048's
    /// lag and then its thrust chase.
    ///
    /// `percent` is the shield pool as a percentage, `fraction` the same as
    /// `0..=1`, `thrust` the craft's thrust state clamped to `0..=100`, and
    /// `absorbing` whether the pickup-absorb window is open. **After every writer
    /// of the shield pool this tick has run**, so a hit flashes on the tick it
    /// lands rather than one late.
    ///
    /// The thrust chase's target is **chosen, not measured**; its rates are the
    /// original's. See [`oag_hud::Readout::thrust_chase_percent`].
    pub(super) fn advance(
        &mut self,
        percent: f32,
        fraction: f32,
        thrust: f32,
        absorbing: bool,
        held: Option<oag_tables::weapons::Weapon>,
        dt: f32,
    ) {
        let (timer, prev) =
            shield_flash_step(self.shield_flash_timer, self.shield_flash_prev, percent, dt);
        self.shield_flash_timer = timer;
        self.shield_flash_prev = prev;

        let blinking = percent <= oag_physics::damage::CRITICAL_PERCENT || timer > 0.0 || absorbing;
        self.shield_blink_timer = shield_blink_step(self.shield_blink_timer, blinking, dt);

        let (timer, prev) = shield_flash_step_whole(
            self.shield_flash_timer_whole,
            self.shield_flash_prev_whole,
            percent,
            dt,
        );
        self.shield_flash_timer_whole = timer;
        self.shield_flash_prev_whole = prev;
        let blinking = percent <= oag_physics::damage::CRITICAL_PERCENT || timer > 0.0 || absorbing;
        self.shield_blink_timer_whole =
            shield_blink_step(self.shield_blink_timer_whole, blinking, dt);

        self.energy_bar_delay_fraction +=
            (fraction - self.energy_bar_delay_fraction) * ENERGY_BAR_DELAY_RATE;

        self.advance_pickup_announcement(held, dt);
        self.held_for = held.map(|_| self.held_for.map_or(dt, |seconds| seconds + dt));
        if self.pickup_fade_rate > 0.0 {
            self.pickup_fade.advance(held, self.pickup_fade_rate, dt);
        }

        let tick = 1.0 / 60.0;
        let value = self.thrust_chase_percent;
        self.thrust_chase_percent = if value < thrust {
            (value + THRUST_CHASE_RISE_PER_SECOND * tick).min(thrust)
        } else {
            (value - THRUST_CHASE_FALL_PER_SECOND * tick).max(thrust)
        };
    }
}

impl SlotHud {
    /// Remembers what the running Shield started with, from its timer: the original keeps the
    /// start beside the timer (`slot+0x1bc`), ours keeps only the time left, and every source
    /// that arms it (pickup, Eliminator) raises it.
    pub(super) fn watch_shield(&mut self, seconds: f32) {
        if seconds > self.shield_seconds_prev {
            self.shield_seconds_started = seconds;
        }
        self.shield_seconds_prev = seconds;
    }

    /// `seconds` left as a fraction of what the running Shield started with, `0.0` with none up.
    pub(super) fn shield_fraction_left(&self, seconds: f32) -> f32 {
        if seconds <= 0.0 || self.shield_seconds_started <= 0.0 {
            return 0.0;
        }
        (seconds / self.shield_seconds_started).min(1.0)
    }

    /// One frame of `Hud_UpdatePickupIcon`'s announcement timer: a change of the held weapon to
    /// a new one arms it, the same frame takes `dt` off, and nothing held clears the memory so
    /// the next grant announces even if it is the same weapon again. On the frame the timer
    /// reaches zero, and every frame after, the icon flies on: the distance grows by
    /// `dt * 1800.0`.
    fn advance_pickup_announcement(&mut self, held: Option<oag_tables::weapons::Weapon>, dt: f32) {
        if held != self.pickup_held_prev {
            self.pickup_held_prev = held;
            if held.is_some() {
                self.pickup_announce_left = PICKUP_ANNOUNCE_SECONDS;
            }
        }
        self.pickup_announce_left = if held.is_some() {
            (self.pickup_announce_left - dt).max(0.0)
        } else {
            0.0
        };
        if held.is_some() {
            self.pickup_last = held;
            self.pickup_pop[0] = (self.pickup_pop[0] - dt * POP_WIDE_PER_SECOND).max(0.0);
            self.pickup_pop[1] = (self.pickup_pop[1] + dt * POP_HIGH_RISE_PER_SECOND).min(1.0);
        } else if self.pickup_pop[1] > 0.0 {
            self.pickup_pop[1] = (self.pickup_pop[1] - dt * POP_HIGH_FALL_PER_SECOND).max(0.0);
        } else {
            self.pickup_pop = [POP_WIDE_START, 0.0];
        }
        self.pickup_fly_travel = if held.is_some() && self.pickup_announce_left <= 0.0 {
            self.pickup_fly_travel + dt * PICKUP_FLY_PIXELS_PER_SECOND
        } else {
            0.0
        };
    }
}

impl RaceSim {
    /// The held weapon's `damage` and `absorb` for the pickup bar's pills: the weapon whose icon
    /// the bar shows ([`Self::held_for_hud`], so a running Autopilot's too), when it is one the
    /// disc authors.
    ///
    /// Not the LeachBeam: its state is the one that computes the second figure from the beam's
    /// own fields (2048's twin reads `absorb * craft field / record field`), and HD's case for it
    /// is unread (`docs/formats/hd-hud.md`, "The DAMAGE and Absorb pills while a weapon is held").
    pub(super) fn pickup_figures(&self, slot: usize) -> Option<oag_hud::PickupFigures> {
        let weapon = self
            .held_for_hud(slot)
            .filter(|w| *w != oag_tables::weapons::Weapon::LeachBeam)?;
        let stats = self.weapon_stats()?;
        let absorb = self.absorb_figure(slot, weapon)?;
        let gift = (weapon == oag_tables::weapons::Weapon::Cannon)
            .then(|| self.gift_cannon_of(slot))
            .flatten();
        Some(oag_hud::PickupFigures {
            damage: gift.map_or_else(
                || stats.damage(weapon),
                |gift| gift.cannon.damage_per_bullet,
            ),
            absorb,
        })
    }

    /// The weapon `slot`'s pickup icon shows: the one held, or a running Autopilot's when
    /// nothing is held (`PlayerStatus_Update` forces the icon id to the Autopilot's while its
    /// running bit is set and the held id maps to none).
    pub(super) fn held_for_hud(&self, slot: usize) -> Option<oag_tables::weapons::Weapon> {
        let ship = &self.world.ships[slot];
        // A mod's own pickup (`Weapon::Extension`) is held as itself: the HUD draws the icon
        // and backdrop its look names (`crate::extension_pickup`), none on a mod that
        // declares none.
        // A hand-back runs over a held pickup: the Autopilot shows, the pickup returns after.
        if ship.handback && ship.autopilot_timer > 0.0 {
            return Some(oag_tables::weapons::Weapon::Autopilot);
        }
        ship.pickup.weapon.or_else(|| {
            (ship.autopilot_timer > 0.0).then_some(oag_tables::weapons::Weapon::Autopilot)
        })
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
/// [shield.md]: ../../../../docs/ghidra/functions/psp-pulse-usa/shield.md#hud_updateenergybar-0x0881c638-tints-the-bar-from-a-20-threshold-not-a-gradient
pub(super) fn shield_flash_step(timer: f32, prev: f32, current: f32, dt: f32) -> (f32, f32) {
    flash_step(timer, current, dt, current < prev)
}

/// [`shield_flash_step`] with HD's drop test: the percentages compared after
/// truncation to whole numbers, as `Hud_UpdateShieldReadout`'s `fctiwz` pair
/// does. A fall inside one whole percent arms nothing.
pub(super) fn shield_flash_step_whole(timer: f32, prev: f32, current: f32, dt: f32) -> (f32, f32) {
    flash_step(timer, current, dt, current.trunc() < prev.trunc())
}

pub(super) fn flash_step(timer: f32, current: f32, dt: f32, dropped: bool) -> (f32, f32) {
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
pub(super) fn shield_blink_step(timer: f32, blinking: bool, dt: f32) -> f32 {
    if !blinking {
        return timer;
    }
    let timer = timer + dt;
    if timer > 1.0 { 0.0 } else { timer }
}

#[cfg(feature = "view")]
impl RaceView {
    /// One tick of the HUD bars of every slot a view is drawn for: the primary
    /// always, and with a split the other viewed slots too.
    ///
    /// Called from [`crate::Race::tick`] at the place the primary's four separate
    /// advances used to be, after the shield pool's last writer and after
    /// [`Self::advance_absorb_bursts`].
    pub(super) fn advance_slot_huds(&mut self, core: &SimRace) {
        let primary = core.player_slot();
        let viewed = self.viewport_count();
        let mut raises = std::mem::take(&mut self.incoming_raises);
        for slot in 0..MAX_SHIPS {
            if slot != primary && slot >= viewed {
                continue;
            }
            let ship = &core.sim.world.ships[slot];
            let pool = ship.physics.shield;
            let max = ship.handling.dimensions.shield;
            let percent = oag_physics::damage::percent(pool, max);
            let fraction = oag_hud::shield_fraction(pool, max);
            let thrust = ship.physics.thrust.clamp(0.0, 100.0);
            let absorbing = self.absorb_window_active(slot);
            let held = core.sim.held_for_hud(slot);
            let look = match held {
                Some(oag_tables::weapons::Weapon::Extension(kind)) => {
                    core.sim.extensions.pickup_look(slot, kind)
                }
                _ => None,
            };
            let acting = ship.physics.pilot_assist.acting;
            let (shown, dt) = (core.sim.pilot_assist_shown(slot), core.sim.dt);
            let hud = &mut self.huds[slot];
            hud.advance(percent, fraction, thrust, absorbing, held, dt);
            hud.watch_shield(ship.physics.shield_pickup_timer);
            if look.is_some() {
                hud.pickup_look = look;
            }
            hud.assist_indicator.advance(shown, acting, dt);
            if slot == primary {
                for icon in raises.drain(..) {
                    hud.incoming.raise(icon);
                }
            }
            hud.incoming.advance(dt);
            if slot == primary
                && let Some(cannon) = core.sim.detonator_cannon()
            {
                hud.chain.advance(cannon, dt);
            }
            if slot == primary
                && let Some(tally) = core.sim.xp_tally()
            {
                hud.xp.advance(tally, dt);
            }
            if slot == primary
                && let Some(bar) = core.zone_battle_bar(slot)
            {
                // By the spend's tick, so one made in a tick that was only simulated still plays.
                let made = bar.spend.map(|(tick, _)| tick);
                let new = made != hud.bar_spend_seen;
                hud.bar_spend_seen = made;
                let spent = bar.spend.filter(|_| new).map(|(_, end)| end);
                hud.bar_effects.step(dt, bar.fill, bar.trigger, spent);
            }
        }
    }
}

#[cfg(test)]
mod shield_flash_tests {
    use super::{shield_flash_step, shield_flash_step_whole};

    /// One 60 Hz tick, the same fixed step [`super::Race`] runs at.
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

    /// One 60 Hz tick, the same fixed step [`super::Race`] runs at.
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

//! The grid hover clamp: what `Craft_Update` carries in `entry+0x348`, written to every craft each
//! tick from the countdown clock.
//!
//! Wipeout HD's craft sits at a lower hover than its race value from the first frame of the
//! flyby, through the whole countdown, and for `2.46` s after the green light, because its
//! hover target is `min(base, entry+0x348) * 0.75` and `+0x348` is `3.0x` in the grid state and a
//! seconds timer after it. Read and measured in
//! [`hover-target.md`](../../../docs/ghidra/functions/ps3-hdfury-eu/hover-target.md); the numbers are
//! the title's [`oag_title::launch_hover::LaunchHover`].
//!
//! # What is chosen, not measured
//!
//! - The jitter is dropped: the clamp is the mean of the original's `3.000 .. 3.0765`.
//! - The timer's first step lands on the tick the grid state ends, the original's frame order
//!   being unread to the tick. At `1.0` unit a second that is `0.017` units of clamp.
//! - Every craft gets it, AI included: the original's release loop covers the craft array, and
//!   Time Trial's lone player was the only one measured.

use crate::RaceSim;
use oag_core::math::Vec3;
use oag_physics::ShipControls;
use oag_physics::grid_hold::GridSlot;
use oag_physics::hover::{MAX_PROBES, NormalMean, Rig, SpringLaw};
use oag_race::RaceState;
use oag_title::craft_laws::CraftLaws;
use oag_title::hover_rig::HoverRig;
use oag_title::launch_hover::LaunchHover;

/// The clamp on the pre-scale hover target at `world_tick`, for a race ticking at `dt` seconds.
///
/// On the grid it is the title's `grid_cap`; from the tick the grid state ends it grows by the
/// release rate for every second since, the first step included.
#[must_use]
pub fn cap_at(hover: &LaunchHover, world_tick: u64, dt: f32) -> f32 {
    let grid_cap = hover.grid_cap.value;
    if RaceState::thrust_gated(world_tick + 1) {
        return grid_cap;
    }
    grid_cap + hover.release_rate.value * released_ticks(world_tick) as f32 * dt
}

/// The physics rig a title's [`HoverRig`] describes, or Pulse's two-point law for `None`.
pub(crate) fn physics_rig(rig: Option<&HoverRig>) -> Rig {
    let Some(rig) = rig else {
        return Rig::TWO_POINT;
    };
    let mut offsets = [Vec3::ZERO; MAX_PROBES];
    let probes = rig.probes.value;
    for (slot, [x, y, z]) in offsets.iter_mut().zip(probes) {
        *slot = Vec3::new(*x, *y, *z);
    }
    Rig {
        offsets,
        count: u8::try_from(probes.len().min(MAX_PROBES)).expect("at most MAX_PROBES"),
        spring_share: rig.spring_share.value,
        derive_rear: !rig.cast_every_probe.value,
        along_normal: rig.along_hit_normal.value,
        normal_mean: if rig.quarter_sum_normal.value {
            NormalMean::QuarterSum
        } else if rig.plain_mean_normal.value {
            NormalMean::Mean
        } else {
            NormalMean::Normalised
        },
        sum_escapes: rig.sum_escapes.value,
        probe_escape: rig.probe_escape.value,
        mag_floor_escape: match rig.mag_floor_escape.value {
            oag_title::hover_rig::MagFloorEscape::Always => {
                oag_physics::hover::MagFloorEscape::Always
            }
            oag_title::hover_rig::MagFloorEscape::BelowFullLock => {
                oag_physics::hover::MagFloorEscape::BelowFullLock
            }
        },
        spring: if rig.four_corner_spring.value {
            SpringLaw::FourCorner
        } else {
            SpringLaw::Racing
        },
        align_projects_pitch_out: !rig.alignment_pitches.value,
        downforce_scaled: !rig.downforce_unscaled.value,
        snap: rig.snap.value.unwrap_or(0.0),
        brakes_off: rig.brakes_off.value,
        grid_damped: rig.grid_damped.value,
    }
}

/// The craft's inertia tensor for a title's [`CraftLaws`], Pulse's for `None`.
pub(crate) fn craft_inertia(laws: Option<&CraftLaws>) -> Vec3 {
    laws.map_or_else(oag_physics::forces::ship_inertia, |laws| {
        oag_physics::forces::ship_inertia_at(laws.inertia_mass.value)
    })
}

/// The frame a title's [`CraftLaws`] apply the inertia diagonal in, Pulse's world axes for
/// `None`.
pub(crate) fn inertia_frame(laws: Option<&CraftLaws>) -> oag_physics::InertiaFrame {
    if laws.is_some_and(|laws| laws.inertia_rotates.value) {
        oag_physics::InertiaFrame::Body
    } else {
        oag_physics::InertiaFrame::World
    }
}

/// The destroyed sequence's timers a title's [`DestroyedCraft`] gives every craft's physics.
///
/// In a Zone race on a title with a [`ZoneEnd`](oag_title::destroyed::ZoneEnd) the explosion is
/// one tick (`zone-destroy.md`, row Z6) and state 5 runs to the results' opening, with no
/// early exit: the shell and the debris play inside it (rows Z7 to Z10).
pub(crate) fn destroy_sequence(
    destroyed: &oag_title::destroyed::DestroyedCraft,
    zone: bool,
    dt: f32,
) -> oag_physics::damage::DestroySequence {
    if let (true, Some(end)) = (zone, destroyed.zone_end) {
        return oag_physics::damage::DestroySequence {
            explosion_secs: dt,
            dwell_secs: end.results_secs - dt,
            settle: None,
        };
    }
    oag_physics::damage::DestroySequence {
        explosion_secs: destroyed.explosion_secs,
        dwell_secs: destroyed.dwell_secs,
        settle: destroyed
            .settle
            .map(|settle| (settle.after_secs, settle.speed_squared)),
    }
}

/// The craft's force-law constants for a title's [`CraftLaws`], Pulse's for `None`.
pub(crate) fn physics_laws(laws: Option<&CraftLaws>) -> oag_physics::laws::Laws {
    let pulse = oag_physics::laws::Laws::PULSE;
    laws.map_or(pulse, |laws| oag_physics::laws::Laws {
        engine_output_double: laws.engine_output_double.value,
        drag_ground: laws.drag_ground.value,
        bank_to_yaw: laws.bank_to_yaw.value,
        bank_to_yaw_zone: laws.bank_to_yaw_zone.value,
        wall_one_sided: laws.wall_one_sided.value,
        wall_steer_away: laws.wall_steer_away.value,
        wall_point_rate_body_local: laws.wall_point_rate_body_local.value,
        pending_impulse_on_side: laws.pending_impulse_on_side.value,
        body_damping: oag_physics::laws::BodyDamping {
            linear: laws.body_linear_damping.value,
            angular: laws.body_angular_damping.value,
        },
        air: oag_physics::laws::AirLaws {
            roll_level: laws.update.air_roll_level.value,
            bias_needs_upright: laws.update.air_bias_needs_upright.value,
        },
        airbrake_never_pushes: laws.update.airbrake_never_pushes.value,
        brakes_level: laws.update.brakes_level.value,
        local_forces_after_turn: laws.update.local_forces_after_turn.value,
        rolling_resistance_fades: laws.update.rolling_resistance_fades.value,
        momentum_rides_body: laws.update.momentum_rides_body.value,
        vertical_damping_needs_air: laws.update.vertical_damping_needs_air.value,
        opening_clip: if laws.update.opening_clip_slows.value {
            oag_physics::wall::OpeningClip::Slowing
        } else {
            oag_physics::wall::OpeningClip::Back
        },
        floor_restitution: laws.update.floor_restitution.value,
        stun_waits_for_slowdown: laws.update.stun_waits_for_slowdown.value,
        hull_contacts: if laws.update.hull_touches_nearest.value {
            oag_physics::wall::HullContacts::Nearest { shared: false }
        } else {
            oag_physics::wall::HullContacts::EveryTriangle
        },
        // The race's: its mode says whether the title's Zone friction applies.
        wall_friction: None,
        // The race's: `1 +` the disc's `<Collision shipShipCofR>` where the title reads it.
        pair: oag_physics::laws::PairLaws {
            restitution_plus_one: pulse.pair.restitution_plus_one,
            spins: laws.update.pair_spins.value,
            immovability: laws.update.pair_immovability.value,
            from_both_sides: laws.update.pair_from_both_sides.value,
        },
        integrator_steps: laws.integrator_steps.value,
        pitch_damping_grid: laws.code_pitch.map(|pitch| pitch.value.grid_damping),
        // Data, not a craft law: the race overwrites it from the disc's `<Collision>`.
        wall_restitution: pulse.wall_restitution,
    })
}

/// Ticks since the grid state ended, counting the tick it ended on as the first.
fn released_ticks(world_tick: u64) -> u64 {
    (world_tick + 1).saturating_sub(oag_race::COUNTDOWN_TICKS) + 1
}

/// The grid slots a title's craft are held on until the green light (`oag_physics::grid_hold`).
// One a race, and plain data so the race state copies.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridHold {
    /// The title holds nobody: the force law alone keeps a craft on its slot.
    Off,
    /// The title holds its craft, and no tick has run yet.
    Unplaced(Held),
    /// Where each craft stood when the first tick began, by slot.
    Slots(Held, [GridSlot; oag_gameplay::MAX_SHIPS]),
}

/// How much of its spawn pose a waiting craft is put back into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Its place across its own up axis and its heading; it bobs and leans.
    Slot,
    /// All of it.
    Pose,
}

impl GridHold {
    /// A race's hold before its first tick.
    pub(super) fn of(laws: Option<&CraftLaws>, whole_pose: bool) -> Self {
        if laws.is_some_and(|laws| laws.update.grid_holds.value) {
            Self::Unplaced(if whole_pose { Held::Pose } else { Held::Slot })
        } else {
            Self::Off
        }
    }
}

impl RaceSim {
    /// Before the first step, takes the pose each craft was placed at as its slot.
    // Out of line: inlined, it takes `Race::tick_body` past what a MIPS branch reaches.
    #[inline(never)]
    pub(super) fn note_grid_slots(&mut self) {
        if let GridHold::Unplaced(held) = self.grid_hold {
            let slots =
                std::array::from_fn(|slot| GridSlot::of(&self.world.ships[slot].physics.body));
            self.grid_hold = GridHold::Slots(held, slots);
        }
    }

    /// Takes the stick off a craft that is held on its slot, whoever flies it. A held craft turns
    /// its stick into an angular rate it cannot spend, and would leave the grid with it; the
    /// original's stores none until the green light
    /// (`docs/ghidra/functions/ps4-omega-eu/grid-hold.md`, "Live").
    pub(super) fn steady_on_the_grid(&self, slot: usize, controls: &mut ShipControls) {
        if self.grid_hold != GridHold::Off && self.world.ships[slot].physics.on_grid {
            controls.steer_x = 0.0;
        }
    }

    /// After every craft was stepped, puts those still in the grid state back on their slots.
    // Out of line: inlined, it takes `Race::tick_body` past what a MIPS branch reaches.
    #[inline(never)]
    pub(super) fn hold_grid(&mut self) {
        let GridHold::Slots(held, slots) = self.grid_hold else {
            return;
        };
        for (ship, slot) in self.world.ships.iter_mut().zip(&slots) {
            if ship.physics.on_grid {
                match held {
                    Held::Slot => slot.hold(&mut ship.physics.body),
                    Held::Pose => slot.pin(&mut ship.physics.body),
                }
            }
        }
    }

    /// Writes this tick's grid hover clamp to every craft (`None` for a title with none), the
    /// title's hover probe set and its steering clamp.
    pub(super) fn set_hover_caps(&mut self) {
        let cap = self
            .launch_hover
            .map(|hover| cap_at(hover, self.world.tick, self.dt));
        for ship in &mut self.world.ships {
            ship.physics.hover_cap = cap;
            ship.physics.hover_rig = self.hover_rig;
            ship.physics.steer_ramp_clamped = self.steer_ramp_clamped;
            ship.physics.air_pitch_bias = self.air_pitch_bias;
            ship.physics.pitch_gate = self.pitch_gate;
            ship.physics.sideshift_grid_gate = self.sideshift_grid_gate;
            ship.physics.turbo_running_laws = self.turbo_running_laws;
            ship.physics.inertia_frame = self.inertia_frame;
        }
    }
}

#[cfg(test)]
mod tests;

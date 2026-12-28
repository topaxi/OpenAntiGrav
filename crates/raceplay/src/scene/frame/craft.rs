//! Two shield questions and one flame transform, per craft.
//!
//! Split out of `frame.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. All three
//! are pure functions of the race state that [`super::Scene::render`] asks
//! once per craft per frame - which is what made them the seam: they are the
//! only things in that file that do not touch a pass, an encoder or the
//! scene's own state.

use oag_core::math::{Mat4, Vec3};
use oag_fx::exhaust;

use crate::Race;
use crate::weapon_fx::shield::{Shell, worn};

/// Whether one craft's hull-shaped shield shell is drawn this frame.
///
/// **The player's is swapped for the cockpit sphere, not merely hidden.**
/// `ShipShield_Update` branches on `craft+0x6d` and draws the shell for an
/// external camera or the sphere for an internal one, clearing the other's draw
/// flag - so exactly one is up per craft. `craft+0x6d` is the same byte
/// [`oag_display::display::CameraView::draws_own_ship`] reads, which is why that is
/// the test here rather than a second source of truth.
///
/// Only slot 0 can take the cockpit branch: the byte is set for the local
/// player alone, and an opponent's shell is drawn from outside whatever the
/// player's camera is doing.
pub(in crate::scene) fn shell_visible(race: &Race, slot: usize) -> bool {
    worn(
        race.shield_of(slot).visible(),
        race.view.hides_hull_of(&race.core, slot),
        false,
    ) == Some(Shell::Hull)
}

/// Whether the cockpit sphere is drawn this frame: the player's shield is up
/// and the camera is inside the hull.
pub(in crate::scene) fn cockpit_shield_visible(race: &Race) -> bool {
    // The player's own view alone: an extra seat looking back drops its shell and draws no
    // sphere (chosen, not measured).
    worn(
        race.shield_of(0).visible() && race.core.sim.ship_active(0),
        !race.view.draws_own_ship(&race.core),
        race.view.viewed_slot(&race.core) == race.core.player_slot(),
    ) == Some(Shell::Cockpit)
}

/// The scale HD's flame groups breathe with, about the origin the group is
/// baked at (`origin`, else the locator) - identity on every other source and
/// where neither exists.
///
/// `EF_Main` scales its cross-section and length from the smoothed throttle
/// plus the boost blend; `EF_Boost` only its length, by `blend * 2.0`. The five
/// spikes are split out of both groups and take [`hd_spike_transform`] instead.
pub(super) fn hd_flame_transform(
    race: &Race,
    slot: usize,
    boost: bool,
    origin: Option<Vec3>,
) -> Mat4 {
    if !race.hd_trail_active() {
        return Mat4::IDENTITY;
    }
    let Some(nozzle) = origin.or_else(|| race.view.nozzle_local_of(slot)) else {
        return Mat4::IDENTITY;
    };
    let flame = race.hd_flame_of(slot);
    let scale = if boost {
        Vec3::new(1.0, 1.0, flame.boost_scale_z())
    } else {
        let (xy, z) = flame.main_scale();
        Vec3::new(xy, xy, z)
    };
    Mat4::from_translation(nozzle) * Mat4::from_scale(scale) * Mat4::from_translation(-nozzle)
}

/// One flare spike's scale this frame: its group's uniform spike scale times
/// a fresh `Spikes Random Scale` draw, about the nozzle the flare model is
/// baked at - identity where [`hd_flame_transform`] is.
///
/// `EngineFlare_PlaceShapes` scales all five spikes uniformly, `EF_Main`'s
/// three by `lerp(1, Spikes Thrust Max, s) + lerp(1, Spikes Boost Max, b)` and
/// `EF_Boost`'s two by `b * 2.0`, then by one draw of `RandRange(0.65, 0.85)`
/// each (`oag_fx::exhaust::hd::spike_flicker`, chosen, not measured). The
/// group's own anisotropic scale does not touch them.
///
/// A spike the original's name lookup does not bind (`Scale::Hull`: Feisar
/// Fury's `ef_SpikesShape<N>`) takes none of this and stays at the
/// hull's scale, which is what the original submits for it (all three draws
/// at 1.000 times the hull's 0.75, thrust frame, 270 km/h).
pub(super) fn hd_spike_transform(
    race: &Race,
    slot: usize,
    boost: bool,
    index: u32,
    nozzle: Vec3,
) -> Mat4 {
    if !race.hd_trail_active() {
        return Mat4::IDENTITY;
    }
    let flame = race.hd_flame_of(slot);
    let group = if boost {
        flame.boost_spike_scale()
    } else {
        flame.main_spike_scale()
    };
    let tick = race.core.sim.world.tick as u32;
    let scale = group * exhaust::hd::spike_flicker(tick, slot as u32, index);
    Mat4::from_translation(nozzle)
        * Mat4::from_scale(Vec3::splat(scale))
        * Mat4::from_translation(-nozzle)
}

/// The transform one spike part is drawn with, by the law its shape takes.
///
/// A [`oag_livery::Scale::Hull`] shape is one the original's name lookup does not
/// bind: no group scale and no flicker.
pub(super) fn spike_part_transform(
    race: &Race,
    slot: usize,
    scale: oag_livery::Scale,
    boost: bool,
    index: u32,
    origin: Vec3,
) -> Mat4 {
    match scale {
        oag_livery::Scale::Flicker => hd_spike_transform(race, slot, boost, index, origin),
        oag_livery::Scale::Hull => Mat4::IDENTITY,
        oag_livery::Scale::BoostLength => hd_flame_transform(race, slot, true, Some(origin)),
    }
}

/// Whether an `EF_Boost` spike is drawn: the gate the boost group itself is
/// drawn behind (the HD blend's reveal, or the PSP/PS2 plume's).
pub(in crate::scene) fn spike_boost_visible(race: &Race, slot: usize) -> bool {
    if race.hd_trail_active() {
        race.hd_flame_of(slot).boost_visible()
    } else {
        race.exhaust_of(slot).plume_visible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At rest an unbound spike keeps the hull's own scale, and a bound one is drawn at
    /// 2.0 times its flicker draw (0.65 to 0.85) about its origin.
    #[test]
    fn an_unbound_spike_is_never_scaled_and_a_bound_one_flickers_about_its_origin() {
        let mut race = crate::tests::race_with_a_grid();
        race.view.hd_trail_active = true;
        let origin = Vec3::new(0.0, 0.5, -6.0);
        for index in 0..3 {
            let hull =
                spike_part_transform(&race, 0, oag_livery::Scale::Hull, false, index, origin);
            assert_eq!(hull, Mat4::IDENTITY);
            let m =
                spike_part_transform(&race, 0, oag_livery::Scale::Flicker, false, index, origin);
            let scale = m.x_axis.x;
            assert!((1.3..=1.7).contains(&scale), "spike {index}: {scale}");
            assert!((m.transform_point3(origin) - origin).length() < 1.0e-4);
        }
    }
}

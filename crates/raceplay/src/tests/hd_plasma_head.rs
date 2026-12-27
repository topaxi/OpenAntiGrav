//! HD's Plasma head plays at its own size and rides the bolt
//! (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The head plays at its own size and rides
//! the bolt"); every other title scales it by the charge.

use super::*;
use oag_tables::weapons::Weapon;
use oag_title::Origin;
use oag_title::engine_effects::PLASMA_FLARE_EFFECT;

/// A grid with slot 0's Plasma half wound up, and a head of one local-space particle.
fn grid_with_a_head(unscaled: bool) -> Race {
    let mut race = race_with_a_grid();
    let blob = super::respawn::one_emitter_pob(PLASMA_FLARE_EFFECT, oag_pob::flags::WORLD_SPACE);
    let mut head = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    // As the loader hands on every title's head but Pulse's own.
    head.without_pulse_psp_draw();
    race.view.handles =
        std::mem::take(&mut race.view.handles).lending(Trigger::PlasmaFlare, Some(Arc::new(head)));
    race.view.plasma_head_unscaled = unscaled;
    let bolt = &mut race.core.sim.world.projectiles.slots[0];
    bolt.kind = Some(Weapon::Plasma);
    bolt.owner = 0;
    bolt.charge = oag_weapons::projectile::plasma::CHARGE_SECONDS / 2.0;
    bolt.position = Vec3::ZERO;
    bolt.velocity = Vec3::new(0.0, 0.0, -80.0);
    bolt.surface = Vec3::Y;
    race
}

fn tick(race: &mut Race) {
    let dt = race.core.sim.dt;
    race.view.advance_projectile_flares(&race.core);
    race.view.stage.advance(dt, &mut race.view.stage_rng);
}

/// The least and the greatest `X` of every particle quad on the stage.
fn span(race: &Race) -> (f32, f32) {
    let (additive, _) = race.view.stage.vertices(Vec3::X, Vec3::Y);
    assert!(!additive.is_empty(), "the head draws");
    additive
        .iter()
        .map(|vertex| vertex.position[0])
        .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

#[test]
fn the_titles_whose_spawn_hands_the_matrix_over_play_the_head_unscaled() {
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        assert_eq!(
            title.effects.plasma_head_unscaled,
            Some(Origin::Measured),
            "{}",
            title.name
        );
    }
    for title in [oag_pulse::TITLE, oag_pure::TITLE] {
        assert_eq!(title.effects.plasma_head_unscaled, None, "{}", title.name);
    }
}

/// Half way through the wind-up the charge law draws the head at `0.5 * 0.75` of its size.
#[test]
fn an_unscaled_head_is_at_its_own_size_from_the_press() {
    let width = |unscaled| {
        let mut race = grid_with_a_head(unscaled);
        for _ in 0..6 {
            tick(&mut race);
        }
        let (lo, hi) = span(&race);
        hi - lo
    };
    let (scaled, own) = (width(false), width(true));
    assert!(
        (scaled / own - 0.375).abs() < 1e-3,
        "{scaled} against {own}"
    );
}

/// The particles go where the bolt goes. Scaled, the first of them stay where they were born.
#[test]
fn an_unscaled_heads_particles_ride_the_bolt() {
    for unscaled in [false, true] {
        let mut race = grid_with_a_head(unscaled);
        tick(&mut race);
        race.core.sim.world.projectiles.slots[0].position = Vec3::new(50.0, 0.0, 0.0);
        tick(&mut race);
        let (lo, _) = span(&race);
        assert_eq!(lo > 25.0, unscaled, "leftmost at {lo}, unscaled {unscaled}");
    }
}

/// What is left of a head once its bolt is gone: its live particles finish, unless the title
/// ends the effect whole.
#[test]
fn a_gone_bolts_head_leaves_nothing_where_the_title_ends_it_whole() {
    for whole in [false, true] {
        let mut race = grid_with_a_head(true);
        let mut head = race
            .view
            .handles
            .get(Trigger::PlasmaFlare)
            .cloned()
            .expect("lent");
        Arc::make_mut(&mut head).ends_whole = whole;
        race.view.handles =
            std::mem::take(&mut race.view.handles).lending(Trigger::PlasmaFlare, Some(head));
        tick(&mut race);
        tick(&mut race);
        race.core.sim.world.projectiles.slots[0].kind = None;
        tick(&mut race);
        let (additive, _) = race.view.stage.vertices(Vec3::X, Vec3::Y);
        assert_eq!(additive.is_empty(), whole, "ends whole: {whole}");
    }
}

#[test]
fn the_titles_whose_plasma_ends_its_effects_whole() {
    use oag_title::engine_effects::PLASMA_CHARGING_EFFECT;
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        assert_eq!(
            title.effects.ends_whole,
            [PLASMA_FLARE_EFFECT, PLASMA_CHARGING_EFFECT],
            "{}",
            title.name
        );
    }
    for title in [oag_pulse::TITLE, oag_pure::TITLE] {
        assert!(title.effects.ends_whole.is_empty(), "{}", title.name);
    }
}

/// 2048's own events leave the release effect where it was spawned; its HD and Fury campaigns,
/// and HD itself, ride the muzzle node.
#[test]
fn only_2048s_own_events_leave_the_release_behind() {
    use crate::plasma_launch::carried;
    assert!(carried(oag_2048::TITLE, None));
    assert!(!carried(oag_2048::TITLE, Some("HD")));
    assert!(!carried(oag_2048::TITLE, Some("Fury")));
    assert!(!carried(oag_hd::TITLE, None));
}

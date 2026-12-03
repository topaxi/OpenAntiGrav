//! HD's Rocket smoke ribbon takes the circuit's scene light - see `race::rocket_smoke`.
//!
//! Hand-laid probes, no disc: what is asserted is that a node's vertex colour is the light at the
//! rocket and not white. The disc-backed half is
//! `crates/raceplay/tests/hd_rocket_smoke_ground_truth.rs`.

use super::*;
use oag_fx::rocket_smoke::{AMBIENT, OpacityRamp, RAMP_OFFSET};
use oag_weapons::projectile::Projectile;

/// A race with one Rocket in flight, its ribbon laid for `ticks` updates.
fn race_with_rocket_trail(lights: Option<oag_vex::probes::SceneLights>, ticks: usize) -> Race {
    let mut view = crate::tests::fixture_view();
    view.scene_lights = lights;
    let mut race = Race::start(
        setup(hulled_handling()),
        view,
        crate::extensions::Prepared::default(),
    );
    race.core.sim.world.projectiles.slots[0] = Projectile {
        kind: Some(oag_tables::weapons::Weapon::Rocket),
        position: Vec3::new(1.0, 2.0, 3.0),
        velocity: Vec3::new(0.0, 0.0, -40.0),
        surface: Vec3::Y,
        ..Projectile::default()
    };
    for _ in 0..ticks {
        race.view.advance_rocket_smoke(&race.core);
    }
    race
}

fn flat_ramp() -> OpacityRamp {
    OpacityRamp::from_tga(&[200; RAMP_OFFSET + 256]).expect("a ramp-sized file")
}

fn drawn_rgb(race: &Race) -> Vec<[u8; 3]> {
    race.rocket_smoke_vertices(&flat_ramp())
        .iter()
        .map(|v| [0, 1, 2].map(|c| (v.colour[c] / AMBIENT * 255.0).round() as u8))
        .collect()
}

/// **The ribbon's vertex colour is the scene light at the rocket**
/// (`RibbonEffects_SampleLighting`, `docs/ghidra/functions/ps3-hdfury-eu/env-probes.md`, "The
/// scene light"), then the ribbon draw's own ambient: dark blue on Talon's Junction, not the white
/// a player saw.
#[test]
fn the_rocket_ribbon_is_drawn_in_the_scene_light_at_the_rocket() {
    let race = race_with_rocket_trail(Some(super::damage_fx::one_section_lights([54, 79, 107])), 4);
    let drawn = drawn_rgb(&race);
    assert!(!drawn.is_empty(), "the ribbon draws");
    assert!(
        drawn.iter().all(|rgb| *rgb == [51, 75, 101]),
        "every ribbon vertex in the scene light: {:?}",
        &drawn[..drawn.len().min(4)]
    );
}

#[test]
fn a_race_with_no_probes_keeps_the_ribbon_white() {
    let race = race_with_rocket_trail(None, 4);
    let drawn = drawn_rgb(&race);
    assert!(!drawn.is_empty(), "the ribbon draws");
    assert!(
        drawn.iter().all(|rgb| *rgb == [255; 3]),
        "{:?}",
        &drawn[..4]
    );
}

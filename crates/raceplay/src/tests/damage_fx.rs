//! HD's damage smoke - see `race::damage_fx`.
//!
//! Hand-laid one-emitter effects, no disc: what is asserted is the state law
//! (70 and 40), the 3.3 s hold and what leaves the smoke unplayed. The
//! disc-backed half is `crates/raceplay/tests/damage_fx_ground_truth.rs`.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_title::Trigger::{DamageCritical, DamageMild, DamageModerate};
use oag_weapons::projectile::WeaponHit;

fn race_with_smoke(smoke: bool) -> Race {
    race_with_smoke_inheriting(smoke, 0.0)
}

/// A race whose three smokes inherit `inherit` times the craft's velocity (the record's `+0x4d0`).
fn race_with_smoke_inheriting(smoke: bool, inherit: f32) -> Race {
    let mut handling = hulled_handling();
    handling.dimensions.shield = 100.0;
    let setup = setup(handling);
    let mut view = crate::tests::fixture_view();
    if smoke {
        for trigger in [DamageMild, DamageModerate, DamageCritical] {
            let blob = super::respawn::one_emitter_pob(super::respawn::trigger_name(trigger), 0);
            let mut effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
                .expect("the hand-laid effect parses");
            effect.emitters[0].velocity_inherit = inherit;
            view.handles.insert(trigger, effect);
        }
    }
    Race::start(setup, view, crate::extensions::Prepared::default())
}

fn hit_leaving(race: &mut Race, shield: f32, leach: bool) {
    race.core.sim.world.ships[0].physics.shield = shield;
    let mut hits = [WeaponHit::default(); MAX_SHIPS];
    hits[0].landed = true;
    race.core.lending_cues(|core, cues| {
        crate::stage::stage!(race).throw_hit_sparks(core, cues, &hits, leach)
    });
}

#[test]
fn the_shield_left_picks_which_smoke_plays() {
    let mut race = race_with_smoke(true);
    hit_leaving(&mut race, 90.0, false);
    assert_eq!(race.damage_smokes_started_for_tests(), 1, "mild");

    let ticks = (crate::damage_fx::HOLD / race.core.sim.dt()) as usize + 2;
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
    }
    hit_leaving(&mut race, 55.0, false);
    assert_eq!(race.damage_smokes_started_for_tests(), 2, "moderate");

    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
    }
    hit_leaving(&mut race, 20.0, false);
    assert_eq!(
        race.damage_smokes_started_for_tests(),
        4,
        "critical plays WO_DAMAGE_CRITICAL and WO_DAMAGE_MODERATE"
    );
}

#[test]
fn a_repeat_inside_the_hold_is_silent_and_a_change_is_not() {
    let mut race = race_with_smoke(true);
    hit_leaving(&mut race, 90.0, false);
    hit_leaving(&mut race, 85.0, false);
    assert_eq!(race.damage_smokes_started_for_tests(), 1, "same state");
    hit_leaving(&mut race, 65.0, false);
    assert_eq!(race.damage_smokes_started_for_tests(), 2, "state changed");

    let ticks = (crate::damage_fx::HOLD / race.core.sim.dt()) as usize + 2;
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
    }
    hit_leaving(&mut race, 64.0, false);
    assert_eq!(race.damage_smokes_started_for_tests(), 3, "hold ran out");
}

/// The smoke is placed and followed at the pose the hull is drawn at: a craft mid-glide after a
/// correction carries its smoke with it.
#[test]
fn the_smoke_rides_the_drawn_pose() {
    let mut race = race_with_smoke(true);
    let offset = Vec3::new(3.0, 0.0, 0.0);
    race.view.correction[0] = offset;
    hit_leaving(&mut race, 90.0, false);
    let sim_at = race.core.sim.world.ships[0].physics.body.position;
    let placed = race.damage_smoke_anchors_for_tests();
    assert!(!placed.is_empty());
    assert!(
        placed
            .iter()
            .all(|at| (*at - (sim_at + offset)).length() < 1e-3)
    );
    race.view.advance_damage_smoke(&race.core);
    let followed = race.damage_smoke_anchors_for_tests();
    assert!(
        followed
            .iter()
            .all(|at| (*at - (sim_at + offset)).length() < 1e-3)
    );
}

/// A seated client's weapon-hit shake is its own craft's: a hit on the seat shakes the camera,
/// a hit on any other slot does not.
#[test]
fn a_seated_hit_shakes_the_seats_camera() {
    for seat in 1..4 {
        let mut race = race_with_smoke(true);
        race.set_seat(Some(seat));
        for other in (0..4).filter(|&o| o != seat) {
            race.view.contact.shake.cancel();
            race.force_weapon_hit(other);
            assert!(
                !race.view.contact.shake.active(),
                "a hit on slot {other} is not seat {seat}'s"
            );
        }
        race.force_weapon_hit(seat);
        assert!(
            race.view.contact.shake.active(),
            "a hit on seat {seat} shakes its camera"
        );
    }
}

#[test]
fn a_spent_shield_a_leachbeam_and_a_title_without_the_smoke_play_nothing() {
    let mut race = race_with_smoke(true);
    hit_leaving(&mut race, 0.0, false);
    hit_leaving(&mut race, 90.0, true);
    assert_eq!(race.damage_smokes_started_for_tests(), 0);

    let mut bare = race_with_smoke(false);
    hit_leaving(&mut bare, 90.0, false);
    assert_eq!(bare.damage_smokes_started_for_tests(), 0);
}

#[test]
fn a_finished_smoke_gives_its_stage_slot_back() {
    let mut race = race_with_smoke(true);
    hit_leaving(&mut race, 90.0, false);
    for _ in 0..60 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(race.view.damage_fx.riding_len(), 0);
}

/// HD's LeachBeam hit throws one attached burst per hit and no smoke; a title
/// that has locators for its hit sparks (Pulse) keeps its own path.
#[test]
fn a_leachbeam_hit_throws_the_attached_spark_where_the_title_has_no_locators() {
    let mut race = race_with_smoke(false);
    let blob = super::respawn::one_emitter_pob(
        super::respawn::trigger_name(oag_title::Trigger::LeachHitSpark),
        0,
    );
    let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    race.view
        .handles
        .insert(oag_title::Trigger::LeachHitSpark, effect);
    hit_leaving(&mut race, 90.0, true);
    assert_eq!(race.damage_smokes_started_for_tests(), 1);
    hit_leaving(&mut race, 90.0, true);
    assert_eq!(race.damage_smokes_started_for_tests(), 2, "no hold");
    hit_leaving(&mut race, 90.0, false);
    assert_eq!(race.damage_smokes_started_for_tests(), 2, "not a LeachBeam");
}

/// A hit that changes the state ends the previous state's smoke outright: the old instance is
/// gone with its particles, not left to finish (`particle-triggers.md`, "the damage smoke
/// re-read"). Red to green: without the kill both instances' particles are alive.
#[test]
fn a_state_change_kills_the_previous_smoke_with_its_particles() {
    let mut race = race_with_smoke(true);
    hit_leaving(&mut race, 90.0, false);
    for _ in 0..2 {
        race.tick(&PlayerInputs::none());
    }
    let mild = race.view.stage.alive_count();
    assert!(mild > 0, "the mild smoke has particles on screen");
    assert_eq!(race.damage_smoke_anchors_for_tests().len(), 1);

    hit_leaving(&mut race, 55.0, false);
    assert_eq!(
        race.damage_smoke_anchors_for_tests().len(),
        1,
        "the mild smoke still rides after the state changed"
    );
    assert_eq!(
        race.view.stage.alive_count(),
        0,
        "the previous state's particles survived the change"
    );

    for _ in 0..2 {
        race.tick(&PlayerInputs::none());
    }
    hit_leaving(&mut race, 20.0, false);
    assert_eq!(
        race.damage_smoke_anchors_for_tests().len(),
        2,
        "critical rides its own two, moderate's is gone"
    );
}

/// The smoke's particles carry the craft's velocity (over 60 in the original, per tick; ours
/// in units a second like every carried burst). Red to green: without `carry` the two runs
/// agree.
#[test]
fn the_damage_smoke_carries_the_crafts_velocity() {
    let farthest_after_hit = |velocity: Vec3| {
        let mut race = race_with_smoke_inheriting(true, 1.0);
        race.core.sim.world.ships[0].physics.body.linear_velocity = velocity;
        hit_leaving(&mut race, 90.0, false);
        let at = race.core.sim.world.ships[0].physics.body.position;
        race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::ZERO;
        for _ in 0..10 {
            race.view
                .stage
                .advance(race.core.sim.dt(), &mut oag_core::Rng::new(1));
        }
        let (additive, _) = race.view.stage.vertices(Vec3::X, Vec3::Y);
        assert!(!additive.is_empty(), "the smoke drew nothing");
        additive
            .iter()
            .map(|v| v.position[2] - at.z)
            .fold(f32::MIN, f32::max)
    };
    let carried = farthest_after_hit(Vec3::new(0.0, 0.0, 60.0));
    let resting = farthest_after_hit(Vec3::ZERO);
    assert!(
        carried > resting + 1.0,
        "carried {carried} resting {resting}: the smoke did not take the craft's velocity"
    );
}

/// The critical state's own effect is handed the velocity negated and the moderate one beside it
/// is not (HD `0x002a1ae8`, 2048 `0x81271d1c`). Red to green: with one sign for both, nothing
/// is thrown behind a craft flying forward.
#[test]
fn the_critical_smoke_is_thrown_back_and_the_moderate_one_beside_it_is_not() {
    let mut race = race_with_smoke_inheriting(true, 1.0);
    race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::new(0.0, 0.0, 60.0);
    hit_leaving(&mut race, 20.0, false);
    let at = race.core.sim.world.ships[0].physics.body.position;
    for _ in 0..10 {
        race.view
            .stage
            .advance(race.core.sim.dt(), &mut oag_core::Rng::new(1));
    }
    let drift = |trigger| {
        let effect = race.view.handles.get(trigger).expect("inserted");
        let cloud = race.view.stage.centroid_of_effect(effect);
        cloud.expect("the smoke has particles").z - at.z
    };
    let (critical, moderate) = (drift(DamageCritical), drift(DamageModerate));
    assert!(
        critical < -1.0 && moderate > 1.0,
        "critical {critical}, moderate {moderate}"
    );
}

/// The anchor law on its own: the flare node's origin plus 1.5 (2.0 once dead) of its Z row.
#[test]
fn the_anchor_is_the_flare_nodes_origin_plus_one_and_a_half_of_its_z_row() {
    let nozzle = Vec3::new(0.0, 0.2, -3.0);
    let axis = Vec3::new(0.0, 0.0, 0.75);
    assert_eq!(
        crate::damage_fx::anchor(nozzle, axis, false),
        Vec3::new(0.0, 0.2, -3.0 + 1.5 * 0.75)
    );
    assert_eq!(
        crate::damage_fx::anchor(nozzle, axis, true),
        Vec3::new(0.0, 0.2, -3.0 + 2.0 * 0.75)
    );
}

/// A craft with a flare locator smokes from the locator offset along its axis, through the
/// pose it is drawn at, and not from its origin. Red to green: with the origin the smoke sits
/// at `sim_at`.
#[test]
fn the_smoke_leaves_the_flare_node_and_follows_it() {
    let mut race = race_with_smoke(true);
    let nozzle = Vec3::new(0.0, 0.3, -4.0);
    let axis = Vec3::new(0.0, 0.0, 0.75);
    race.view.nozzles[0] = Some(nozzle);
    race.view.nozzle_axes[0] = Some(axis);
    hit_leaving(&mut race, 90.0, false);
    let want = |race: &Race| {
        race.view
            .drawn_model(&race.core, 0)
            .transform_point3(crate::damage_fx::anchor(nozzle, axis, false))
    };
    let origin = race.core.sim.world.ships[0].physics.body.position;
    let placed = race.damage_smoke_anchors_for_tests();
    assert_eq!(placed.len(), 1);
    assert!((placed[0] - want(&race)).length() < 1e-3, "{placed:?}");
    assert!((placed[0] - origin).length() > 1.0, "still at the origin");

    race.core.sim.world.ships[0].physics.body.position += Vec3::new(5.0, 0.0, 0.0);
    race.view.advance_damage_smoke(&race.core);
    let followed = race.damage_smoke_anchors_for_tests();
    assert!((followed[0] - want(&race)).length() < 1e-3, "{followed:?}");

    race.core.sim.world.ships[0].physics.shield = 0.0;
    race.view.advance_damage_smoke(&race.core);
    let dead = race.damage_smoke_anchors_for_tests();
    let want_dead = race
        .view
        .drawn_model(&race.core, 0)
        .transform_point3(crate::damage_fx::anchor(nozzle, axis, true));
    assert!((dead[0] - want_dead).length() < 1e-3, "{dead:?}");
}

/// A `.probes` file of one section whose left probe carries `rgb` and gain 0: the scene light
/// is `rgb * 0.95` everywhere.
pub(super) fn one_section_lights(rgb: [u8; 3]) -> oag_vex::probes::SceneLights {
    let mut file = Vec::new();
    file.extend_from_slice(&2u32.to_be_bytes());
    file.extend_from_slice(&16u32.to_be_bytes());
    for z in [-10.0f32, 10.0] {
        for c in [0.0, 0.0, z, z] {
            file.extend_from_slice(&c.to_be_bytes());
        }
    }
    file.resize(file.len() + 2 * (1536 + 6144 + 24), 0);
    file.resize(file.len() + 2 * 4, 0);
    file.extend_from_slice(&rgb);
    file.extend_from_slice(&rgb);
    oag_vex::probes::Probes::parse(&file)
        .expect("the hand-laid probes parse")
        .scene_lights()
}

/// **HD's moderate smoke takes the circuit's light**, not a white: its emitter blends toward the
/// scene light (`colour_mode` 3), sampled at the instance once per update from the `.probes`
/// (`docs/ghidra/functions/ps3-hdfury-eu/env-probes.md`, "The scene light"). The original's live
/// smoke on Talon's Junction is `(50, 74, 100)`, dark blue; a white sample is the bright column a
/// player saw.
#[test]
fn the_moderate_smoke_is_drawn_in_the_scene_light_at_the_craft() {
    let mut handling = hulled_handling();
    handling.dimensions.shield = 100.0;
    let mut view = crate::tests::fixture_view();
    let blob = super::respawn::one_emitter_pob(super::respawn::trigger_name(DamageModerate), 0);
    let mut effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
        .expect("the hand-laid effect parses");
    effect.emitters[0].authored_colour_mode = 3;
    *effect.emitters[0].palette = [[1.0; 4]; 256];
    effect.with_colour_law(oag_fx::psys::ColourLaw::LightBlend);
    view.handles.insert(DamageModerate, effect);
    view.scene_lights = Some(one_section_lights([54, 79, 107]));
    let mut race = Race::start(
        setup(handling),
        view,
        crate::extensions::Prepared::default(),
    );
    hit_leaving(&mut race, 55.0, false);
    for _ in 0..6 {
        race.tick(&PlayerInputs::none());
    }
    let (additive, alpha_over) = race.view.stage.vertices(Vec3::X, Vec3::Y);
    let drawn: Vec<[u8; 3]> = additive
        .iter()
        .chain(&alpha_over)
        .map(|v| [0, 1, 2].map(|c| (v.colour[c] * 255.0).round() as u8))
        .collect();
    assert!(!drawn.is_empty(), "the smoke plays");
    assert!(
        drawn.iter().all(|rgb| *rgb == [51, 75, 101]),
        "every smoke vertex in the scene light: {:?}",
        &drawn[..drawn.len().min(4)]
    );
}

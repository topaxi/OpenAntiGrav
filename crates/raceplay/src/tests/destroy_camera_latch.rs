//! The station a craft latches as it drives past, which the destroy camera cuts to
//! (`docs/ghidra/functions/psp-pulse-usa/camera.md`, "The craft's latched station").

use super::*;
use crate::destroy_camera::{DESTROY_CAMERA_SEED, DestroyCamera};
use oag_mesh::camera::destroy::Station;
use oag_physics::CraftState;
use oag_title::destroyed::DestroyedCraft;

/// First in the list, its aim 42 units off `craft`: the one a craft there latches.
fn passed(craft: Vec3) -> Station {
    Station {
        eye: craft + Vec3::new(-300.0, 20.0, 300.0),
        aim: craft + Vec3::new(42.0, 0.0, 0.0),
    }
}

/// Second, its aim 2 units off `craft`: the nearest aim.
fn nearest(craft: Vec3) -> Station {
    Station {
        eye: craft + Vec3::new(400.0, 30.0, 0.0),
        aim: craft + Vec3::new(2.0, 0.0, 0.0),
    }
}

fn player_at(race: &Race) -> Vec3 {
    race.core.sim.world.ships[0].physics.body.position
}

fn race_with(destroyed: DestroyedCraft) -> Race {
    let mut race = race_with_a_grid();
    race.core.sim.destroyed = destroyed;
    let at = player_at(&race);
    race.view.destroy_camera = DestroyCamera::new(vec![passed(at), nearest(at)], 0.4);
    race
}

fn place(race: &mut Race, slot: usize, at: Vec3) {
    race.core.sim.world.ships[slot].physics.body.position = at;
}

fn latch(race: &mut Race) {
    let player = race.core.player_slot();
    let aims = race.view.destroy_camera.aims();
    race.core.sim.latch_camera_stations(player, aims);
}

fn latched(race: &Race, slot: usize) -> Option<usize> {
    crate::camera_latch::index(race.core.sim.camera_latch[slot])
}

fn destroy(race: &mut Race) {
    race.core.sim.world.ships[0].physics.craft_state = CraftState::Destroyed;
    race.view.advance_destroy_camera(&race.core);
}

fn eye(race: &Race) -> Vec3 {
    race.view.camera_position(&race.core)
}

#[test]
fn a_tick_latches_the_first_station_in_reach_and_the_cut_takes_it_over_the_nearest_aim() {
    let mut race = race_with(DestroyedCraft::PULSE);
    let start = player_at(&race);
    race.tick(&oag_gameplay::PlayerInputs::none());
    assert_eq!(latched(&race, 0), Some(0));
    destroy(&mut race);
    assert!((eye(&race) - passed(start).eye).length() < 1e-3);
}

#[test]
fn a_craft_out_of_every_aims_reach_keeps_the_station_it_had() {
    let mut race = race_with(DestroyedCraft::PULSE);
    let start = player_at(&race);
    latch(&mut race);
    // 75 from the first aim and 115 from the second: nearest aim is the first here too, so move
    // the other way, where the second is nearest and neither is in reach.
    place(&mut race, 0, start + Vec3::new(-70.0, 0.0, 0.0));
    latch(&mut race);
    assert_eq!(latched(&race, 0), Some(0));
    destroy(&mut race);
    assert!((eye(&race) - passed(start).eye).length() < 1e-3);
}

#[test]
fn a_craft_that_has_passed_no_station_is_given_the_nearest_aim() {
    let mut race = race_with(DestroyedCraft::PULSE);
    let start = player_at(&race);
    place(&mut race, 0, start + Vec3::new(-70.0, 0.0, 0.0));
    latch(&mut race);
    assert_eq!(latched(&race, 0), None);
    destroy(&mut race);
    assert!((eye(&race) - nearest(start).eye).length() < 1e-3);
}

/// A station of the craft's own copies the class's two rates with no random factor, and draws
/// only the starting field, on HD, 2048 and Omega (`destroy-camera.md`, "The craft's latched
/// station").
#[test]
fn hd_and_its_heirs_cut_to_a_latched_station_with_exact_rates() {
    for destroyed in [
        DestroyedCraft::HD,
        DestroyedCraft::HD_VITA,
        DestroyedCraft::HD_BLOWUP,
    ] {
        let mut race = race_with(destroyed);
        latch(&mut race);
        destroy(&mut race);
        let camera = *race.view.destroy_camera_now().expect("cut");
        assert_eq!(camera.fov_rate, 0.06);
        assert_eq!(camera.focus_rate, 0.4);
        assert_eq!(
            camera.substeps_per_second,
            destroyed.camera.substeps_per_second
        );
        let mut rng = oag_core::rng::Rng::new(DESTROY_CAMERA_SEED);
        let offset = -10.0 + 30.0 * rng.next_f32();
        let reach = camera.eye.distance(player_at(&race));
        let framed = oag_mesh::camera::destroy::framing_fov_degrees(60.0, reach);
        let start = (framed + offset).max(3.0);
        assert!(
            (camera.fov - start).abs() < 1e-3,
            "{} vs {start}",
            camera.fov
        );
    }
}

/// The exact rates are the latched cut's alone: a craft that latched nothing is cut with the
/// title's random factors.
#[test]
fn hd_draws_its_random_rates_for_an_unlatched_cut() {
    let mut race = race_with(DestroyedCraft::HD);
    destroy(&mut race);
    let camera = *race.view.destroy_camera_now().expect("cut");
    assert_ne!(camera.fov_rate, 0.06);
    assert_ne!(camera.focus_rate, 0.4);
}

/// Each local seat carries its own, an opponent none, and none of it is in the state hash.
#[test]
fn a_second_seat_latches_its_own_station_and_the_hash_does_not_see_it() {
    let mut race = race_with_a_grid();
    race.core.sim.world.controllers[1] = oag_gameplay::Controller::Local;
    let second = race.core.sim.world.ships[1].physics.body.position;
    race.view.destroy_camera = DestroyCamera::new(vec![passed(second)], 0.4);
    let mut bare = race.core.sim.clone();
    latch(&mut race);
    assert_eq!(latched(&race, 1), Some(0));
    assert!(
        race.core.sim.camera_latch[2..].iter().all(Option::is_none),
        "an opponent latched: {:?}",
        race.core.sim.camera_latch
    );
    bare.camera_latch = [None; oag_gameplay::MAX_SHIPS];
    assert_eq!(race.core.sim.state_hash(), bare.state_hash());
}

/// A replayed tick (a seek, a network correction) latches as a live one does, and a snapshot
/// carries what was latched.
#[test]
fn a_replayed_tick_latches_and_a_snapshot_brings_the_latch_back() {
    let mut race = race_with(DestroyedCraft::PULSE);
    let before = race.snapshot_sim();
    let inputs = oag_gameplay::PlayerInputs::none();
    race.tick_sim_only(&inputs);
    assert_eq!(latched(&race, 0), Some(0));
    let ahead = race.snapshot_sim();
    race.restore_sim(&before);
    assert_eq!(latched(&race, 0), None);
    race.reconcile(&before, [inputs]);
    assert_eq!(latched(&race, 0), Some(0));
    race.restore_sim(&before);
    race.restore_for_viewing(&ahead);
    assert_eq!(latched(&race, 0), Some(0));
}

/// A rewind to before the craft drove past a station brings back the one held then, and the
/// cut takes it.
#[test]
fn a_rewind_to_before_a_station_was_passed_cuts_to_the_one_held_then() {
    let mut race = race_with(DestroyedCraft::PULSE);
    let start = player_at(&race);
    let later = start + Vec3::new(500.0, 0.0, 0.0);
    race.view.destroy_camera = DestroyCamera::new(vec![passed(start), passed(later)], 0.4);
    latch(&mut race);
    let held = race.snapshot_sim();
    place(&mut race, 0, later);
    latch(&mut race);
    assert_eq!(latched(&race, 0), Some(1));
    race.restore_sim(&held);
    assert_eq!(latched(&race, 0), Some(0));
    destroy(&mut race);
    assert!((eye(&race) - passed(start).eye).length() < 1e-3);
}

/// The radius is strict, and the first station in list order wins over a closer one.
#[test]
fn the_first_station_in_reach_is_latched_and_the_radius_is_strict() {
    let mut race = race_with(DestroyedCraft::PULSE);
    let at = player_at(&race);
    let station = |x: f32| Station {
        eye: at,
        aim: at + Vec3::new(x, 0.0, 0.0),
    };
    race.view.destroy_camera =
        DestroyCamera::new(vec![station(60.0), station(59.0), station(1.0)], 0.4);
    latch(&mut race);
    assert_eq!(latched(&race, 0), Some(1));
}

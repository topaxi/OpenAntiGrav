use oag_race::Mode;

use crate::{Race, SimSetup};

fn demo_race() -> Race {
    let mut race = Race::start(
        SimSetup::headless(Mode::SingleRace, 1),
        crate::ViewSetup::headless(),
        crate::extensions::Prepared::default(),
    );
    let lead = race.core.sim.world.ships[0].handling.clone();
    race.core.sim.world.ship_count = 8;
    for slot in 1..8 {
        race.core.sim.world.ships[slot].active = true;
        race.core.sim.world.ships[slot].handling = lead.clone();
    }
    race.fly_as_demo(&oag_title::demo::Demo::PULSE);
    race
}

#[test]
fn a_demo_with_no_stations_cycles_its_chase_camera_through_three_craft() {
    let mut race = demo_race();
    assert_eq!(
        race.demo_camera_craft(),
        Some(0),
        "it starts on the camera slot"
    );
    let mut seen = vec![0];
    let mut cuts = 0;
    for _ in 0..oag_title::demo::Demo::PULSE.duration_ticks() {
        race.tick(&oag_gameplay::PlayerInputs::none());
        let slot = race.demo_camera_craft().expect("cycling");
        let state = race.core.sim.world.ships[slot].physics.craft_state;
        assert_eq!(
            state,
            oag_physics::CraftState::Racing,
            "slot {slot} was followed while {state:?}"
        );
        if !seen.contains(&slot) {
            seen.push(slot);
        }
        cuts = race.view.camera_cuts(&race.core);
    }
    assert!(seen.len() >= 3, "followed only {seen:?}");
    assert!(cuts > 0, "a cut is a camera cut for the upscaler's history");
}

#[test]
fn the_cycle_leaves_a_craft_the_tick_it_is_wrecked() {
    let mut race = demo_race();
    race.tick(&oag_gameplay::PlayerInputs::none());
    assert_eq!(race.demo_camera_craft(), Some(0));
    race.core.sim.world.ships[0].physics.craft_state = oag_physics::CraftState::Destroyed;
    race.tick(&oag_gameplay::PlayerInputs::none());
    let slot = race.demo_camera_craft().expect("cycling");
    assert_ne!(slot, 0, "the camera stayed on a wreck");
}

#[test]
fn a_demo_that_does_not_cycle_stays_on_the_camera_slot() {
    let mut race = Race::start(
        SimSetup::headless(Mode::SingleRace, 1),
        crate::ViewSetup::headless(),
        crate::extensions::Prepared::default(),
    );
    let mut demo = oag_title::demo::Demo::PULSE;
    demo.camera = oag_title::pre_race::Sourced::chosen(oag_title::demo::Camera::Chase);
    race.fly_as_demo(&demo);
    assert_eq!(race.demo_camera_craft(), None);
}

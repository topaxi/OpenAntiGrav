//! `REAR MARKERS` on a real circuit: looking back on Pulse or Pure against the computer puts a
//! marker on a rival behind, and nothing with the switch off or with two people.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content.

use oag_gameplay::{Controller, PlayerInputs};
use oag_hud::reverse_view::RearMarker;
use oag_raceplay as race;

/// A lone race, the second craft 30 units behind the player, looking back.
fn markers(image: &str, on: bool, people: usize) -> Option<Vec<RearMarker>> {
    let image = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        opponents: true,
        views: people as u8,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.set_rear_markers(on);
    race.core.sim.world.controllers[..people].fill(Controller::Local);
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    let player = race.core.sim.world.ships[0];
    let behind = &mut race.core.sim.world.ships[1];
    behind.physics.body.position =
        player.physics.body.position - player.physics.body.forward() * 30.0;
    behind.standing.progress = player.standing.progress.map(|at| at - 30.0);
    behind.pickup.weapon = Some(oag_tables::weapons::Weapon::Rocket);
    race.set_look_back(true);
    Some(race.readout_for(0).rear_markers)
}

fn the_switch_and_the_head_count_decide(image: &str) {
    let Some(on) = markers(image, true, 1) else {
        return;
    };
    assert!(
        on.iter().any(|marker| marker.slot == 1 && marker.armed),
        "no marker on the craft behind: {on:?}"
    );
    assert_eq!(
        markers(image, false, 1).unwrap(),
        Vec::new(),
        "switched off"
    );
    assert_eq!(markers(image, true, 2).unwrap(), Vec::new(), "two people");
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulse_marks_a_rival_behind_only_in_single_player_with_the_switch_on() {
    the_switch_and_the_head_count_decide("data/images/pulse-psp-usa.chd");
}

#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn pure_marks_a_rival_behind_only_in_single_player_with_the_switch_on() {
    the_switch_and_the_head_count_decide("data/images/pure-psp-usa.chd");
}

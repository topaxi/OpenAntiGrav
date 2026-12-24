//! The casings a Cannon round throws on 2048's own files
//! (`docs/ghidra/functions/vita-2048-eu-v104/cannon-casings.md`).
//!
//! **`#[ignore]`d**: needs the Vita 2048 extraction under `data/extracted/`.

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input};
use oag_tables::weapons::Weapon;

/// The casing and gifted-casing particles alive after `square` has been held for one second
/// past GO with a Cannon, on the Feisar or on the gifted Qirex prototype.
fn casings_while_firing(team: Option<&str>, give: bool) -> Option<(usize, usize)> {
    let source = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: team.map(str::to_string),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    // Long enough past GO for the gift to have topped the prototype up.
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 * 4 {
        race.tick(&PlayerInputs::none());
    }
    if give {
        race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Cannon);
    }
    assert_eq!(race.casings_for_tests(), (0, 0), "nothing fired yet");
    let mut fire = oag_gameplay::InputSnapshot::new();
    let mut buttons = Input::new();
    buttons.begin_frame(Button::Square.bit());
    buttons.begin_frame(Button::Square.bit());
    fire.buttons = buttons;
    for _ in 0..30 {
        race.tick(&PlayerInputs::single(fire));
    }
    Some(race.casings_for_tests())
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn a_2048_cannon_throws_spent_casings_while_it_fires() {
    let Some((spent, gifted)) = casings_while_firing(None, true) else {
        return;
    };
    assert!(spent > 0, "no casing particle alive while firing");
    assert_eq!(gifted, 0, "an ungifted craft threw the gift casing");
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_gifted_2048_cannon_throws_its_own_casings() {
    let Some((spent, gifted)) = casings_while_firing(Some(r"Qirex2048\4"), false) else {
        return;
    };
    assert!(gifted > 0, "no gift casing particle alive while firing");
    assert_eq!(spent, 0, "a gifted craft threw the plain casing");
}

/// The gifted magazine's muzzle flash rolls twice the size; every other craft's does not.
#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_gifted_2048_cannon_flashes_larger() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(r"Qirex2048\4".to_string()),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 * 4 {
        race.tick(&PlayerInputs::none());
    }
    let look = oag_2048::weapons::CANNON_LOOK;
    assert_eq!(race.core.sim.flash_size_range(&look, 0), (1.0, 2.0));
    assert_eq!(race.core.sim.flash_size_range(&look, 1), (0.25, 1.0));
}

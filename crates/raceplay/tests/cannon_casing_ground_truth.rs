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

/// An HD-lineage event throws no casing, from the cockpit view either.
#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn an_hd_lineage_2048_cannon_throws_no_casing_from_the_cockpit() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let campaign = oag_2048::TITLE.archives.add_ons[0].campaign;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        add_on_campaign: Some(campaign.to_string()),
        seed: Some(1),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.set_camera_view(oag_display::display::CameraView::Internal);
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 * 4 {
        race.tick(&PlayerInputs::none());
    }
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Cannon);
    let mut fire = oag_gameplay::InputSnapshot::new();
    let mut buttons = Input::new();
    buttons.begin_frame(Button::Square.bit());
    buttons.begin_frame(Button::Square.bit());
    fire.buttons = buttons;
    for _ in 0..30 {
        race.tick(&PlayerInputs::single(fire));
    }
    assert!(
        race.core.sim.world.ships[0].pickup.cannon_rounds < 30,
        "no round was fired"
    );
    assert_eq!(race.casings_for_tests(), (0, 0));
}

/// The gifted magazine's muzzle flash rolls twice the size; every other craft's does not.
fn check_gift_flash(source: &str, look: oag_title::weapons::CannonLook) {
    let Some(source) = oag_testdata::exact(source) else {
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
    assert_eq!(race.core.sim.flash_size_range(&look, 0), (1.0, 2.0));
    assert_eq!(race.core.sim.flash_size_range(&look, 1), (0.25, 1.0));
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_gifted_2048_cannon_flashes_larger() {
    check_gift_flash(
        "data/extracted/vita/PCSF00007",
        oag_2048::weapons::CANNON_LOOK,
    );
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_gifted_omega_cannon_flashes_larger() {
    check_gift_flash("data/extracted/ps4", oag_omega::weapons::CANNON_LOOK);
}

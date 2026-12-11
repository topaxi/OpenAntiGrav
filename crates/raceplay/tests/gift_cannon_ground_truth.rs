//! The Qirex prototype's gift Cannon on 2048's and Omega's own files
//! (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`).
//!
//! **`#[ignore]`d**: needs the Vita 2048 and Omega extractions under `data/extracted/`.

use oag_gameplay::PlayerInputs;
use oag_tables::weapons::Weapon;

const PROTOTYPE: &str = r"Qirex2048\4";

fn load(source: &str, mode: oag_race::Mode) -> Option<oag_raceplay::Race> {
    let source = oag_testdata::exact(source)?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(PROTOTYPE.to_string()),
        mode,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    Some(oag_raceplay::Race::start(
        loaded.setup,
        loaded.view,
        loaded.modules,
    ))
}

/// Seven seconds past GO, the prototype holds two clips of its heavy Cannon (one every three
/// seconds) and an opponent flying another craft has no gift.
fn check_gift(source: &str) {
    let Some(mut race) = load(source, oag_race::Mode::SingleRace) else {
        return;
    };
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 * 7 {
        race.tick(&PlayerInputs::none());
    }
    let player = &race.core.sim.world.ships[0];
    assert_eq!(player.pickup.weapon, Some(Weapon::Cannon), "{source}");
    assert_eq!(player.pickup.cannon_rounds, 20, "{source}");
    assert!(
        race.core.sim.world.ships[1]
            .armament
            .gift_cannon_time
            .is_none(),
        "{source}: an opponent was given the player's gift"
    );
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_qirex_prototype_is_handed_its_cannon() {
    check_gift("data/extracted/vita/PCSF00007");
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_qirex_prototype_is_handed_its_cannon() {
    check_gift("data/extracted/ps4");
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn a_time_trial_hands_out_no_gift() {
    let Some(race) = load("data/extracted/vita/PCSF00007", oag_race::Mode::TimeTrial) else {
        return;
    };
    assert!(
        race.core.sim.world.ships[0]
            .armament
            .gift_cannon_time
            .is_none()
    );
}

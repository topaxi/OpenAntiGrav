//! A real Omega race's events raise the rings its executable raises for them
//! (`docs/ghidra/functions/ps4-omega-eu/shockwave.md`, "Who raises one").
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted PS4 packages.

use oag_core::math::{Quat, Vec3};
use oag_gameplay::PlayerInputs;
use oag_gameplay::input::InputSnapshot;
use oag_raceplay::Race;
use oag_tables::weapons::Weapon;
use oag_title::shockwave::{Ripple, Ripples};

fn laws() -> &'static Ripples {
    oag_omega::TITLE
        .effects
        .ripples
        .expect("Omega names its rings")
}

fn started() -> Option<Race> {
    let source = oag_testdata::exact("data/extracted/ps4")?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        ..oag_raceplay::Options::default()
    })
    .expect("loading an Omega race");
    let mut race = Race::start(loaded.setup, loaded.view, loaded.modules);
    tick(&mut race, 90);
    Some(race)
}

fn tick(race: &mut Race, ticks: usize) {
    let idle = PlayerInputs::single(InputSnapshot::EMPTY);
    for _ in 0..ticks {
        race.tick(&idle);
    }
}

fn count(race: &Race, law: Ripple) -> usize {
    let rings = race.ripples_for_tests();
    rings.iter().filter(|(of, _, _)| *of == law).count()
}

/// Lays `weapon` over the track and puts a craft into it.
fn set_off(race: &mut Race, weapon: Weapon, at: Vec3) {
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(weapon, at, 7, 20.0, Quat::IDENTITY),
        "a free slot"
    );
    tick(race, 90);
    let home = race.core.sim.world.ships[0].physics.body;
    race.core.sim.world.ships[0].physics.body.position = at;
    tick(race, 1);
    race.core.sim.world.ships[0].physics.body = home;
}

#[test]
#[ignore = "needs the extracted package under data/extracted/ps4/"]
fn an_omega_races_blasts_and_bolt_raise_their_rings() {
    let Some(mut race) = started() else { return };
    let up = Vec3::Y * 40.0;
    let at = race.core.sim.world.ships[0].physics.body.position + up;

    set_off(&mut race, Weapon::Bomb, at);
    assert_eq!(laws().bomb.len(), 2);
    for law in laws().bomb {
        assert_eq!(count(&race, *law), 1, "the Bomb's rings");
    }

    tick(&mut race, 120);
    let at = race.core.sim.world.ships[0].physics.body.position + up;
    set_off(&mut race, Weapon::Mine, at);
    assert_eq!(count(&race, laws().mine[0]), 1, "the Mine's ring");

    tick(&mut race, 120);
    assert!(race.ripples_for_tests().is_empty(), "every ring has ended");
    let body = race.core.sim.world.ships[0].physics.body;
    let sky = body.position + body.up() * 60.0;
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .charge_up(sky, body.forward() * 80.0, 7, 0.2),
        "a free slot"
    );
    tick(&mut race, 2);
    let launch = laws().plasma_launch;
    assert_eq!(launch.map(|law| count(&race, law)), [1, 1], "the launch");
    let mut hit = 0;
    for _ in 0..600 {
        tick(&mut race, 1);
        hit = hit.max(count(&race, laws().plasma_hit[0]));
    }
    assert_eq!(hit, 1, "the Plasma's hit raises one");
}

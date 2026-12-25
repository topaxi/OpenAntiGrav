//! The spray craft tow over Altima's water, on 2048's and Omega's own files
//! (`docs/ghidra/functions/vita-2048-eu-v104/surface-trails.md`).
//!
//! **`#[ignore]`d**: needs the Vita 2048 and Omega extractions under `data/extracted/`.

use oag_gameplay::PlayerInputs;

/// The two patches of water Altima's collision file marks, as `(x range, z range)`.
const FORDS: [((f32, f32), (f32, f32)); 2] = [
    ((-20.5, 220.9), (1344.1, 1466.2)),
    ((-375.4, -267.7), (1359.2, 1450.6)),
];

/// A field flown round a lap: every craft tows a spray over each ford and nowhere else.
fn check_field(source: &str, track: &str) {
    let Some(source_path) = oag_testdata::exact(source) else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source_path.display().to_string(),
        class: "VENOM".to_string(),
        track: Some(track.to_string()),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    // The spray rests past 750 units from the camera, so the player flies too.
    race.core.sim.set_autopilot(true);
    let crafts = usize::from(race.core.sim.world.ship_count);
    let mut seen = [[false; 2]; oag_gameplay::MAX_SHIPS];
    let mut most_alive = 0;
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 * 75 {
        race.tick(&PlayerInputs::none());
        for (slot, seen) in seen.iter_mut().enumerate().take(crafts) {
            let (towed, alive) = race.water_tail_for_tests(slot);
            if !towed {
                continue;
            }
            most_alive = most_alive.max(alive);
            let at = race.core.sim.world.ships[slot].physics.body.position;
            let ford = FORDS.iter().position(|((west, east), (south, north))| {
                (west - 2.0..east + 2.0).contains(&at.x)
                    && (south - 2.0..north + 2.0).contains(&at.z)
            });
            seen[ford.unwrap_or_else(|| panic!("{source}: a spray off the water at {at:?}"))] =
                true;
        }
    }
    assert!(crafts > 1, "{source}: no field");
    assert_eq!(
        seen[0], [true; 2],
        "{source}: the player towed no spray over a ford"
    );
    assert!(
        seen[1..crafts].contains(&[true; 2]),
        "{source}: no opponent towed one over both fords: {seen:?}"
    );
    assert!(most_alive > 0, "{source}: the spray threw no particle");
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_field_tows_spray_over_altimas_fords() {
    check_field(
        "data/extracted/vita/PCSF00007",
        r"Data\art\published\environments\altima\track.vex",
    );
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_field_tows_spray_over_altimas_fords() {
    check_field(
        "data/extracted/ps4",
        r"Data\environments2048\altima\track.vex",
    );
}

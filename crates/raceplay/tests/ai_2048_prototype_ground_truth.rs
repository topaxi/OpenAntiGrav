//! This project's driver flying 2048's AI Feisar prototype alone on Talons Junction: it plans
//! its corners at the engine power its pad count gives, and steers for speed pads
//! (`docs/gameplay/ai.md`, "A craft with a pad meter").
//!
//! And its flying Piranha's prototype on the airbrakes ("A craft that turns on its airbrakes").
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(ai_2048_prototype_ground_truth::)'
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

const LONE: usize = 1;

/// Runs the Feisar prototype until it starts lap `upto`, and answers its lap times in ticks and
/// its wall contact ticks.
fn lone(class: &str, upto: u32) -> Option<(Vec<u64>, u32)> {
    fly(r"Feisar2048\4", "Talons_Junction", class, upto).map(|(laps, wall, _)| (laps, wall))
}

/// [`lone`] for any craft, also answering whether it is still racing at the end.
fn fly(craft: &str, circuit: &str, class: &str, upto: u32) -> Option<(Vec<u64>, u32, bool)> {
    let source = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    let mut archives = oag_assets::Archives::open(&source.display().to_string(), oag_2048::TITLE)
        .expect("the 2048 package opens");
    let documents = race::catalogue::documents(
        &mut archives,
        &[
            oag_2048::TITLE.plugin_definition,
            oag_2048::TITLE.track_plugin_definition.expect("split"),
        ],
    );
    let track = race::catalogue::all_tracks(&documents)
        .into_iter()
        .find(|track| !track.reversed && track.id == circuit)
        .expect("the circuit");
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(track.entry_name()),
        team: Some(r"Feisar2048\3".to_string()),
        grid_teams: vec![Some(craft.to_string())],
        seed: Some(1),
        ..race::Options::default()
    })
    .expect("the race loads");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for (slot, ship) in race.core.sim.world.ships.iter_mut().enumerate() {
        ship.active = slot == LONE;
    }
    let (mut laps, mut started) = (Vec::new(), 0);
    let mut lap = race.core.sim.world.ships[LONE].standing.lap;
    for tick in 0..18_000 {
        race.tick(&PlayerInputs::none());
        let now = race.core.sim.world.ships[LONE].standing.lap;
        if now != lap {
            if lap > 0 {
                laps.push(tick - started);
            }
            (lap, started) = (now, tick);
            if now >= upto {
                break;
            }
        }
    }
    let racing =
        race.core.sim.world.ships[LONE].physics.craft_state == oag_physics::CraftState::Racing;
    Some((laps, race.core.sim.wall_contact_ticks_of(LONE), racing))
}

/// Without the pads it seeks, the craft's second lap at VENOM takes about 51 s.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_metered_craft_collects_the_pads_that_make_it_fast() {
    let Some((laps, _)) = lone("VENOM", 3) else {
        return;
    };
    assert!(laps.last().is_some_and(|&t| t < 45 * 60), "{laps:?}");
}

/// Planned at the file's engine alone, it touches the walls for about 400 ticks in these
/// five minutes. Planned at the engine it has, 100 to 265 over 34 starts a centimetre apart.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_metered_craft_brakes_for_the_engine_it_has() {
    let Some((laps, wall)) = lone("RAPIER", u32::MAX) else {
        return;
    };
    assert!(laps.len() >= 3, "{laps:?}");
    assert!(wall < 300, "{wall} wall ticks");
}

/// Piranha's prototype turns 2.3 degrees in 45 ticks on its stick. On its airbrakes our driver
/// takes it round Talons Junction at craft `1`'s pace; without them it never completes a lap.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_prototype_the_stick_cannot_turn_gets_round_on_its_airbrakes() {
    let Some((laps, _, racing)) = fly(r"Piranha2048\4", "Talons_Junction", "VENOM", 3) else {
        return;
    };
    assert!(racing, "destroyed after {laps:?}");
    assert!(
        laps.len() >= 2 && laps.iter().all(|&t| t < 50 * 60),
        "{laps:?}"
    );
}

/// `Sol 2`'s corners are tighter than the airbrakes' yaw holds: the craft gets its three laps
/// only by lifting and shifting back when it runs wide, and is destroyed on the second otherwise.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_prototype_on_its_airbrakes_shifts_off_the_walls_it_runs_wide_at() {
    let Some((laps, wall, racing)) = fly(r"Piranha2048\4", "Sol_2", "VENOM", 4) else {
        return;
    };
    assert!(racing, "destroyed after {laps:?}");
    assert!(laps.len() >= 3, "{laps:?}");
    assert!(wall < 1000, "{wall} wall ticks");
}

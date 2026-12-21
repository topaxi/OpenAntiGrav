//! What a field of AI craft does with its Zone Battle bar on Wipeout HD/Fury's disc, per skill:
//! boosts, absorbs, barriers hit, deaths and the zones each craft ends on
//! (`docs/gameplay/race-modes.md`, "Zone Battle"). It asserts nothing.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     --no-capture -E 'test(zone_battle_bar_sweep)'
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// Ticks a race may take: the target has fallen to 1 well before.
const LONGEST: usize = 420 * 60;

#[derive(Default)]
struct Tally {
    boosts: u32,
    absorbs: u32,
    barriers: u32,
    deaths: u32,
}

/// One race flown by nobody, to its winner.
fn fly(loaded: &race::Loaded, original: bool, difficulty: oag_ai::Difficulty) -> String {
    let mut race = race::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.fly_camera_craft_as(oag_title::demo::CameraCraft::Opponent);
    if original {
        assert!(race.core.sim.use_original_ai(None, difficulty.level()));
    }
    let mut tally = Tally::default();
    let mut before = race.core.sim.world.clone();
    for _ in 0..LONGEST {
        race.tick(&PlayerInputs::none());
        let now = race.core.sim.world.clone();
        let (was, is) = (before.zone_battle.unwrap(), now.zone_battle.unwrap());
        for slot in 0..usize::from(is.rules.count) {
            let (a, b) = (&before.ships[slot].physics, &now.ships[slot].physics);
            let racing = oag_physics::CraftState::Racing;
            if a.craft_state == racing && b.craft_state != racing {
                tally.deaths += 1;
            }
            let spent = was.rules.racers[slot].bar > 0 && is.rules.racers[slot].bar == 0;
            if spent && is.rules.racers[slot].zone > was.rules.racers[slot].zone + 0.06 {
                tally.boosts += 1;
            }
            if b.shield_pickup_timer > a.shield_pickup_timer {
                tally.absorbs += 1;
            }
            if a.shield - b.shield >= 39.0 {
                tally.barriers += 1;
            }
        }
        before = now;
        if is.rules.winner().is_some() {
            break;
        }
    }
    let end = before.zone_battle.unwrap();
    let mut zones: Vec<f32> = end.rules.racers[..usize::from(end.rules.count)]
        .iter()
        .map(|racer| racer.zone)
        .collect();
    zones.sort_by(|a, b| b.total_cmp(a));
    let zones: Vec<String> = zones.iter().map(|zone| format!("{zone:.1}")).collect();
    format!(
        "{} | {} | {} | {} | {:.0} s at target {} | {}",
        tally.boosts,
        tally.absorbs,
        tally.barriers,
        tally.deaths,
        end.rules.race_time,
        end.rules.target,
        zones.join(" ")
    )
}

fn sweep(difficulty: oag_ai::Difficulty) {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let Some(path) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    for seed in [1, 2, 3] {
        let loaded = race::load(&race::Options {
            source: path.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::ZoneBattle,
            track: Some(oag_hd::race::DEFAULT_TRACK.to_string()),
            seed: Some(seed),
            difficulty,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading an HD Zone Battle race");
        for (original, driver) in [(true, "original"), (false, "ours")] {
            println!(
                "| {} | {driver} | {seed} | {} |",
                difficulty.name(),
                fly(&loaded, original, difficulty)
            );
        }
    }
}

#[test]
#[ignore = "a sweep that prints: set OAG_SWEEP=1, read the table"]
fn novice() {
    sweep(oag_ai::Difficulty::Novice);
}

#[test]
#[ignore = "a sweep that prints: set OAG_SWEEP=1, read the table"]
fn skilled() {
    sweep(oag_ai::Difficulty::Skilled);
}

#[test]
#[ignore = "a sweep that prints: set OAG_SWEEP=1, read the table"]
fn elite() {
    sweep(oag_ai::Difficulty::Elite);
}

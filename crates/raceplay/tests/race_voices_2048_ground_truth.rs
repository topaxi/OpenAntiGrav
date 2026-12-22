//! 2048's announcer speaks the race's lines where its executable posts them
//! (`docs/ghidra/functions/vita-2048-eu-v104/race-voices.md`): the autopilot drives a two-lap
//! event, and every line raised is noted with the tick and the player's lap.
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::{Cue, RaceVoice};

const SOURCE: &str = "data/extracted/vita/PCSF00007";

/// Each race line one two-lap race raised, with the player's lap and whether the player had
/// finished when it did. `None` where the package is missing.
fn lines_of_a_race(mode: oag_race::Mode) -> Option<Vec<(RaceVoice, u32, bool)>> {
    let source = oag_testdata::exact(SOURCE)?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        mode,
        laps_override: Some(2),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    for line in RaceVoice::ALL {
        let cue = Cue::RaceVoice(line);
        assert!(
            loaded.view.sounds.voices_available(cue),
            "{line:?} did not load: {:#?}",
            loaded.report
        );
    }
    let mut race = oag_raceplay::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.core.sim.set_autopilot(true);
    race.watch_laps(&loaded.hud, None);
    let mut raised = Vec::new();
    let mut after_finish = 0;
    for _ in 0..30_000 {
        race.tick(&PlayerInputs::none());
        let state = race.core.sim.world.primary_race();
        let (lap, finished) = (state.lap, state.finished);
        for event in race.core.sim.drain_cues() {
            if let Cue::RaceVoice(line) = event.cue {
                raised.push((line, lap, finished));
            }
        }
        if finished {
            after_finish += 1;
            if after_finish > 300 {
                return Some(raised);
            }
        }
    }
    panic!("the autopilot did not finish: {raised:?}");
}

/// The arcade race's end posts no line (`0x812bbc5c`): the last lap's start is all it says before
/// the results page.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_single_race_announces_the_final_lap_once_and_no_race_complete() {
    let Some(lines) = lines_of_a_race(oag_race::Mode::SingleRace) else {
        return;
    };
    assert_eq!(lines, [(RaceVoice::FinalLap, 2, false)]);
}

/// A time trial is the speed-lap class, whose ending posts `RACE_Race_complete` (`0x812c0c8a`).
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_time_trial_announces_the_final_lap_then_race_complete() {
    let Some(lines) = lines_of_a_race(oag_race::Mode::TimeTrial) else {
        return;
    };
    assert_eq!(
        lines,
        [
            (RaceVoice::FinalLap, 2, false),
            (RaceVoice::Complete, 3, true)
        ]
    );
}

/// An Eliminator run ends on kills and has no lap total, so no lap is its last: the one line it
/// raises here is the completion. The kills are written rather than fought for.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_eliminator_announces_race_complete_and_no_final_lap() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        mode: oag_race::Mode::Eliminator,
        eliminator_kill_target: Some(1),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.core.sim.set_autopilot(true);
    race.watch_laps(&loaded.hud, None);
    let mut raised = Vec::new();
    // Past the second crossing, then one kill.
    for tick in 0..14_000 {
        if tick == 13_900 {
            let standing = &mut race.core.sim.world.ships[0].standing;
            standing.kills = 1;
            standing.score = 1000.0;
        }
        race.tick(&PlayerInputs::none());
        for event in race.core.sim.drain_cues() {
            if let Cue::RaceVoice(line) = event.cue {
                raised.push(line);
            }
        }
    }
    assert!(race.core.sim.finished(), "the kill target ends the run");
    assert!(
        race.core.sim.world.primary_race().lap >= 2,
        "laps were driven"
    );
    assert_eq!(raised, [RaceVoice::Complete]);
}

/// A speed lap has no lap total: no lap is its last, END SESSION is what ends it, and that
/// posts the completion once.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_speed_lap_ends_on_end_session_with_race_complete_and_no_final_lap() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        mode: oag_race::Mode::SpeedLap,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.core.sim.set_autopilot(true);
    race.watch_laps(&loaded.hud, None);
    let mut raised = Vec::new();
    let note = |race: &mut oag_raceplay::Race, raised: &mut Vec<RaceVoice>| {
        for event in race.core.sim.drain_cues() {
            if let Cue::RaceVoice(line) = event.cue {
                raised.push(line);
            }
        }
    };
    for _ in 0..14_000 {
        race.tick(&PlayerInputs::none());
        note(&mut race, &mut raised);
    }
    assert!(!race.core.sim.finished(), "no lap count ends a speed lap");
    let standing = *race.core.player_standing();
    assert!(standing.lap >= 3, "laps were driven: {}", standing.lap);
    let best = standing.best_lap_ticks.expect("a timed lap");
    race.ask_end_session();
    race.tick(&PlayerInputs::none());
    note(&mut race, &mut raised);
    race.ask_end_session();
    assert!(race.core.sim.finished());
    assert_eq!(raised, [RaceVoice::Complete]);
    // The driver flies on and its later laps are not the session's.
    for _ in 0..9_000 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(race.core.player_standing().best_lap_ticks, Some(best));
}

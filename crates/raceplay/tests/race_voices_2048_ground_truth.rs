//! 2048's announcer speaks the race's lines where its executable posts them
//! (`docs/ghidra/functions/vita-2048-eu-v104/race-voices.md`): the autopilot drives a two-lap
//! event, and every line raised is noted with the tick and the player's lap. The same race
//! raises the perfect-lap and new-lap-record lines, against a stored best any lap beats.
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::{Cue, RaceVoice};

const SOURCE: &str = "data/extracted/vita/PCSF00007";

/// A stored best slower than any lap the autopilot drives, so the first counted lap beats it.
const SLOW_RECORD_TICKS: u32 = 60 * 3600;

/// One announcer line, with the player's lap and whether the player had finished when it was
/// raised.
type Heard = (Cue, u32, bool);

/// The lines that are a lap crossing's or the race's own.
fn is_announced(cue: Cue) -> bool {
    matches!(cue, Cue::RaceVoice(_) | Cue::PerfectLap | Cue::NewLapRecord)
}

/// Every line one two-lap race raised. `None` where the package is missing.
fn lines_of_a_race(mode: oag_race::Mode) -> Option<Vec<Heard>> {
    lines_of_a_race_in(mode, None)
}

/// [`lines_of_a_race`], for an event of the HD or Fury `campaign`.
fn lines_of_a_race_in(mode: oag_race::Mode, campaign: Option<&str>) -> Option<Vec<Heard>> {
    let source = oag_testdata::exact(SOURCE)?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        mode,
        laps_override: Some(2),
        add_on_campaign: campaign.map(str::to_string),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    // A campaign race has no place line (`hd-lineage-sounds.md`).
    let lines = match campaign {
        Some(_) => vec![RaceVoice::FinalLap, RaceVoice::Complete],
        None => RaceVoice::ALL
            .into_iter()
            .filter(|&line| line != RaceVoice::TournamentComplete)
            .collect(),
    };
    for cue in lines.into_iter().map(Cue::RaceVoice).chain(Cue::LAP_VOICES) {
        assert_audible(&loaded.view.sounds, cue, &loaded.report);
    }
    let mut race = oag_raceplay::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.core.sim.set_autopilot(true);
    race.watch_laps(&loaded.hud, Some(SLOW_RECORD_TICKS));
    let mut raised = Vec::new();
    let mut after_finish = 0;
    let mut held_a_turbo = false;
    for _ in 0..30_000 {
        held_a_turbo |= race.core.ship_pickup() == Some(oag_tables::weapons::Weapon::Turbo);
        race.tick(&PlayerInputs::none());
        let state = race.core.sim.world.primary_race();
        let (lap, finished) = (state.lap, state.finished);
        for event in race.core.sim.drain_cues() {
            if is_announced(event.cue) {
                raised.push((event.cue, lap, finished));
            }
        }
        if finished {
            after_finish += 1;
            if after_finish > 300 {
                // One race flown answers both: 2048's own time trial gives no Turbo on a
                // crossing, the campaign's does (`free-lap-turbo.md`).
                if mode == oag_race::Mode::TimeTrial {
                    assert_eq!(held_a_turbo, campaign.is_some(), "{campaign:?}");
                }
                return Some(raised);
            }
        }
    }
    panic!("the autopilot did not finish: {raised:?}");
}

/// The cue loaded and its first waveform is not silence.
fn assert_audible(sounds: &oag_sound::sfx::Banks, cue: Cue, report: &[String]) {
    let mut rng = oag_core::rng::Rng::new(1);
    let (line, _) = sounds
        .pick(cue, &mut rng)
        .unwrap_or_else(|| panic!("{cue:?} did not load: {report:#?}"));
    let mut mixer = oag_audio::Mixer::new(48_000);
    assert!(
        mixer
            .play(oag_audio::Play::once(line, oag_audio::Bus::Speech))
            .is_some()
    );
    let mut out = vec![0.0; 2 * 48_000];
    mixer.render(&mut out);
    assert!(mixer.peak() > 0.01, "{cue:?} plays as silence");
}

/// Lap 1 scrapes a wall in the field's traffic, so its crossing earns the record line and the
/// last lap's alone; the finishing crossing earns no lap line, and the arcade race's end posts
/// no line (`0x812bbc5c`).
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_single_race_announces_the_final_lap_once_and_no_race_complete() {
    let Some(lines) = lines_of_a_race(oag_race::Mode::SingleRace) else {
        return;
    };
    assert_eq!(
        lines,
        [
            (Cue::NewLapRecord, 2, false),
            (Cue::RaceVoice(RaceVoice::FinalLap), 2, false),
        ]
    );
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
            (Cue::PerfectLap, 2, false),
            (Cue::RaceVoice(RaceVoice::FinalLap), 2, false),
            (Cue::RaceVoice(RaceVoice::Complete), 3, true)
        ]
    );
}

/// An HD campaign event raises the same lines on the same crossings; only the banks differ.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_hd_campaign_time_trial_raises_the_same_lap_lines() {
    let Some(lines) = lines_of_a_race_in(oag_race::Mode::TimeTrial, Some("HD")) else {
        return;
    };
    assert_eq!(
        lines,
        [
            (Cue::PerfectLap, 2, false),
            (Cue::RaceVoice(RaceVoice::FinalLap), 2, false),
            (Cue::RaceVoice(RaceVoice::Complete), 3, true)
        ]
    );
}

/// The HD campaign's single race earns the record line its own bank holds.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_hd_campaign_single_race_raises_the_record_line() {
    let Some(lines) = lines_of_a_race_in(oag_race::Mode::SingleRace, Some("HD")) else {
        return;
    };
    assert!(lines.contains(&(Cue::NewLapRecord, 2, false)), "{lines:?}");
    assert!(
        lines.contains(&(Cue::RaceVoice(RaceVoice::FinalLap), 2, false)),
        "{lines:?}"
    );
}

/// A Zone event's perfect-lap line comes out of its own bank, `speech_zone_NGP.bnk`, which
/// holds no record line, and the lap code tests no mode before either bit (`0x811c2ad6`).
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_zone_run_announces_a_perfect_lap_from_its_own_bank_and_no_record() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        mode: oag_race::Mode::Zone,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("RACE_Perfect_lap") && line.contains("speech_zone_NGP.bnk")),
        "{:#?}",
        loaded.report
    );
    assert_audible(&loaded.view.sounds, Cue::PerfectLap, &loaded.report);
    let mut race = oag_raceplay::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.core.sim.set_autopilot(true);
    race.watch_laps(&loaded.hud, Some(SLOW_RECORD_TICKS));
    let mut raised = Vec::new();
    for _ in 0..30_000 {
        race.tick(&PlayerInputs::none());
        let lap = race.core.sim.world.primary_race().lap;
        for event in race.core.sim.drain_cues() {
            if is_announced(event.cue) {
                raised.push((event.cue, lap));
            }
        }
        if !raised.is_empty() {
            break;
        }
    }
    assert_eq!(raised, [(Cue::PerfectLap, 2)]);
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

/// An HD or Fury campaign race as `mode`, or a native race with `None`.
fn loaded_campaign(mode: oag_race::Mode, campaign: Option<&str>) -> Option<oag_raceplay::Loaded> {
    let source = oag_testdata::exact(SOURCE)?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source: source.display().to_string(),
            class: "VENOM".to_string(),
            seed: Some(1),
            mode,
            add_on_campaign: campaign.map(str::to_string),
            ..oag_raceplay::Options::default()
        })
        .expect("loading the race"),
    )
}

/// Which bank the report says `name`'s waveforms came out of.
fn loaded_from<'a>(report: &'a [String], name: &str) -> Vec<&'a str> {
    let prefix = format!("sfx: {name} -> ");
    report
        .iter()
        .filter_map(|line| line.strip_prefix(&prefix)?.split_once(" from "))
        // A streamed line's report names its files after the bank.
        .map(|(_, bank)| bank.split(';').next().unwrap_or(bank))
        .map(|bank| bank.split(" (").next().unwrap_or(bank))
        .collect()
}

/// An HD-lineage race reads HD's `PERFECT_LAP`, `NEW_LAP_REC` and `FINAL_LAP` in place of the
/// `RACE_` lines, out of the bank its mode opens and, for the final lap, `speech_results.bnk`
/// (`race-voices.md`, "HD-lineage races"). A native event keeps 2048's.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_hd_campaign_race_loads_hds_lap_lines_and_a_native_race_keeps_2048s() {
    use oag_race::Mode;
    const SOUND: &str = r"Data\audio\sound";
    const DLC: &str = r"Data\audio\DLC1";
    let Some(native) = loaded_campaign(Mode::SingleRace, None) else {
        return;
    };
    for name in ["PERFECT_LAP", "NEW_LAP_REC", "FINAL_LAP"] {
        assert!(loaded_from(&native.report, name).is_empty(), "{name}");
    }
    for name in ["RACE_Perfect_lap", "RACE_New_lap_record", "RACE_Final_lap"] {
        assert_eq!(
            loaded_from(&native.report, name),
            [format!(r"{SOUND}\Speech_NGP.bnk")],
            "{name}"
        );
    }
    let lines = [
        Cue::PerfectLap,
        Cue::NewLapRecord,
        Cue::RaceVoice(RaceVoice::FinalLap),
    ];
    let mut rng = oag_core::rng::Rng::new(1);
    let mut length = |loaded: &oag_raceplay::Loaded, cue| {
        let (line, _) = loaded.view.sounds.pick(cue, &mut rng).expect("loaded");
        line.seconds()
    };
    for (campaign, mode, bank) in [
        ("HD", Mode::SingleRace, format!(r"{SOUND}\speech.bnk")),
        ("Fury", Mode::Zone, format!(r"{DLC}\speech_zone.bnk")),
        ("Fury", Mode::Eliminator, format!(r"{DLC}\speech_elim.bnk")),
    ] {
        let hd = loaded_campaign(mode, Some(campaign)).expect("found above");
        for name in ["PERFECT_LAP", "NEW_LAP_REC"] {
            assert!(
                loaded_from(&hd.report, name)
                    .iter()
                    .any(|from| from.eq_ignore_ascii_case(&bank)),
                "{mode:?} {name}: {:#?}",
                hd.report
            );
        }
        assert_eq!(
            loaded_from(&hd.report, "FINAL_LAP"),
            [format!(r"{SOUND}\speech_results.bnk")],
            "{mode:?}"
        );
        for cue in lines {
            assert_audible(&hd.view.sounds, cue, &hd.report);
        }
        if mode == Mode::SingleRace {
            for cue in lines {
                assert!(
                    (length(&hd, cue) - length(&native, cue)).abs() > 0.01,
                    "{cue:?} is still the RACE_ line"
                );
            }
        }
    }
}

/// A Zone event's verdict comes out of `speech_zone_NGP.bnk`, the speech slot the original fills
/// for it (`pickup-voice.md`, "Who posts what"); an event race's stays in `Speech_NGP.bnk`.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_zone_events_verdict_is_read_from_the_zone_speech_bank() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    for (mode, bank) in [
        (oag_race::Mode::Zone, "speech_zone_NGP.bnk"),
        (oag_race::Mode::SingleRace, "Speech_NGP.bnk"),
    ] {
        let loaded = oag_raceplay::load(&oag_raceplay::Options {
            source: source.display().to_string(),
            class: "VENOM".to_string(),
            seed: Some(1),
            mode,
            ..oag_raceplay::Options::default()
        })
        .expect("loading the race");
        for (name, cue) in [
            ("RACE_Pass", Cue::PassVoice),
            ("RACE_Elite_pass", Cue::ElitePassVoice),
        ] {
            let prefix = format!("sfx: {name} -> ");
            let lines: Vec<&String> = loaded
                .report
                .iter()
                .filter(|line| line.starts_with(&prefix))
                .collect();
            assert_eq!(lines.len(), 1, "{mode:?} {name}: {lines:?}");
            assert!(
                lines[0].contains(&format!(r"from Data\audio\sound\{bank} (english\")),
                "{mode:?}: {}",
                lines[0]
            );
            assert!(loaded.view.sounds.voices_available(cue), "{mode:?} {cue:?}");
        }
    }
}

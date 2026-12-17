//! `M_PGRIDSHIPMODELDATA` wired into the AI grid: `"2048 - Event 6"`'s own
//! seven authored opponents reach `race::load_event`'s output roster, in
//! place of `oag_race::roster::teams_for_slots`'s own roster draw (Pulse's
//! law, inherited) - see `oag_2048::campaign::craft::grid_craft`'s own doc comment
//! for the census this pins one row of, and `docs/formats/2048-campaign.md`'s
//! "Craft choice" section for the full write-up.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship - `data/extracted/vita/PCSF00007/base`, the
//! decrypted EU package. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^vita_2048_campaign_grid_ground_truth::/)'
//! ```

use std::path::{Path, PathBuf};

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

fn sp_xml_document() -> Option<oag_tables::mjolnir::Document> {
    let source = source()?;
    let mut archives = oag_2048::open(&source.display().to_string()).expect("mounting 2048");
    let bytes = archives
        .read_name(oag_2048::campaign::SP_XML)
        .unwrap_or_else(|e| panic!("reading {}: {e}", oag_2048::campaign::SP_XML));
    let text = String::from_utf8(bytes).expect("SP.xml is not valid UTF-8");
    Some(oag_tables::mjolnir::parse(&text))
}

/// `"2048 - Event 6"`'s own `M_PGRIDSHIPMODELDATA`, measured directly
/// against the real EU v1.04 file: all 7 slots authored, every one
/// resolving - three `Feisar2048` (`combat`), two `Auricom2048` (`combat`),
/// two `AG_Systems2048` (`combat`). Read at the data layer alone, with no
/// `race::load_event`/loader involved, so a failure here says "the parse
/// drifted" rather than "the wiring did".
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn event_6_authors_all_seven_grid_slots_and_they_resolve() {
    let Some(doc) = sp_xml_document() else {
        return;
    };
    let instance = doc
        .instance_named("2048 - Event 6")
        .expect("\"2048 - Event 6\" is not in SP.xml");

    let grid = oag_2048::campaign::craft::grid_craft(&doc, instance);
    assert_eq!(
        grid,
        vec![
            Some(r"Feisar2048\1".to_string()),
            Some(r"Feisar2048\1".to_string()),
            Some(r"Feisar2048\1".to_string()),
            Some(r"Auricom2048\1".to_string()),
            Some(r"Auricom2048\1".to_string()),
            Some(r"AG_Systems2048\1".to_string()),
            Some(r"AG_Systems2048\1".to_string()),
        ],
        "grid_craft drifted from the real file's own M_PGRIDSHIPMODELDATA"
    );
}

/// The same event through the actual launch path: `race::load_event` places
/// the same seven teams onto the AI grid slots in the authored order (this event leaves
/// `m_bShuffleGameModeGrid` false), and the player's own choice
/// (forced to a fixed team here so the assertion does not depend on this
/// title's own default) still lands in slot 0 untouched.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn load_event_places_event_6s_authored_roster_on_the_ai_grid() {
    let Some(source) = source() else { return };
    let options = oag_raceplay::Options {
        source: source.display().to_string(),
        team: Some(r"Qirex2048\2".to_string()),
        ..oag_raceplay::Options::default()
    };
    let loaded = oag_raceplay::load_event(&options, "2048 - Event 6").expect("the event loads");

    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("grid: 7 of 7 AI slot(s) authored")),
        "report never mentions the grid override: {:?}",
        loaded.report
    );
    let expected_roster = [
        r"Qirex2048\2", // slot 0, the player's own forced pick above
        r"Feisar2048\1",
        r"Feisar2048\1",
        r"Feisar2048\1",
        r"Auricom2048\1",
        r"Auricom2048\1",
        r"AG_Systems2048\1",
        r"AG_Systems2048\1",
    ]
    .join(", ");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains(&format!("grid liveries: {expected_roster}"))),
        "the resolved slot roster does not match \"2048 - Event 6\"'s own authored grid: {:?}",
        loaded.report
    );
}

/// A native Zone event authors no `M_SPEEDCLASS`, and races Venom like every campaign Zone
/// race, not the class the caller (the RACE page's stored pick) holds. Omega ships the same
/// events off the same `SP.xml`. Fails if an event leaves the class as the caller's.
#[test]
#[ignore = "needs the extracted packages under data/extracted/vita/ and ps4/"]
fn a_zone_event_races_venom_whatever_class_the_caller_holds() {
    let Some(vita) = source() else { return };
    let omega = oag_testdata::exact("data/extracted/ps4");
    for source in [Some(vita), omega].into_iter().flatten() {
        let options = oag_raceplay::Options {
            source: source.display().to_string(),
            class: "PHANTOM".to_string(),
            ..oag_raceplay::Options::default()
        };
        let (loaded, _) =
            oag_raceplay::load_event_sim(&options, "2048 - Event 3-2").expect("the event loads");
        assert_eq!(
            (loaded.setup.mode, loaded.setup.class.as_str()),
            (oag_race::Mode::Zone, "VENOM"),
            "{}",
            loaded.title.name
        );
    }
}

/// A campaign TIME TRIAL event (`GameMode_SpeedLapRace` with laps) is a solo run against the
/// clock: the event launch resolves `time_trial`, which fields no opponent, and keeps the
/// event's own lap count. Fails if the event maps back to `single_race` (seven opponents).
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_time_trial_event_launches_with_no_opponents() {
    let Some(vita) = source() else { return };
    let omega = oag_testdata::exact("data/extracted/ps4");
    for (source, name) in [Some(vita), omega]
        .into_iter()
        .flatten()
        .flat_map(|s| [(s.clone(), "2048 - Event 3"), (s, "2048 - Event 3-1")])
    {
        let options = oag_raceplay::Options {
            source: source.display().to_string(),
            ..oag_raceplay::Options::default()
        };
        let (loaded, _) = oag_raceplay::load_event_sim(&options, name).expect("the event loads");
        let setup = &loaded.setup;
        assert_eq!(setup.mode, oag_race::Mode::TimeTrial, "{name}");
        assert_eq!(setup.mode.opponent_count(), 0, "{name}");
        assert!(!setup.opponents && !setup.mode.has_opponents(), "{name}");
        assert!(setup.laps_override.is_some(), "{name}: keeps its own laps");
    }
}

/// A replay of a dealt event rebuilds the same grid from its header: every stored state
/// hash matches, and the header without the event's name does not rebuild it.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_replay_of_a_dealt_event_rebuilds_the_same_grid() {
    use oag_gameplay::input::{Button, Input};
    use oag_gameplay::{InputSnapshot, PlayerInputs};
    let Some(source) = source() else { return };
    let source = source.display().to_string();
    let options = oag_raceplay::Options {
        source: source.clone(),
        seed: Some(11),
        ..oag_raceplay::Options::default()
    };
    let loaded = oag_raceplay::load_event(&options, "2048 - Event 2").expect("the event loads");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("deals its authored craft")),
        "{:?}",
        loaded.report
    );
    let seed = loaded.setup.seed;
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.start_recording(oag_replay::Header::new(
        "2048",
        "default",
        "single_race",
        "venom",
        "default",
        seed,
    ));
    let mut input = Input::new();
    for _ in 0..900 {
        input.begin_frame(Button::Cross.bit());
        race.tick(&PlayerInputs::single(InputSnapshot {
            buttons: input,
            ..InputSnapshot::default()
        }));
        race.core.sim.drain_cues();
    }
    let replay = race.recorded().expect("recording");
    let recorded = oag_raceplay::replay::load_recorded(&replay.header, &source).expect("loads");
    assert!(
        recorded.campaign_2048_event.is_none(),
        "a rebuild carries no progress to grade or bank"
    );
    let verify = |header: &oag_replay::Header| {
        let mut again = oag_raceplay::replay::rebuild(header, &source).expect("rebuilds");
        oag_replay::Verifier::run(&replay, again.core.sim.state_hash(), |events, inputs| {
            for event in events {
                again
                    .core
                    .sim
                    .apply_event(event)
                    .expect("the event applies");
            }
            again.tick(inputs);
            again.core.sim.drain_cues();
            again.core.sim.state_hash()
        })
    };
    verify(&replay.header).expect("0 state mismatches");
    let mut bare = replay.header.clone();
    bare.setup.as_mut().expect("setup").campaign_event = None;
    assert!(verify(&bare).is_err(), "the event's terms decide the run");
}

fn started(source: &Path, event: &str, forced_full_field: bool) -> oag_raceplay::Race {
    let options = oag_raceplay::Options {
        source: source.display().to_string(),
        opponents: forced_full_field,
        ..oag_raceplay::Options::default()
    };
    let loaded = oag_raceplay::load_event(&options, event).expect("the event loads");
    oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules)
}

fn position(race: &oag_raceplay::Race, ship: usize) -> [f32; 3] {
    race.core.sim.world.ships[ship]
        .physics
        .body
        .position
        .to_array()
}

/// `"2050 - Event 3-4"` and `"6-4"` author their first grid slot alone, so they are raced
/// against one rival, on the two front places with the player second
/// (`docs/gameplay/2048-grid-field.md`, "The two one-rival events").
#[test]
#[ignore = "needs the extracted packages under data/extracted/vita/ and ps4/"]
fn the_events_authoring_one_craft_field_one_rival_on_the_front_two_places() {
    let Some(vita) = source() else { return };
    let omega = oag_testdata::exact("data/extracted/ps4");
    for source in [Some(vita), omega].into_iter().flatten() {
        for event in ["2050 - Event 3-4", "2050 - Event 6-4"] {
            let race = started(&source, event, false);
            assert_eq!(race.core.sim.world.ship_count, 2, "{event}");
            // The same circuit with all eight places filled: ship `n` is on place `n`.
            let full = started(&source, event, true);
            assert_eq!(full.core.sim.world.ship_count, 8, "{event}");
            assert_eq!(position(&race, 1), position(&full, 1), "{event}: rival");
            assert_eq!(position(&race, 0), position(&full, 2), "{event}: player");
            // The lone rival draws the pilot of the last opponent slot, and flies it.
            let pilot = race.core.sim.ai_pilot(1);
            assert_eq!(pilot, full.core.sim.ai_pilot(7), "{event}: pilot");
            assert_ne!(pilot, Some(oag_ai::Pilot::BALANCED), "{event}");
        }
    }
}

/// Seven authored craft still race seven, with the player on the back place.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn an_event_authoring_seven_craft_still_fields_eight() {
    let Some(source) = source() else { return };
    let race = started(&source, "2048 - Event 6", false);
    assert_eq!(race.core.sim.world.ship_count, 8);
    let full = started(&source, "2048 - Event 6", true);
    for ship in 0..8 {
        assert_eq!(position(&race, ship), position(&full, ship), "ship {ship}");
    }
}

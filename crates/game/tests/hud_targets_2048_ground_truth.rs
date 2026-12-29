//! 2048's HUD rows that only some races fill, drawn by the disc's HUD layouts: `TARGET` in a
//! campaign Time Trial, and the ghost's name and time in a Speed Lap
//! (`docs/formats/2048-hud.md`, "The TARGET row" and "The ghost rows").
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^hud_targets_2048_ground_truth::/)'
//! ```

use std::path::{Path, PathBuf};

use oag_game::hud_views::{apply_record_target, arm_event_target, dress_record_target};
use oag_hud::{Context, RecordTarget, draw_list};
use oag_raceplay as race;
use oag_ui::frontend::Draw;
use oag_ui_screens::player::Player;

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

fn texts(hud: &oag_hud::Assets, readout: &oag_hud::Readout) -> Vec<String> {
    let layout = hud.layout.as_ref().expect("the race has a HUD layout");
    let context = Context {
        layout,
        strings: &hud.strings,
        sheet: &hud.sheet,
        art: hud.art,
        hud_line_height: 20.0,
        small_line_height: 20.0,
        default_line_height: 20.0,
        skin_line_height: 20.0,
        skin_atlas: None,
        template_digit: None,
        default_border: layout.default_border(),
        tag_label: None,
    };
    let frame = draw_list(&context, readout);
    frame
        .hud_text
        .iter()
        .chain(&frame.small_text)
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// `[pass, elite, best]` as the HUD words them; `best` is the time the row holds once elite.
fn check_event_3(source: &Path, [pass, elite, best]: [&str; 3], best_seconds: u64) {
    let options = race::Options {
        source: source.display().to_string(),
        language: Some("English".to_string()),
        ..race::Options::default()
    };
    let loaded = race::load_event(&options, "2048 - Event 3").expect("the event loads");
    let progress = loaded.campaign_2048_event.clone().expect("event progress");
    let mode = loaded.setup.mode;
    assert_eq!(mode, oag_race::Mode::TimeTrial);
    let hud = loaded.hud;
    let race = race::Race::start(loaded.setup, loaded.view, loaded.modules);

    let shown = |row: Option<&oag_records::CampaignRecord>| {
        // A track record is what the other titles' HUD would count down to.
        let mut target = RecordTarget::new(mode, "flash", None, None, None);
        target.as_mut().expect("a timed mode").authored_centis = Some(60_000);
        dress_record_target(&mut target, &Player::default(), hud.art.total_counts_up);
        arm_event_target(&mut target, mode, Some(&progress), row);
        let mut readout = race.readout();
        apply_record_target(&mut readout, target.as_ref(), None);
        readout.time_trial_pace = oag_hud::pace_for(
            readout.mode,
            readout.race_ticks.get(),
            readout.lap_ticks.get(),
            None,
            target.as_ref(),
        );
        texts(&hud, &readout)
    };
    let has = |drawn: &[String], value: &str| {
        assert!(drawn.iter().any(|t| t == "TARGET"), "no caption: {drawn:?}");
        assert!(drawn.iter().any(|t| t == value), "no {value}: {drawn:?}");
        assert!(drawn.iter().any(|t| t == "TOTAL"), "not TOTAL: {drawn:?}");
    };

    has(&shown(None), pass);
    let mut row = oag_records::CampaignRecord {
        best_medal: Some(oag_records::Medal::Bronze),
        ..oag_records::CampaignRecord::default()
    };
    has(&shown(Some(&row)), elite);
    row.best_medal = Some(oag_records::Medal::Gold);
    row.best_time_ticks = Some(best_seconds * 60);
    has(&shown(Some(&row)), best);

    // Outside an event there is no time, and no caption over it.
    let drawn = texts(&hud, &race.readout());
    assert!(!drawn.iter().any(|t| t == "TARGET"), "{drawn:?}");
}

/// `2048 - Event 3`, the Metro Park Time Trial: pass 2:10.00, elite 1:50.00. The row shows the
/// pass time until it is met, then the elite time, then the player's own best.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_campaign_time_trial_shows_the_events_own_time() {
    if let Some(source) = source() {
        check_event_3(&source, ["2.10.00", "1.50.00", "1.45.00"], 105);
    }
}

/// Omega hosts the same events on 2048's HUD files, with faster bars of its own: pass 1:55.00,
/// elite 1:45.00.
#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn omegas_campaign_time_trial_shows_the_events_own_time() {
    if let Some(source) = oag_testdata::exact("data/extracted/ps4") {
        check_event_3(&source, ["1.55.00", "1.45.00", "1.40.00"], 100);
    }
}

/// A Speed Lap with a ghost: `MY BEST`, the player's name and the ghost lap's time. Without one,
/// none of the three.
fn check_ghost_rows(source: &Path, track: &str) {
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        language: Some("English".to_string()),
        mode: oag_race::Mode::SpeedLap,
        track: Some(track.to_string()),
        ..race::Options::default()
    })
    .expect("the race loads");
    let mode = loaded.setup.mode;
    let hud = loaded.hud;
    let race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut target = RecordTarget::new(mode, "flash", None, None, None);
    dress_record_target(
        &mut target,
        &Player {
            name: "Nyx".to_string(),
            ..Player::default()
        },
        hud.art.total_counts_up,
    );
    let mut readout = race.readout();
    apply_record_target(&mut readout, target.as_ref(), Some(62 * 60 + 30));
    let drawn = texts(&hud, &readout);
    // No lap total: the lap stands alone beside `LAP`.
    assert!(
        drawn.windows(2).any(|w| w == ["LAP", "1"]),
        "no lap: {drawn:?}"
    );
    for wanted in ["MY BEST", "Nyx", "1.02.50"] {
        assert!(drawn.iter().any(|t| t == wanted), "no {wanted}: {drawn:?}");
    }
    apply_record_target(&mut readout, target.as_ref(), None);
    let without = texts(&hud, &readout);
    for gone in ["MY BEST", "Nyx", "1.02.50", "GHOST"] {
        assert!(!without.iter().any(|t| t == gone), "{gone}: {without:?}");
    }
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_speed_lap_names_and_times_its_ghost() {
    if let Some(source) = source() {
        check_ghost_rows(&source, r"Data\art\published\environments\park\track.vex");
    }
}

#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn omegas_speed_lap_names_and_times_its_ghost() {
    if let Some(source) = oag_testdata::exact("data/extracted/ps4") {
        check_ghost_rows(&source, r"Data\Environments2048\altima\track.vex");
    }
}

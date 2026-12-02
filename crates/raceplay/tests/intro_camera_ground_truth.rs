//! The pre-race flyby on a real circuit, played through a `Race`.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay intro_camera_ground_truth:: --run-ignored all
//! ```
//!
//! # What only real data can say here
//!
//! The original plays `start_grid.vex`'s camera animation before the countdown, for `AnimEnd`
//! seconds or until a held Cross (`docs/gameplay/race-intro.md`). Talon's Junction's is `1500`
//! keys, 25.0 s. This proves the loader reads it, that the world is not stepped meanwhile, that
//! the run ends on the tick the measured constants say, that the HUD comes back 30 ticks after,
//! and that a held Cross ends it when the lock lifts and not before.

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input, InputSnapshot};
use oag_raceplay as race;
use oag_raceplay::Race;

const TRACK: &str = r"Data\Environments\16_Track\track.vex";

fn started() -> Option<Race> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        track: Some(TRACK.to_string()),
        ..race::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.starts_with("pre-race flyby: ") && line.contains("25.00 s")),
        "the loader reports a 25 s flyby: {:?}",
        loaded.report
    );
    Some(Race::start(loaded.setup, loaded.view, loaded.modules))
}

fn cross() -> PlayerInputs {
    let mut buttons = Input::EMPTY;
    buttons.begin_frame(Button::Cross.bit());
    PlayerInputs::single(InputSnapshot {
        buttons,
        ..InputSnapshot::EMPTY
    })
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_flyby_runs_its_course_and_leaves_the_world_alone() {
    let Some(mut race) = started() else { return };
    assert!(
        race.hud_shown(),
        "before it begins the race draws as always"
    );
    assert!(race.begin_intro());
    assert!(
        !race.intro_ends_only_by_skip(),
        "Pulse's flyby ends at its AnimEnd, so no run needs a skip pressed for it"
    );
    assert!(!race.hud_shown());
    let before = race.core.sim.state_hash();
    let mut ticks = 0u32;
    while race.view_state().in_intro() {
        let key = race.motion_tick();
        race.tick_intro(&PlayerInputs::none());
        ticks += 1;
        assert_eq!(
            race.motion_tick(),
            key + 1,
            "the blur's snapshot must promote on every flyby tick while the world is held"
        );
        assert!(ticks < 3000, "the flyby never ended");
    }
    // The tick that ends it is the one that already shows the chase camera.
    assert_eq!(
        ticks,
        oag_pulse::pre_race::PRE_RACE.hold_ticks.value + 1500 + 1
    );
    assert_eq!(
        race.core.sim.state_hash(),
        before,
        "the flyby stepped the world"
    );
    assert_eq!(race.core.sim.world.tick, 0);
    assert!(!race.hud_shown(), "the HUD waits out the fade");
    for _ in 0..u64::from(oag_pulse::pre_race::PRE_RACE.hud_delay_ticks.value) {
        assert!(!race.hud_shown());
        race.tick(&PlayerInputs::none());
    }
    assert!(race.hud_shown());
    assert!(
        race.view_state().camera_cuts(&race.core) >= 3,
        "the cuts at 360, 720 and 1080 are counted"
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_held_cross_ends_it_when_the_lock_lifts_and_not_before() {
    let Some(mut race) = started() else { return };
    assert!(race.begin_intro());
    let mut ticks = 0u32;
    while race.view_state().in_intro() {
        race.tick_intro(&cross());
        ticks += 1;
        assert!(ticks < 3000, "a held cross did not end the flyby");
    }
    assert_eq!(ticks, oag_pulse::pre_race::PRE_RACE.lock_ticks.value + 1);
}

/// The scenery's clock runs through the flyby while the world is held at tick 0, and the
/// gantry's does not (the original starts it at the flyby's end); the flyby's end starts
/// `ScreenFlash` kind 10, white at full strength. Fails if `world_clock_seconds` drops the
/// flyby term, or if the flyby's end stops starting the wash.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_scenery_clock_runs_through_the_flyby_and_its_end_washes_white() {
    let Some(mut race) = started() else { return };
    assert!(race.begin_intro());
    assert_eq!(race.world_clock_seconds(), 0.0);
    for _ in 0..300 {
        race.tick_intro(&PlayerInputs::none());
    }
    assert_eq!(race.core.sim.world.tick, 0, "the world is held");
    assert_eq!(
        race.clock_seconds(),
        0.0,
        "the race clock and the gantry's stay put"
    );
    assert!(
        (race.world_clock_seconds() - 5.0).abs() < 1e-4,
        "the scenery's runs: 300 ticks = 5 s"
    );
    assert!(race.screen_wash().is_none(), "no wash while it plays");
    while race.view_state().in_intro() {
        race.tick_intro(&PlayerInputs::none());
    }
    let held = race.world_clock_seconds();
    assert!(held > 24.9, "frozen at the flyby's length: {held}");
    race.tick(&PlayerInputs::none());
    let wash = race.screen_wash().expect("the end of the flyby washes");
    assert!(
        wash[0] > 0.9 && wash[1] > 0.9 && wash[2] > 0.9 && wash[3] > 0.9,
        "white at full strength at its start: {wash:?}"
    );
    assert!(
        (race.world_clock_seconds() - held - 1.0 / 60.0).abs() < 1e-4,
        "continuous into the race"
    );
}

/// The flyby term of the scenery clock is drawn a share of a tick back between flyby ticks, as the
/// world's term is between race ticks, and holds still on a path that steps no flyby. Fails if
/// `flyby_seconds` steps at the tick.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_flyby_term_of_the_scenery_clock_runs_between_ticks() {
    let Some(mut race) = started() else { return };
    assert!(race.begin_intro());
    for _ in 0..300 {
        race.tick_intro(&PlayerInputs::none());
    }
    let whole = race.world_clock_seconds();
    race.set_draw_alpha(0.25);
    assert!(
        (race.world_clock_seconds() - (whole - 0.75 / 60.0)).abs() < 1e-5,
        "a quarter into the last flyby tick"
    );
    race.set_draw_alpha(1.0);
    assert_eq!(
        race.world_clock_seconds(),
        whole,
        "a capture draws the tick"
    );
    race.tick_cosmetics();
    race.set_draw_alpha(0.25);
    assert_eq!(
        race.world_clock_seconds(),
        whole,
        "a path that steps no flyby leaves its clock where it was"
    );
}

/// Collects the flyby's audio calls with the tick index each was raised on.
fn intro_calls(race: &mut Race, held: bool) -> Vec<(u32, race::intro_camera::IntroCue)> {
    let mut calls = Vec::new();
    let mut tick = 0u32;
    while race.view_state().in_intro() {
        race.tick_intro(&if held { cross() } else { PlayerInputs::none() });
        calls.extend(race.take_intro_cues().into_iter().map(|cue| (tick, cue)));
        tick += 1;
        assert!(tick < 3000, "the flyby never ended");
    }
    calls
}

/// The music-player calls alone: the voice-over's start and stop.
fn voice_calls(race: &mut Race, held: bool) -> Vec<(u32, race::intro_camera::IntroCue)> {
    use race::intro_camera::IntroCue;
    let mut calls = intro_calls(race, held);
    calls.retain(|(_, cue)| matches!(cue, IntroCue::Start(_) | IntroCue::Stop));
    calls
}

/// `RaceMode_UpdateIntro` snaps the sound effects to silence in its first call and starts their
/// fade-in when the lock counter reads `0x28` (tick 20), skipped or not. Fails if the flyby raises
/// neither call, or moves either off its tick.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_flyby_silences_the_effects_then_fades_them_in_at_counter_0x28() {
    use race::intro_camera::IntroCue;
    let want = vec![
        (0, IntroCue::SilenceEffects),
        (20, IntroCue::FadeInEffects { per_tick: 0.02 }),
    ];
    for held in [false, true] {
        let Some(mut race) = started() else { return };
        assert!(race.begin_intro());
        let mut calls = intro_calls(&mut race, held);
        calls.retain(|(_, cue)| !matches!(cue, IntroCue::Start(_) | IntroCue::Stop));
        assert_eq!(calls, want, "held Cross: {held}");
    }
}

/// `RaceMode_UpdateIntro` starts the circuit's `PreRaceDialogue` voice-over as its lock counter
/// reaches zero (the 60th call) and stops the music player when the flyby ends. Fails if the flyby
/// raises no voice calls, names another entry, or moves either off its tick.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_flyby_starts_its_voice_over_at_the_counters_zero_and_stops_it_at_the_end() {
    use race::intro_camera::IntroCue;
    let rule = &oag_pulse::pre_race::PRE_RACE;
    let Some(mut race) = started() else { return };
    assert_eq!(
        race.intro_voice_entry(),
        Some(r"Data\Sound\PreRaceDialogue\16_Track.at3"),
        "16_Track's voice-over is the disc's own entry"
    );
    assert!(race.begin_intro());
    let calls = voice_calls(&mut race, false);
    let entry = r"Data\Sound\PreRaceDialogue\16_Track.at3".to_string();
    assert_eq!(
        calls,
        vec![
            (rule.lock_ticks.value, IntroCue::Start(entry)),
            (rule.hold_ticks.value + 1500, IntroCue::Stop),
        ]
    );
}

/// A held Cross ends the flyby on the tick the counter reaches zero: the original starts and stops
/// the voice in one call, so no call is raised.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_skipped_flyby_raises_no_voice_over_at_all() {
    let Some(mut race) = started() else { return };
    assert!(race.begin_intro());
    assert_eq!(voice_calls(&mut race, true), Vec::new());
}

//! The MUSIC page of a driven game.

use super::{drive_run, pulse};

/// MUSIC SOURCE and the MUSIC page's rows reach the settings file: each saves into the booted
/// title's `[music_profiles]` table and into no other title's. MUSIC SOURCE is offered only
/// with both Pulse pressings in `data/images/`.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_music_page_saves_its_switches() {
    let Some(image) = pulse() else {
        return;
    };
    let booted = "disc:wipeout-pulse:psp";
    let run = drive_run(
        &image,
        "music-switch",
        &format!(
            "boot; select options; press cross; until page=options; \
             select audio; press cross; until page=audio; ticks 60; \
             set audio.music_source=ps2; ticks 5; \
             select music; press cross; until page=music; ticks 30; \
             set audio.music_pool.{booted}=off; ticks 5; expect page=music; \
             press circle; until page=audio; ticks 5"
        ),
        None,
        &[],
        &[],
        true,
    );
    assert!(run.output.status.success(), "{}", run.stderr());
    let saved = std::fs::read_to_string(run.profile.join("config/oag/settings.toml"))
        .expect("the run saved its settings");
    let saved: toml::Table = saved.parse().unwrap();
    let profiles = saved["music_profiles"].as_table().expect("music_profiles");
    let switched: Vec<&str> = profiles
        .iter()
        .filter(|(_, profile)| profile["music_switches"].get(booted).is_some())
        .map(|(title, _)| title.as_str())
        .collect();
    assert_eq!(
        switched,
        ["Wipeout Pulse"],
        "only the booted title: {saved}"
    );
    assert_eq!(
        profiles["Wipeout Pulse"]["music_switches"][booted].as_bool(),
        Some(false),
        "the booted disc's switch is saved off: {saved}"
    );
    let sources: Vec<&str> = profiles
        .iter()
        .filter(|(_, profile)| profile["music_source"].as_str() != Some("auto"))
        .map(|(title, _)| title.as_str())
        .collect();
    assert_eq!(sources, ["Wipeout Pulse"], "only the booted title: {saved}");
    assert_eq!(
        profiles["Wipeout Pulse"]["music_source"].as_str(),
        Some("ps2")
    );
}

/// 2048's own `OptionsAudio` toggles are the music order setting: a pick on them is saved the
/// tick it moves, and a later boot's toggles start on it (a Left on a screen that did not would
/// be no change, leaving `random` saved).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_audio_toggles_set_the_music_order() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let to_audio = "until frontend=\"Boot Intro Movie\" within 600; press start; \
                    until frontend=TitleScreen within 600; press start; \
                    until frontend=GameModeChoice within 600; ticks 60; press triangle; ticks 60; press right right right; ticks 10; \
                    press cross; ticks 60; press circle; ticks 30; press right; press cross; \
                    ticks 60; expect frontend=OptionsAudio; press down; press down";
    let saved_order = |run: &super::Run| {
        let saved = std::fs::read_to_string(run.profile.join("config/oag/settings.toml"))
            .expect("the run saved its settings");
        let saved: toml::Table = saved.parse().unwrap();
        saved["audio"]["music_order"].as_str().map(str::to_string)
    };
    let run = super::drive_run(
        &source,
        "vita-music-order",
        &format!("{to_audio}; press right; ticks 30"),
        None,
        &[],
        &[],
        false,
    );
    assert!(run.output.status.success(), "{}", run.stderr());
    assert_eq!(saved_order(&run).as_deref(), Some("random"));
    let again = super::drive_again(
        run,
        &source,
        &format!("{to_audio}; press left; ticks 30"),
        &[],
    );
    assert!(again.output.status.success(), "{}", again.stderr());
    assert_eq!(saved_order(&again).as_deref(), Some("sequential"));
}

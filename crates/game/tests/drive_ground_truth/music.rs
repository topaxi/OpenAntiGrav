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

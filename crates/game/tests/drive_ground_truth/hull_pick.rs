//! Pulse's hull files on Ship Select: the skin cycler holds the skins and then the hulls the team
//! authors and the profile has opened, and the picked hull is the one raced and recorded
//! (`docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`, "The hulls on the livery row").

use std::path::Path;

/// From boot to Ship Select with Qirex under the cursor and its craft drawn.
const WALK: &str = "boot; select racebox; press cross; until page=race; select launch_race; \
    press cross; until screen=picker within 600; press cross; until screen.id=ship-select; \
    select Qirex; until screen.preview=Qirex within 3600; ticks 30";

/// Confirm, fly a while, then leave from the pause menu, which writes the recording.
const RACE_AND_LEAVE: &str = "press cross; until stage=race within 6000; ticks 600; press start; \
    ticks 60; select pause_quit; press cross; ticks 60; press left; ticks 5; press cross; \
    ticks 60; until stage=menu within 600";

/// A run over a profile with every unlock open or shut.
fn run(image: &Path, tag: &str, unlock_all: bool, script: &str) -> super::Run {
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("the profile");
    std::fs::write(
        config.join("settings.toml"),
        format!("[dev]\nunlock_everything = {unlock_all}\n"),
    )
    .expect("the settings");
    let none = scratch.join("no-mods");
    std::fs::create_dir_all(&none).expect("no mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        image,
        script,
        None,
        &[("OAG_MODS", mods.as_str())],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

fn image(name: &str) -> Option<std::path::PathBuf> {
    oag_testdata::image(name)
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_fresh_profile_has_one_livery_and_an_open_one_five() {
    let Some(image) = image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    run(
        &image,
        "hull-locked",
        false,
        &format!("{WALK}; expect screen.liveries=1"),
    );
    run(
        &image,
        "hull-open",
        true,
        &format!("{WALK}; expect screen.liveries=5"),
    );
}

/// Left of `Classic` wraps to `Zone`, two to the left is `Concept`: the pick is what the race
/// loads, what a restart opens on, and what the recording flies.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_hull_picked_on_ship_select_is_raced_and_recorded() {
    let Some(image) = image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    for (tag, steps, stem) in [
        ("zone", "press left; ticks 30", "zone01"),
        (
            "concept",
            "press left; ticks 30; press left; ticks 30",
            "extra",
        ),
    ] {
        let first = run(
            &image,
            &format!("hull-{tag}"),
            true,
            &format!("{WALK}; {steps}; {RACE_AND_LEAVE}"),
        );
        let stored = std::fs::read_to_string(first.profile.join("config/oag/settings.toml"))
            .expect("the confirm wrote no settings file");
        assert!(
            stored.contains(&format!("variant = \"{stem}\"")),
            "{stored}"
        );
        let raced = first
            .states
            .iter()
            .any(|state| super::text(state, &["race", "variant"]) == Some(stem));
        assert!(raced, "the race did not load {stem}");

        let recorded = std::fs::read_dir(first.profile.join("data/oag/replays/auto"))
            .expect("the race was recorded")
            .map(|entry| entry.expect("an entry").path())
            .max()
            .expect("a recording");
        let header =
            String::from_utf8_lossy(&std::fs::read(&recorded).expect("the recording")).into_owned();
        assert!(
            header.contains(&format!("hull_variant = \"{stem}\"")),
            "the recording's header names no {stem}"
        );
        let watched = super::drive_in(
            first.profile,
            "state-watched.jsonl",
            &image,
            "until replay=playing within 4000; until replay=ended within 8000",
            None,
            &[(
                "RUST_LOG",
                "oag_game=debug,oag_raceplay=debug,oag_livery=debug",
            )],
            &["--replay-png", recorded.to_str().expect("a path")],
            &["--no-audio", "--no-effects", "--no-intro"],
            false,
        );
        assert!(
            watched.output.status.success(),
            "{}",
            watched.why_not_success()
        );
        let hull = format!(r"Data\Ships\Qirex\{stem}.vex:");
        assert!(
            watched.stderr().contains(&hull),
            "the playback did not load {hull}"
        );
        let plume = format!(r"Data\Ships\Qirex\{stem}boost.vex:");
        assert!(
            watched.stderr().contains(&plume),
            "the playback did not load {plume}"
        );
        // The loader names a file it could not read too.
        for name in [&hull, &plume] {
            let missing = format!("{name} not in the archive set");
            assert!(!watched.stderr().contains(&missing), "{missing}");
        }
    }
}

/// PS2 Pulse authors `Zone` and no `Concept`, so its row has four entries, `extra.vex` or not.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2_row_holds_no_concept() {
    let Some(image) = image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    run(
        &image,
        "hull-ps2",
        true,
        &format!("{WALK}; expect screen.liveries=4"),
    );
}

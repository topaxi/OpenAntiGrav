//! An offline Zone Battle from 2048's race box ends on the `Results` page of the touch pages,
//! and the pad's confirm reaches it before it can leave the race
//! (`docs/ui/endrace-2048.md`, "The Results table").

use super::{destroyed_race::vita, drive_with, text};

#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_2048_zone_battle_shows_its_board_before_it_can_be_left() {
    let Some(image) = vita() else { return };
    // The nearest target the game races to: 2048's race box has no row for it.
    let scratch = oag_testdata::scratch::dir("drive-zone-battle-2048-profile");
    let config = scratch.join("config");
    std::fs::create_dir_all(config.join("oag")).expect("a profile");
    std::fs::write(
        config.join("oag/settings.toml"),
        "[race]\nzone_target = \"15\"\n",
    )
    .expect("a settings file");
    let run = drive_with(
        &image,
        "zone-battle-2048-end",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 60; \
         press right; ticks 20; press right; ticks 20; press right; ticks 20; press right; \
         ticks 20; press cross; until page=race within 600; \
         set race.mode=zone_battle; set race.track=Moa_Therma; \
         set race.team=Triakis; ticks 5; \
         select launch_race; press cross; until stage=race within 6000; \
         until endrace_page=summary within 40000; ticks 90; \
         press cross; ticks 10; expect stage=race endrace_page=results; draw; \
         press cross; until stage=menu within 600",
        None,
        &[("XDG_CONFIG_HOME", config.to_str().expect("a path"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        run.states.iter().any(|state| {
            text(state, &["race", "mode"]) == Some("zone_battle")
                && text(state, &["endrace_page"]) == Some("results")
        }),
        "the board was never up"
    );
}

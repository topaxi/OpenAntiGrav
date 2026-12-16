//! A Zone race launched from 2048's race box flies what a native Zone event flies in the original:
//! the picked craft's own hull and wreck in its `Textures_4` paint
//! (`docs/ghidra/functions/vita-2048-eu-v104/zone-craft.md`, "A native event").

use super::{destroyed_race::vita, drive_with, text};

#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_race_box_zone_race_flies_the_craft_picked_in_its_zone_paint() {
    let Some(image) = vita() else { return };
    let run = drive_with(
        &image,
        "race-box-zone-2048",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 60; \
         press right; ticks 20; press right; ticks 20; press right; ticks 20; press right; \
         ticks 20; press cross; until page=race within 600; \
         set race.mode=zone; set race.team=Qirex2048\\3; set race.track=altima; ticks 5; \
         select launch_race; press cross; until stage=race within 6000; ticks 30",
        None,
        &[("RUST_LOG", "oag_livery=debug,oag_raceplay=debug")],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_eq!(text(run.last(), &["race", "mode"]), Some("zone"));
    let log = run.stderr().to_lowercase();
    for line in [
        r"qirex2048\3: zone livery textures_4 replaces textures_1",
        r"ships\qirex2048\3\ship.vex: ",
        r"ships\qirex2048\3\shipwreck.vex: ",
    ] {
        assert!(log.contains(line), "{line}");
    }
    assert!(!log.contains(r"hdships\zone\"), "the shared hull's files");
}

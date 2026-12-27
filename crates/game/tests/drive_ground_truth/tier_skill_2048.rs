//! A 2048 downloadable tier cell launched off its campaign map gives its opponents the skill the
//! cell authors, on its circuit's own `stats.xml` curve (`docs/gameplay/ai.md`, the campaign skill
//! section). No campaign screen is opened on the way, so the stats are the race load's own.

use super::{destroyed_race::vita, drive_with, text};

#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_tier_cell_off_the_map_takes_its_circuits_skill() {
    let Some(image) = vita() else { return };
    let run = drive_with(
        &image,
        "tier-skill-2048",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press start; \
         until frontend=GameModeChoice within 600; ticks 60; press right; press cross; ticks 120; \
         press cross; ticks 60; press cross; until stage=race within 6000; ticks 5",
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    // The HD campaign's first cell, a Vineta K VENOM single race at Easy. Its curve there
    // resolves 0.0, against the 2.0 a race with no resolved skill flies.
    assert!(
        text(run.last(), &["race", "track"]).is_some_and(|track| track.contains(r"\Vineta_K\")),
        "{:?}",
        run.last()
    );
    assert_eq!(text(run.last(), &["campaign_skill"]), Some("0.000"));
}

//! The TEAM row of 2048's LAN HOST GAME page (`docs/gameplay/cross-play.md`, "Which craft a
//! room offers").

use super::{destroyed_race::vita, drive_with};

/// With both packs, an HD circuit's room can be raced in HD's craft, so an HD player can join
/// it, and a 2048 circuit's room offers 2048's own alone.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_2048_host_may_fly_an_hd_craft_on_an_hd_circuit_and_only_there() {
    let Some(image) = vita() else { return };
    let run = drive_with(
        &image,
        "room-craft-2048",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 60; \
         press right; ticks 20; press right; ticks 20; press right; ticks 20; \
         press cross; until page=multiplayer within 600; ticks 20; \
         select multiplayer_lan; press cross; ticks 40; \
         select lan_host; press cross; until page=race within 600; ticks 20; \
         set race.mode=single_race; set race.track=square; ticks 5; \
         set race.track=Moa_Therma; ticks 5; set race.team=Triakis; ticks 5",
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let mut offered = std::collections::BTreeMap::new();
    for state in &run.states {
        let rows = state["screen"]["rows"].as_array().into_iter().flatten();
        let mut track = None;
        let mut teams = None;
        for row in rows {
            match row["setting"].as_str() {
                Some("race.track") => track = row["value"].as_str(),
                Some("race.team") => teams = row["values"].as_array().map(Vec::len),
                _ => {}
            }
        }
        if let (Some(track), Some(teams)) = (track, teams) {
            offered.insert(track.to_string(), teams);
        }
    }
    assert_eq!(offered.get("square"), Some(&5), "{offered:?}");
    assert_eq!(offered.get("Moa_Therma"), Some(&17), "{offered:?}");
}

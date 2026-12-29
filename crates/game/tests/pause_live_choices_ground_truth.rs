//! SIDESHIFT, PILOT ASSIST and CAMERA VIEW changed on the pause menus' own pages reach the
//! race they resume (`docs/ui/pause-menu.md`, "Rows that take effect as the race goes on").
//!
//! **`#[ignore]`d and never run in CI.** It needs a disc image.

use serde_json::Value;

use super::photo_mode_ground_truth::{drive_binary, pulse};

fn last<'a>(states: &'a [Value], key: &str) -> Option<&'a Value> {
    states
        .iter()
        .rev()
        .filter(|state| state["stage"] == "race")
        .find_map(|state| state.get(key))
}

/// The race's `(control_scheme, pilot_assist, camera_view)` after a pause that ran `pages`
/// and went on, and how many events its recording holds.
fn resumed_after(tag: &str, pages: &str) -> (String, String, String, u64) {
    let image = pulse().expect("OAG_REQUIRE_GAME_DATA unset and no Pulse image");
    let script = format!(
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker; press cross; until screen.id=ship-select; press cross; \
         until stage=race within 4000; ticks 400; press start; until stage=menu; ticks 5; \
         select pause_options; press cross; until page=options; {pages} \
         press circle; until page=pause; select pause_resume; press cross; until stage=race; \
         ticks 60"
    );
    let shots = oag_testdata::scratch::dir("pause-live-shots");
    let run = drive_binary(
        env!("CARGO_BIN_EXE_oag-game"),
        &image,
        &format!("pause-live-{tag}"),
        &script,
        &shots,
        &[],
    );
    assert!(run.status.success(), "{tag}: {}", run.stderr);
    let text = |key| {
        last(&run.states, key)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{tag}: no {key} on the race"))
            .to_string()
    };
    (
        text("control_scheme"),
        text("pilot_assist"),
        text("camera_view"),
        last(&run.states, "recorded_events")
            .and_then(Value::as_u64)
            .expect("a recorded race"),
    )
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn rows_changed_in_a_pause_reach_the_race_it_resumes() {
    if pulse().is_none() {
        return;
    }
    let untouched = resumed_after(
        "untouched",
        "select controls; press cross; until page=controls; press circle; until page=options; ",
    );
    assert_eq!(
        untouched,
        (
            "veteran".to_string(),
            "off".to_string(),
            "close".to_string(),
            0
        ),
        "a pause that changed nothing changes and records nothing"
    );
    let changed = resumed_after(
        "changed",
        "select display; press cross; until page=display; select camera; press cross; \
         until page=camera; set graphics.camera_view=internal; press circle; until page=display; \
         press circle; until page=options; select controls; press cross; until page=controls; \
         set controls.scheme=novice; set controls.pilot_assist=extreme; press circle; \
         until page=options; ",
    );
    assert_eq!(
        (changed.0.as_str(), changed.1.as_str(), changed.2.as_str()),
        ("novice", "extreme", "internal")
    );
    assert_eq!(changed.3, 2, "the scheme and the assist are both recorded");
}

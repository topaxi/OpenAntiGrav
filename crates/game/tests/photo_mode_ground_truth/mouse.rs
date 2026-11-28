//! The mouse in photo mode against a real race: drags look and pan with the cursor
//! hidden, the wheel dollies and its modifiers zoom and roll, a click answers the
//! footer hints and the EFFECTS rows. Split out of `photo_mode_ground_truth`,
//! whose helpers and test group it shares.

use super::*;

/// One `key=value` of a state's `photo_fx` line, at `index` of the log.
fn fx_at(states: &[serde_json::Value], index: usize, key: &str) -> Option<String> {
    fx_field(states.get(index)?.get("photo_fx")?.as_str()?, key).map(str::to_string)
}

/// The `free` pose's three parts: the eye and the `yaw,pitch,roll`.
fn free_parts(free: &str) -> Option<(&str, &str)> {
    free.split_once('/')
}

/// The states whose `cursor` reads `hidden`, as runs of consecutive indexes.
fn hidden_runs(states: &[serde_json::Value]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (index, state) in states.iter().enumerate() {
        if state.get("cursor").and_then(|c| c.as_str()) == Some("hidden") {
            start.get_or_insert(index);
        } else if let Some(from) = start.take() {
            runs.push((from, index - 1));
        }
    }
    if let Some(from) = start {
        runs.push((from, states.len() - 1));
    }
    runs
}

/// The mouse in photo mode: a drag looks with the cursor hidden and locked,
/// the middle button pans, the wheel dollies and its modifiers zoom and
/// roll, a click on a footer hint presses it, and a click on an EFFECTS row
/// toggles it while a drag on a numeric row turns it. Needs a disc image.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mouse_looks_pans_dollies_zooms_rolls_and_answers_the_panel() {
    let Some(image) = pulse() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("photo-mouse-shots");
    let open = "escape; until stage=menu; select photo_mode; press cross; \
                until photo=free within 200; ticks 10; ";
    let camera = drive(
        &image,
        "mouse-camera",
        &format!(
            "{TO_THE_RACE}{open}\
             wheel 3; ticks 5; wheel ctrl 3; ticks 5; wheel shift 3; ticks 5; \
             mouse 640 360; mbutton left down; mouse-rel 60 30; \
             until cursor=hidden within 50; screenshot SHOTS/look-drag.png; \
             ticks 3; mouse-rel 80 40; mbutton left up; \
             until cursor=shown within 50; screenshot SHOTS/look-after.png; ticks 5; \
             mouse 640 360; mbutton middle down; mouse-rel 60 -20; mouse-rel 60 -20; \
             mbutton middle up; until cursor=shown within 50; ticks 5; \
             click hint square; ticks 5; click right; until photo=none within 50"
        ),
        &shots,
    );
    assert!(camera.status.success(), "{}", camera.stderr);
    let states = &camera.states;

    // The wheel ran first, before any drag: among the photo_fx states ahead
    // of the first hidden cursor, a dolly moved the eye without the field of
    // view, the Ctrl detents moved the field of view, and the Shift detents
    // the tilt.
    let first_hidden = states
        .iter()
        .position(|s| s.get("cursor").and_then(|c| c.as_str()) == Some("hidden"))
        .expect("a drag hid the cursor");
    let mut eye_only = false;
    let mut fov_moved = false;
    let mut tilt_moved = false;
    let mut last: Option<(String, String, String, String)> = None;
    for index in 0..first_hidden {
        let read = |key: &str| fx_at(states, index, key).unwrap_or_default();
        let now = (
            free_parts(&read("free"))
                .map(|(eye, _)| eye.to_string())
                .unwrap_or_default(),
            read("fov"),
            read("tilt"),
            free_parts(&read("free"))
                .map(|(_, ypr)| ypr.to_string())
                .unwrap_or_default(),
        );
        // Before the mode opens `photo_fx` is absent: not a change.
        if now.1.is_empty() {
            continue;
        }
        if let Some(before) = &last {
            if now.0 != before.0 && now.1 == before.1 && now.3 == before.3 {
                eye_only = true;
            }
            if now.1 != before.1 {
                fov_moved = true;
            }
            if now.2 != before.2 || {
                // The roll rides the free pose's third number as well.
                let roll = |ypr: &str| ypr.rsplit(',').next().unwrap_or("").to_string();
                roll(&now.3) != roll(&before.3)
            } {
                tilt_moved = true;
            }
        }
        last = Some(now);
    }
    assert!(
        eye_only,
        "the plain wheel never dollied: {:?}",
        &states[..first_hidden]
    );
    assert!(fov_moved, "Ctrl + wheel never zoomed");
    assert!(tilt_moved, "Shift + wheel never rolled");

    // Two drags hid the cursor and a release showed it again, each time
    // where the press was.
    let runs = hidden_runs(states);
    assert!(
        runs.len() >= 2,
        "expected a look drag and a pan drag: {runs:?}"
    );
    for (from, to) in &runs[..2] {
        assert!(
            states[*to + 1..]
                .iter()
                .any(|s| s.get("cursor").and_then(|c| c.as_str()) == Some("shown")),
            "the cursor never came back after the drag at {from}..{to}"
        );
    }

    // The look drag turned the lens; the pan drag slid the eye and left the
    // lens alone.
    let look_yaw = |index: usize| {
        free_parts(&fx_at(states, index, "free").unwrap_or_default())
            .map(|(_, ypr)| ypr.split(',').next().unwrap_or("").to_string())
    };
    let (look_from, _) = runs[0];
    let before_look = look_yaw(look_from.saturating_sub(1));
    let during_look = look_yaw(look_from);
    assert!(
        during_look.is_some() && during_look != before_look,
        "the left drag never turned the lens: {before_look:?} -> {during_look:?}"
    );
    let (pan_from, pan_to) = runs[1];
    let ypr = |index: usize| {
        free_parts(&fx_at(states, index, "free").unwrap_or_default())
            .map(|(_, ypr)| ypr.to_string())
    };
    let eye = |index: usize| {
        free_parts(&fx_at(states, index, "free").unwrap_or_default())
            .map(|(eye, _)| eye.to_string())
    };
    assert_eq!(
        ypr(pan_from.saturating_sub(1)),
        ypr(pan_to + 1),
        "the middle drag turned the lens"
    );
    assert_ne!(
        eye(pan_from.saturating_sub(1)),
        eye(pan_to + 1),
        "the middle drag never moved the eye"
    );

    // The click on the HUD hint toggled it, and the right click left.
    let hud: Vec<String> = states
        .iter()
        .filter_map(|s| fx_field(s.get("photo_fx")?.as_str()?, "hud").map(str::to_string))
        .collect();
    assert!(
        hud.iter().any(|h| h == "0") && hud.iter().any(|h| h == "1"),
        "the hint click never toggled the HUD: {hud:?}"
    );
    assert!(
        states
            .last()
            .and_then(|s| s.get("photo"))
            .and_then(|p| p.as_str())
            == Some("none"),
        "the right click never left photo mode"
    );

    // The EFFECTS panel: a drag to the right on Exposure raises it, a click
    // on Depth of Field toggles it, and the drag hid the cursor mid-way.
    let panel = drive(
        &image,
        "mouse-panel",
        &format!(
            "{TO_THE_RACE}{open}\
             press start; ticks 5; \
             fxrow exposure; mbutton left down; mouse-rel 40 0; \
             until cursor=hidden within 50; screenshot SHOTS/effects-drag.png; \
             mouse-rel 80 0; ticks 3; mbutton left up; ticks 5; \
             fxrow depth; click; ticks 5; \
             click right; until photo=none within 50"
        ),
        &shots,
    );
    assert!(panel.status.success(), "{}", panel.stderr);
    let exposure: Vec<i64> = fx_values(&panel, "exposure")
        .iter()
        .filter_map(|v| v.parse().ok())
        .collect();
    assert!(
        exposure.len() > 2 && exposure.last() > exposure.first(),
        "the row drag never raised the exposure: {exposure:?}"
    );
    let dof: Vec<&str> = panel
        .states
        .iter()
        .filter_map(|s| s.get("photo_fx")?.as_str())
        .filter_map(|fx| fx_field(fx, "dof"))
        .collect();
    assert!(
        dof.contains(&"on") && dof.contains(&"off"),
        "the row click never toggled depth of field: {dof:?}"
    );
    assert!(
        !hidden_runs(&panel.states).is_empty(),
        "the row drag never hid the cursor"
    );
}

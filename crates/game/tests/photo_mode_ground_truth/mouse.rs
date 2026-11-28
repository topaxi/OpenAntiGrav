//! The mouse in photo mode against a real race: drags look and pan with the cursor
//! hidden, the wheel dollies and its modifiers zoom and roll, a click answers the
//! footer hints and the EFFECTS rows. A part of `photo_mode_ground_truth`, whose
//! helpers and test group it shares.

use super::*;

/// One `key=value` of a state's `photo_fx` line, at `index` of the log.
fn fx_at(states: &[serde_json::Value], index: usize, key: &str) -> Option<String> {
    fx_field(states.get(index)?.get("photo_fx")?.as_str()?, key).map(str::to_string)
}

/// The `free` pose's three parts: the eye and the `yaw,pitch,roll`.
fn free_parts(free: &str) -> Option<(&str, &str)> {
    free.split_once('/')
}

/// The free lens as one state line reads it.
#[derive(Debug, PartialEq)]
struct Lens {
    eye: String,
    yaw: f32,
    pitch: f32,
    roll: f32,
    fov: f32,
}

/// The free lens at `index` of the log; `None` before the mode has seeded it.
fn lens(states: &[serde_json::Value], index: usize) -> Option<Lens> {
    let free = fx_at(states, index, "free")?;
    let (eye, ypr) = free_parts(&free)?;
    let mut angles = ypr.split(',').map(str::parse::<f32>);
    Some(Lens {
        eye: eye.to_string(),
        yaw: angles.next()?.ok()?,
        pitch: angles.next()?.ok()?,
        roll: angles.next()?.ok()?,
        fov: fx_at(states, index, "fov")?.parse().ok()?,
    })
}

fn cursor(state: &serde_json::Value) -> Option<&str> {
    state.get("cursor").and_then(|c| c.as_str())
}

/// The states whose `cursor` reads `hidden`, as runs of consecutive indexes.
fn hidden_runs(states: &[serde_json::Value]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (index, state) in states.iter().enumerate() {
        if cursor(state) == Some("hidden") {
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
             click middle; ticks 5; click hint square; ticks 5; click right; until photo=none within 50"
        ),
        &shots,
    );
    assert!(camera.status.success(), "{}", camera.stderr);
    let states = &camera.states;

    // The wheel ran first, before any drag: the plain wheel moved the eye and
    // nothing else, the Ctrl detents the field of view and nothing else, the
    // Shift detents the roll and nothing else. Turned toward the player, the
    // field of view widens.
    let first_hidden = states
        .iter()
        .position(|s| cursor(s) == Some("hidden"))
        .expect("a drag hid the cursor");
    let readings: Vec<Lens> = (0..first_hidden).filter_map(|i| lens(states, i)).collect();
    let changes: Vec<(&str, &Lens, &Lens)> = readings
        .windows(2)
        .flat_map(|pair| {
            let (a, b) = (&pair[0], &pair[1]);
            [
                ("eye", a.eye != b.eye),
                ("yaw/pitch", a.yaw != b.yaw || a.pitch != b.pitch),
                ("roll", a.roll != b.roll),
                ("fov", a.fov != b.fov),
            ]
            .into_iter()
            .filter(|(_, changed)| *changed)
            .map(move |(what, _)| (what, a, b))
        })
        .collect();
    let what: Vec<&str> = changes.iter().map(|(what, _, _)| *what).collect();
    assert_eq!(
        what,
        ["eye", "fov", "roll"],
        "wheel, Ctrl + wheel, Shift + wheel: {readings:?}"
    );
    assert!(
        changes[1].2.fov > changes[1].1.fov,
        "Ctrl + wheel toward the player widens: {readings:?}"
    );

    // Two drags hid the cursor and each release showed it again.
    let runs = hidden_runs(states);
    assert_eq!(runs.len(), 2, "a look drag and a pan drag: {runs:?}");
    for (from, to) in &runs {
        assert_eq!(
            cursor(&states[to + 1]),
            Some("shown"),
            "the cursor never came back after the drag at {from}..{to}"
        );
    }

    // The look drag turned the lens right and down, as the pointer went, and
    // moved nothing else; the pan drag slid the eye and left the lens alone.
    let around = |(from, to): (usize, usize)| {
        (
            lens(states, from - 1).expect("a pose before the drag"),
            lens(states, to + 1).expect("a pose after the drag"),
        )
    };
    let (before, after) = around(runs[0]);
    assert!(
        after.yaw > before.yaw && after.pitch < before.pitch,
        "the left drag never turned the lens: {before:?} -> {after:?}"
    );
    assert_eq!(
        (&after.eye, after.roll, after.fov),
        (&before.eye, before.roll, before.fov),
        "the left drag moved more than the look"
    );
    let (before, after) = around(runs[1]);
    assert_eq!(
        (after.yaw, after.pitch, after.roll, after.fov),
        (before.yaw, before.pitch, before.roll, before.fov),
        "the middle drag turned the lens"
    );
    assert_ne!(after.eye, before.eye, "the middle drag never moved the eye");

    // The middle click put the lens back where the mode opened it.
    let opened = readings.first().expect("the opening pose");
    let end = lens(states, states.len() - 1)
        .or_else(|| (0..states.len()).rev().find_map(|i| lens(states, i)))
        .expect("a last pose");
    assert_eq!(&end, opened, "a middle click resets the camera");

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
    let drags = hidden_runs(&panel.states);
    assert_eq!(drags.len(), 1, "the row drag hid the cursor: {drags:?}");
    let (from, to) = drags[0];
    let poses: Vec<Lens> = (from - 1..=to + 1)
        .filter_map(|i| lens(&panel.states, i))
        .collect();
    assert!(
        !poses.is_empty() && poses.windows(2).all(|pair| pair[0] == pair[1]),
        "the row drag turned the camera too: {poses:?}"
    );
}

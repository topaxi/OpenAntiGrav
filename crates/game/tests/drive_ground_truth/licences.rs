//! The LICENCES list and its reader, reached the way a player reaches them: by pad from EXTRAS
//! (Pulse) or OPTIONS (HD), and by pointer.

use serde_json::Value;

use super::{Run, drive_with, hd, pulse, text};

/// Runs `script` with no mods but the built-in ones, so no mod's row moves the menus.
fn without_mods(image: &std::path::Path, tag: &str, script: &str) -> Run {
    let none = oag_testdata::scratch::dir(&format!("drive-{tag}-mods"));
    let mods = none.to_string_lossy().into_owned();
    let run = drive_with(image, tag, script, None, &[("OAG_MODS", &mods)]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

/// The rows the LICENCES page showed, which hold the whole of what this build carries.
fn assert_the_list(run: &Run) {
    let labels: Vec<&str> = (run.states.iter())
        .find(|s| text(s, &["screen", "id"]) == Some("licences"))
        .and_then(|s| s.pointer("/screen/rows"))
        .and_then(Value::as_array)
        .expect("the LICENCES page reported no rows")
        .iter()
        .filter_map(|row| text(row, &["label"]))
        .collect();
    assert_eq!(labels.first(), Some(&"OpenAntiGrav"), "{labels:?}");
    assert!(labels.len() > 150, "{}", labels.len());
    for carried in [
        "wgpu",
        "atrac9dec",
        "PromptFont",
        "Unbounded",
        "Rust std library",
    ] {
        assert!(labels.contains(&carried), "no {carried}: {labels:?}");
    }
}

/// EXTRAS holds the row, the row opens the list, a row of it opens its text, and the pad, a click
/// on a row and a click on BACK each come back to the list.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulse_reaches_the_licences_from_extras_by_pad_and_pointer() {
    let Some(image) = pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "licences-pulse",
        "boot; select extras; press cross; until page=extras; \
         select licences; press cross; until page=licences; \
         press cross; until screen.id=licencetext; \
         press circle; until screen.id=licences; \
         ticks 30; mouse 380 135; click; until screen.id=licencetext; \
         ticks 30; mouse 180 767; click; until screen.id=licences",
    );
    assert_the_list(&run);
}

/// HD has no EXTRAS: the row is under OPTIONS with BENCHMARK.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_reaches_the_licences_from_options() {
    let Some(image) = hd() else {
        return;
    };
    let run = without_mods(
        &image,
        "licences-hd",
        "boot; press right right right; expect focus=options; \
         select licences; press cross; until page=licences; \
         press down; press cross; until screen.id=licencetext; \
         press circle; until screen.id=licences",
    );
    assert_the_list(&run);
}

/// The open text scrolls by the wheel, by a mouse drag and by a finger, and a tap on BACK closes
/// it. `focus` is the first line on screen.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulse_scrolls_a_licence_by_wheel_drag_and_touch() {
    let Some(image) = pulse() else {
        return;
    };
    // Enough detents to be back at the top from wherever a flick coasted to.
    let rewind = "ticks 60; wheel -400; ticks 30; expect focus=0";
    without_mods(
        &image,
        "licences-scroll",
        &format!(
            "boot; select extras; press cross; until page=extras; \
             select licences; press cross; until page=licences; \
             press cross; until screen.id=licencetext; ticks 30; expect focus=0; \
             mouse 720 400; wheel 1; ticks 30; expect focus=3; {rewind}; \
             mouse 720 600; drag 0 -300; ticks 5; expect focus!=0; {rewind}; \
             touch drag 720 600 720 200 20; ticks 5; expect focus!=0; {rewind}; \
             touch tap 180 767; until screen.id=licences"
        ),
    );
}

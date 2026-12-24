//! Tapping through the race box's Ship Select faster than the hulls load
//! (`docs/rendering/frame-thread-cpu.md`, "The ship picker under quick taps").

use std::path::PathBuf;

/// The ticks the old craft may stay up under the new name: the screen's three, and the one on
/// which the change is seen.
const TRAIL: u64 = 4;

/// Omega's Ship Select, tapped three crafts right and two back with no time for a hull to load in
/// between, then left alone. No craft is ever drawn under another's name for longer than
/// [`TRAIL`], one that lands late is not shown at all, and the focused one is drawn in the end.
/// The screens also open before the menus' pipelines are all built.
///
/// Fails on a build that keeps the old hull up while the next is read, on one that shows a read
/// the cursor has already left, and on one whose Track Select waits for the pipelines.
#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn omegas_ship_select_never_draws_another_crafts_hull() {
    let Some(image): Option<PathBuf> = super::omega() else {
        return;
    };
    let run = super::drive_with(
        &image,
        "ship-picker-taps",
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker within 600; press cross; until screen.id=ship-select; \
         until screen.preview!=none within 3600; ticks 60; \
         press right; ticks 6; press right; ticks 6; press right; ticks 6; \
         until screen.preview!=none within 3600; ticks 60; \
         press left; ticks 6; press left; ticks 6; until screen.preview!=none within 3600; ticks 60",
        None,
        &[("RUST_LOG", "oag_game=debug")],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();
    let opened = stderr
        .find("Track opens")
        .unwrap_or_else(|| panic!("Track Select never opened:\n{stderr}"));
    if let Some(built) = stderr.find("menu source: previews built ahead") {
        assert!(
            opened < built,
            "Track Select waited for every preview:\n{stderr}"
        );
    }

    let shown: Vec<(u64, &str, &str)> = run
        .states
        .iter()
        .filter(|state| super::text(state, &["screen", "id"]) == Some("ship-select"))
        .map(|state| {
            (
                state["tick"].as_u64().expect("a tick"),
                super::text(state, &["screen", "focus", "id"]).expect("a focus"),
                super::text(state, &["screen", "preview"]).expect("a preview"),
            )
        })
        .collect();
    // One run of states per focused craft.
    let runs: Vec<&[(u64, &str, &str)]> = shown.chunk_by(|a, b| a.1 == b.1).collect();
    assert_eq!(runs.len(), 6, "five taps: {shown:?}");
    let mut left_empty = 0;
    for (index, states) in runs.iter().enumerate() {
        let (from, focus, _) = states[0];
        let settled = states
            .iter()
            .position(|(_, _, preview)| *preview == focus || *preview == "none");
        let until = match settled {
            Some(at) => states[at].0,
            None => runs.get(index + 1).map_or(u64::MAX, |next| next[0].0),
        };
        assert!(
            until - from <= TRAIL,
            "another craft stayed up under {focus} from tick {from} to {until}: {shown:?}"
        );
        if let Some(at) = settled {
            assert!(
                states[at..]
                    .iter()
                    .all(|(_, _, preview)| *preview == focus || *preview == "none"),
                "another craft appeared under {focus}: {shown:?}"
            );
        }
        left_empty += usize::from(states.iter().any(|(_, _, preview)| *preview == "none"));
    }
    assert!(
        left_empty > 0,
        "no read was ever out, so nothing was tested"
    );
    // The runs the script waited on: the opening, the third tap and the fifth.
    for index in [0, 3, 5] {
        let (_, focus, preview) = *runs[index].last().expect("a state");
        assert_eq!(preview, focus, "the focused craft's hull: {shown:?}");
    }
}

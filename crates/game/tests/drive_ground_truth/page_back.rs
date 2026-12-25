//! Going back a page plays the zoom in reverse (`docs/ui/menus-original.md`, "The transition"),
//! however the player went back: the pad's button, Escape, or the BACK click. The script reads the
//! game's own `screen.zoom`, which is what the draw is handed.

use super::{drive, pulse};

#[test]
#[ignore = "needs pulse-psp-eu.chd under data/images and a GPU adapter"]
fn every_way_back_on_pulse_runs_the_zoom_in_reverse() {
    let Some(image) = pulse() else {
        return;
    };
    let script = "boot; select racebox; press cross; expect screen.zoom=forward; \
                  press circle; expect screen.zoom=back; \
                  press cross; expect screen.zoom=forward; \
                  ticks 40; escape; expect screen.zoom=back; \
                  ticks 40; press cross; ticks 40; click hint circle; expect screen.zoom=back";
    let run = drive(&image, "page-back", script, None);
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

/// A confirm or back pressed while a change runs is dropped, as the original drops it, by pad,
/// Escape and click. Each is pressed again after the change to show it counts then. Cursor
/// movement is not dropped.
#[test]
#[ignore = "needs pulse-psp-eu.chd under data/images and a GPU adapter"]
fn a_press_during_a_page_change_is_dropped() {
    let Some(image) = pulse() else {
        return;
    };
    let script = "boot; select options; ticks 40; press cross; ticks 4; \
                  hold circle 1; expect screen.id=options; escape; expect screen.id=options; \
                  mouse 290 145; click; expect screen.id=options; \
                  hold down 1; expect focus=GRAPHICS; hold up 1; \
                  ticks 40; click; expect screen.id=display; \
                  ticks 40; press circle; ticks 4; hold circle 1; expect screen.id=options; \
                  ticks 40; hold circle 1; expect screen.id=main";
    let run = drive(&image, "page-drop", script, None);
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

/// PS2 draws no page zoom in the original, in either direction.
#[test]
#[ignore = "needs pulse-ps2-eu.chd under data/images and a GPU adapter"]
fn pulse_ps2_changes_pages_without_a_zoom() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    let script = "boot; select racebox; press cross; expect screen.zoom=none; \
                  press triangle; expect screen.zoom=none";
    let run = drive(&image, "page-back-ps2", script, None);
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

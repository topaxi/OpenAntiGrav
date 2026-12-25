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

//! The overlay in a packed 3D output (`docs/rendering/stereo.md`, "Outputs"): each half carries
//! the panels in its own corners and the pointer under the mouse, both squeezed like the picture.

use oag_texture::replacer::Image;

use super::drive_with;
use super::stereo::shot;

/// How far a corner or a pointer's tip may sit from where it is expected, in pixels: the arrow's
/// art has a margin before its tip.
const SLACK: usize = 8;

/// The size a drive's window has.
const WINDOW: (u32, u32) = (1440, 816);

/// The pointer's place in a half, from its top left corner.
const POINTER: (usize, usize) = (60, 90);

/// Whether any pixel of the square `SLACK` across at `(x, y)` differs between the two pictures.
fn drawn_at(before: &Image, after: &Image, (x, y): (usize, usize)) -> bool {
    let width = before.width as usize;
    (y..y + SLACK).any(|row| {
        let at = (row * width + x) * 4;
        before.rgba[at..at + SLACK * 4] != after.rgba[at..at + SLACK * 4]
    })
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_overlay_fills_each_half_of_a_packed_picture() {
    let Some(image) = super::pulse() else { return };
    let dir = oag_testdata::scratch::dir("drive-stereo-overlay");
    let mods = dir.join("no-mods");
    let mods = mods.to_str().expect("a path");
    for mode in ["side-by-side", "top-bottom", "frame-packed"] {
        let at = |name: &str| dir.join(format!("{mode}-{name}.png"));
        let layout: oag_display::stereo::Layout = mode.parse().expect("a layout");
        let slots = layout.slots(WINDOW).expect("packed");
        let [(first_x, first_y, ..), _] = slots;
        let mouse = (first_x as usize + POINTER.0, first_y as usize + POINTER.1);
        // A paused race holds still, so a change between two shots is the overlay's.
        let script = format!(
            "boot; ticks 30; select racebox; press cross; until page=race; select launch_race; \
             press cross; until screen=picker within 600; press cross; until screen.id=ship-select; \
             press cross; until stage=race within 6000; until sim_tick=200 within 6000; escape; ticks 90; screenshot {}; \
             config graphics.perf_overlay=dev; ticks 90; screenshot {}; \
             config graphics.perf_overlay=off; ticks 5; screenshot {}; \
             mouse {} {}; ticks 2; screenshot {}; quit",
            at("plain").display(),
            at("panels").display(),
            at("again").display(),
            mouse.0,
            mouse.1,
            at("pointer").display(),
        );
        let run = drive_with(
            &image,
            &format!("overlay-{mode}"),
            &script,
            None,
            &[("OAG_STEREO", mode), ("OAG_MODS", mods)],
        );
        assert!(
            run.output.status.success(),
            "{mode}: {}",
            run.why_not_success()
        );
        let [plain, panels, again, pointer] =
            ["plain", "panels", "again", "pointer"].map(|name| shot(&at(name)));
        assert_eq!((plain.width, plain.height), WINDOW, "{mode}");
        for (eye, (x, y, width, height)) in slots.into_iter().enumerate() {
            let (x, y) = (x as usize, y as usize);
            let (width, height) = (width as usize, height as usize);
            for (corner, at) in [("top left", (x, y)), ("top right", (x + width - SLACK, y))] {
                assert!(
                    !drawn_at(&plain, &again, at),
                    "{mode} eye {eye}: the picture under the {corner} panel moved on its own"
                );
                assert!(
                    drawn_at(&plain, &panels, at),
                    "{mode} eye {eye}: no panel in the {corner} corner of its half"
                );
            }
            // The mouse is in the first half; each half shows the pointer at its own place
            // of it.
            let tip = (x + POINTER.0, y + POINTER.1);
            assert!(
                drawn_at(&again, &pointer, tip),
                "{mode} eye {eye}: no pointer at {tip:?}"
            );
        }
    }
}

//! Stereo 3D on Pulse's screens outside the race, through the window's own draw
//! (`docs/rendering/stereo.md`, "The loading wave").

use super::stereo::{TO_A_RACE_ON_PULSE, shot};
use super::{drive_args, drive_with};
use oag_texture::replacer::Image;

/// Pixels of rows `rows` that differ between a side-by-side picture's two halves.
fn differ(image: &Image, rows: std::ops::Range<usize>) -> usize {
    let (width, half) = (image.width as usize, image.width as usize / 2);
    rows.map(|y| {
        (0..half)
            .filter(|&x| {
                let at = |x: usize| &image.rgba[(y * width + x) * 4..][..4];
                at(x) != at(x + half)
            })
            .count()
    })
    .sum()
}

/// The wave along the bottom of a race's loading screen stands in depth and the text over it
/// stays on the screen; at `3D DEPTH` 0 both eyes show one picture, the same walk included.
#[test]
#[ignore = "needs a disc image under data/images"]
fn the_loading_wave_stands_in_depth_and_its_text_does_not() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-wave");
    let mods = dir.join("no-mods");
    for power in ["100", "0"] {
        let still = dir.join(format!("wave-{power}.png"));
        let script = format!(
            "{TO_A_RACE_ON_PULSE}; until stage=loading; ticks 20; screenshot {}; \
             expect stage=loading",
            still.display()
        );
        let run = drive_with(
            &image,
            "stereo-wave",
            &script,
            None,
            &[
                ("OAG_STEREO", "side-by-side"),
                ("OAG_STEREO_POWER", power),
                ("OAG_MODS", mods.to_str().expect("a path")),
            ],
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let picture = shot(&still);
        let height = picture.height as usize;
        // The wave's baseline is row 220 of 272; everything above row 195 is text.
        let wave = height * 195 / 272;
        assert_eq!(differ(&picture, 0..wave), 0, "the text moved at {power}");
        let moved = differ(&picture, wave..height);
        match power {
            "100" => assert!(moved > 1000, "the wave is flat: {moved} pixels"),
            _ => assert_eq!(moved, 0, "the eyes differ at 3D DEPTH 0"),
        }
    }
}

/// The movie behind Pulse's menus lies behind the screen, with each pressing's own cut, and the
/// text over it does not move; at `3D DEPTH` 0 both eyes show one picture.
#[test]
#[ignore = "needs a disc image under data/images"]
fn the_menu_movie_lies_behind_the_screen_and_its_text_does_not() {
    for name in ["pulse-psp-eu.chd", "pulse-psp-usa.chd", "pulse-ps2-eu.chd"] {
        let Some(image) = oag_testdata::image(name) else {
            continue;
        };
        let dir = oag_testdata::scratch::dir("drive-stereo-movie");
        let mods = dir.join("no-mods");
        for power in ["100", "0"] {
            let still = dir.join(format!("menu-{power}.png"));
            let script = format!("boot; ticks 90; screenshot {}", still.display());
            let run = drive_with(
                &image,
                "stereo-movie",
                &script,
                None,
                &[
                    ("OAG_STEREO", "side-by-side"),
                    ("OAG_STEREO_POWER", power),
                    ("OAG_MODS", mods.to_str().expect("a path")),
                ],
            );
            assert!(run.output.status.success(), "{}", run.why_not_success());
            let picture = shot(&still);
            let moved = differ(&picture, 0..picture.height as usize);
            if power == "0" {
                assert_eq!(moved, 0, "{name}: the eyes differ at 3D DEPTH 0");
                continue;
            }
            assert!(moved > 10_000, "{name}: the movie is flat: {moved} pixels");
            let (lit, still_lit) = text_pixels(&picture);
            assert!(lit > 200, "{name}: no text to check, {lit} pixels");
            assert!(
                still_lit * 100 >= lit * 99,
                "{name}: the text moved: {still_lit} of {lit} pixels stayed"
            );
        }
    }
}

/// The movie behind `PRESS START` lies behind the screen like the menus', the logo and the text
/// over it stay on it, and the intro stays flat; at `3D DEPTH` 0 both eyes show one picture.
#[test]
#[ignore = "needs a disc image under data/images"]
fn the_press_start_movie_lies_behind_the_screen_and_the_intro_does_not() {
    for name in ["pulse-psp-eu.chd", "pulse-ps2-eu.chd"] {
        let Some(image) = oag_testdata::image(name) else {
            continue;
        };
        let dir = oag_testdata::scratch::dir("drive-stereo-press-start");
        let mods = dir.join("no-mods");
        for power in ["100", "0"] {
            let intro = dir.join(format!("intro-{power}.png"));
            let press = dir.join(format!("press-{power}.png"));
            let script = format!(
                "until stage=frontend within 9000; ticks 300; screenshot {}; press start; \
                 ticks 60; press cross; ticks 240; expect stage=frontend; screenshot {}",
                intro.display(),
                press.display()
            );
            let run = drive_with(
                &image,
                "stereo-press-start",
                &script,
                None,
                &[
                    ("OAG_STEREO", "side-by-side"),
                    ("OAG_STEREO_POWER", power),
                    ("OAG_MODS", mods.to_str().expect("a path")),
                ],
            );
            assert!(run.output.status.success(), "{}", run.why_not_success());
            let intro = shot(&intro);
            assert_eq!(
                differ(&intro, 0..intro.height as usize),
                0,
                "{name}: the intro is at depth at {power}"
            );
            let picture = shot(&press);
            let moved = differ(&picture, 0..picture.height as usize);
            if power == "0" {
                assert_eq!(moved, 0, "{name}: the eyes differ at 3D DEPTH 0");
                continue;
            }
            assert!(moved > 1000, "{name}: the movie is flat: {moved} pixels");
            // The logo's near-white letters run across most of the half.
            let (lit, still_lit) = lit_pixels(&picture, picture.width as usize / 2);
            assert!(lit > 5000, "{name}: no logo to check, {lit} pixels");
            assert!(
                still_lit * 100 >= lit * 99,
                "{name}: the logo moved: {still_lit} of {lit} pixels stayed"
            );
        }
    }
}

/// The near-white pixels of the left half's menu column, and how many of them the right half
/// draws byte equal: opaque text, over the darkest part of the movie.
fn text_pixels(image: &Image) -> (usize, usize) {
    lit_pixels(image, image.width as usize / 6)
}

/// The near-white pixels of the leftmost `columns` of the left half, and how many of them the
/// right half draws byte equal.
fn lit_pixels(image: &Image, columns: usize) -> (usize, usize) {
    let (width, half) = (image.width as usize, image.width as usize / 2);
    let at = |x: usize, y: usize| &image.rgba[(y * width + x) * 4..][..4];
    let mut counts = (0, 0);
    for y in 0..image.height as usize {
        for x in 0..columns {
            if at(x, y)[..3].iter().all(|&c| c >= 240) {
                counts.0 += 1;
                counts.1 += usize::from(at(x, y) == at(x + half, y));
            }
        }
    }
    counts
}

/// A menu page change moves through depth: with no movie behind, the two eyes differ only
/// while the pages are moving.
#[test]
#[ignore = "needs a disc image under data/images"]
fn a_menu_page_change_moves_through_depth_and_the_page_at_rest_does_not() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-change");
    let mods = dir.join("no-mods");
    for (ticks, moving) in [(20, true), (90, false)] {
        let still = dir.join(format!("change-{ticks}.png"));
        let script = format!(
            "boot; ticks 90; select racebox; press cross; ticks {ticks}; screenshot {}",
            still.display()
        );
        let run = drive_args(
            &image,
            "stereo-change",
            &script,
            None,
            &[
                ("OAG_STEREO", "side-by-side"),
                ("OAG_MODS", mods.to_str().expect("a path")),
            ],
            &["--no-video"],
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let picture = shot(&still);
        let moved = differ(&picture, 0..picture.height as usize);
        if moving {
            assert!(moved > 1000, "the page changes flat: {moved} pixels");
        } else {
            assert_eq!(moved, 0, "a page at rest stands off the screen");
        }
    }
}

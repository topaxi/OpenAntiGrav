//! Stereo 3D on Pulse's screens outside the race, through the window's own draw
//! (`docs/rendering/stereo.md`, "The loading wave").

use super::drive_with;
use super::stereo::{TO_A_RACE_ON_PULSE, shot};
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

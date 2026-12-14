//! Wipeout HD's and 2048's LeachBeam strips are drawn from the craft's anchor trail, on a real
//! disc.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game hd_leach_strip_ground_truth:: --run-ignored all
//! ```
//!
//! Talon's Junction with rivals, a locked beam on slot 1 from tick 276, seen from
//! the side at tick 330 (`docs/ghidra/functions/ps3-hdfury-eu/leach-beam-strips.md`,
//! "hd-leach-draw"). The strip is a bright glow ribbon from the player's hull toward
//! the rival: 9,332 near-white pixels in the box its near end crosses against 46 with
//! no beam. Dropping the strip, its textures or its anchor trail empties the box.
//!
//! 2048's strip is thin from the chase camera, so its case counts changed pixels: about a
//! thousand with its program's alpha gain, none under HD's depth fade
//! (`docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md`).

use std::path::Path;

const SIZE: (usize, usize) = (960, 544);

/// The smallest channel of every pixel of a screenshot.
fn floor_of(png: &[u8]) -> Vec<u8> {
    let image = oag_texture::replacer::decode_png(png).expect("the screenshot is a PNG");
    assert_eq!(
        (image.width as usize, image.height as usize),
        (SIZE.0, SIZE.1),
        "the frame's size"
    );
    image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0].min(p[1]).min(p[2]))
        .collect()
}

fn frame_of(image: &Path, scratch: &Path, locked: bool) -> Vec<u8> {
    let pose = "--camera-pose=-112,-47,-162,0.89,-0.07,-0.45,0,1,0";
    floor_of(&capture(image, scratch, locked, Some(pose)))
}

/// The screenshot at tick 330, with rivals, from the chase camera or from `pose`.
fn capture(image: &Path, scratch: &Path, locked: bool, pose: Option<&str>) -> Vec<u8> {
    let out = scratch.join("frame.png");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(image)
        .args([
            "--race",
            "--opponents",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--size",
            "960x544",
        ])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--ticks", "330"])
        .args(pose)
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"));
    if locked {
        command.args(["--force-leach-lock", "276:1"]);
    }
    assert!(command.status().expect("running oag-game").success());
    std::fs::read(&out).expect("the frame")
}

/// Near-white pixels in the box the strip's near end crosses.
fn white(frame: &[u8]) -> usize {
    (250..420)
        .flat_map(|y| (0..450).map(move |x| (x, y)))
        .filter(|&(x, y)| frame[y * SIZE.0 + x] > 200)
        .count()
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn the_leach_strip_is_drawn_from_the_players_hull_toward_the_rival() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("hd-leach-strip");
    let locked = frame_of(&image, &scratch, true);
    let control = frame_of(&image, &scratch, false);
    std::fs::remove_dir_all(&scratch).ok();

    let (with, without) = (white(&locked), white(&control));
    println!("near-white pixels in the strip's box: {with} with a beam, {without} without");
    assert!(without < 400, "the control's box is not road any more");
    assert!(with > without + 3000, "the strip is not drawn");
}

/// Pixels whose channels together differ by more than this count as changed.
const CHANGED: u32 = 60;

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/ and a GPU adapter"]
fn the_2048_leach_strip_is_bright_enough_to_see() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("2048-leach-strip");
    let [locked, control] = [true, false].map(|locked| {
        let png = capture(&source, &scratch, locked, None);
        oag_texture::replacer::decode_png(&png)
            .expect("the screenshot is a PNG")
            .rgba
    });

    let changed = locked
        .as_chunks::<4>()
        .0
        .iter()
        .zip(control.as_chunks::<4>().0)
        .filter(|(a, b)| (0..3).map(|i| u32::from(a[i].abs_diff(b[i]))).sum::<u32>() > CHANGED)
        .count();
    println!("pixels the 2048 strip changes: {changed}");
    assert!(changed > 500, "the strip is not drawn, or too faint to see");
}

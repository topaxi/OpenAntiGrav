//! Wipeout HD's Plasma ball draws a dark core inside a bright rim, and its head effect covers
//! it in white, on a real disc.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game hd_plasma_ball_ground_truth:: --run-ignored all
//! ```
//!
//! # What only a frame can say here
//!
//! `HD_plasma_ball`'s program paints `1000 rim^5` times a texture tap, where
//! `rim = 1 - N.V`: dark face-on, blown out at the silhouette
//! (`docs/rendering/hd-unlit-programs.md`). The eye in `N.V` is read out of the
//! drawable's own scene block, and a drawable nothing wrote holds `Scene::off`,
//! whose camera is the origin: the rim then came out of the direction to the
//! world's origin and the whole disc painted white. Nothing in the model, the
//! program or the cull was wrong, so only a frame tells the two apart.
//!
//! The original's head effect (`WO_PLASMA_HEAD`) and wind-up (`WO_PLASMA_CHARGING`) draw a
//! white glow over the whole ball (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The head
//! plays at its own size and rides the bolt"), so this test puts files that are
//! no particle system over both in the player's override layer, which plays neither, and looks
//! at the ball alone.

use std::path::Path;

const SIZE: (usize, usize) = (960, 544);

/// Every pixel of a screenshot, as `[r, g, b]`.
fn rgb_of(png: &[u8]) -> Vec<[u8; 3]> {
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
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

/// An override layer, in `scratch`, under which the head and the wind-up play nothing.
fn bare_ball(scratch: &Path) -> std::path::PathBuf {
    let overrides = scratch.join("overrides");
    let folder = overrides
        .join(oag_source::layers::slug(oag_hd::TITLE))
        .join("data/psys");
    std::fs::create_dir_all(&folder).expect("the override folder");
    for effect in ["wo_plasma_head.pob", "wo_plasma_charging.pob"] {
        std::fs::write(folder.join(effect), "no particle system").expect("the override");
    }
    overrides
}

/// Talon's Junction's grid at tick 112, a Plasma's trigger pressed at tick 100, or
/// nothing fired, with the player's override layer at `overrides`.
fn frame_of(image: &Path, scratch: &Path, overrides: &Path, fire: bool) -> Vec<[u8; 3]> {
    let out = scratch.join("frame.png");
    let script = scratch.join("fire.inputs");
    std::fs::write(&script, "100 none\n2 square\n1000 none\n").expect("the input script");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--size",
            &format!("{}x{}", SIZE.0, SIZE.1),
        ])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--shadows", "off", "--ticks", "112"])
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_OVERRIDES", overrides);
    if fire {
        command
            .args(["--give", "plasma", "--input-script"])
            .arg(&script);
    }
    assert!(command.status().expect("running oag-game").success());
    rgb_of(&std::fs::read(&out).expect("the frame"))
}

/// The bolt on the nose at tick 112: its inner disc, and the box round the whole ball.
/// The ball is the live object's size (`0.5625`) on the hull's `Ship Muzzle` node.
const INNER: (usize, usize, usize, usize) = (470, 266, 490, 286);
const BALL: (usize, usize, usize, usize) = (455, 250, 505, 300);

/// Pixels of `frame` inside `[x0, x1) x [y0, y1)` for which `keep` holds.
fn count(
    frame: &[[u8; 3]],
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    keep: impl Fn(i32, i32, i32) -> bool,
) -> usize {
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| frame[y * SIZE.0 + x]))
        .filter(|&[r, g, b]| keep(i32::from(r), i32::from(g), i32::from(b)))
        .count()
}

/// Between the decoded tap's 247 and a raw one's 684.
const RAW_TAP_WHITE: usize = 400;

fn violet(r: i32, g: i32, b: i32) -> bool {
    r - g > 30 && b - g > 30
}

fn dark(r: i32, g: i32, b: i32) -> bool {
    r.max(g).max(b) < 128
}

fn white(r: i32, g: i32, b: i32) -> bool {
    r > 235 && g > 235 && b > 235
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn the_plasma_ball_has_a_dark_core_that_its_head_covers_in_white() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("hd-plasma-ball");
    let overrides = bare_ball(&scratch);
    let control = frame_of(&image, &scratch, &overrides, false);
    assert_eq!(
        count(&control, BALL, violet) + count(&control, BALL, white),
        0,
        "the control's box holds neither colour: it is the road"
    );
    let bare = frame_of(&image, &scratch, &overrides, true);
    let (core_dark, core_white) = (count(&bare, INNER, dark), count(&bare, INNER, white));
    let ball_white = count(&bare, BALL, white);
    println!(
        "bare: inner disc {core_dark} dark, {core_white} white of 400; box {ball_white} white"
    );
    // 349 dark and none white. A disc shaded with the eye at the world's origin has `rim`
    // near 1 all over: with the weapon scene left unwritten, none is dark and 337 are white.
    assert!(
        core_dark > 250 && core_white < 40,
        "the ball's core is not dark: the eye is read from the origin, or the colour tap raw"
    );
    // The colour tap is decoded on fetch (unit 0 gamma nibble 7,
    // `docs/rendering/hd-unlit-programs.md`, "The weapon units, read live"), which leaves the
    // rim 247 white pixels; read raw it has 684.
    assert!(
        (150..RAW_TAP_WHITE).contains(&ball_white),
        "the ball's rim is missing, or its colour tap is read raw: {ball_white} white"
    );
    // The head at its own size covers the ball: all 400, against 2 to 97 at the charge's
    // fraction of it.
    let covered = frame_of(&image, &scratch, &scratch.join("none"), true);
    let head_white = count(&covered, INNER, white);
    println!("with the head: inner disc {head_white} white");
    assert!(head_white > 350, "the head plays small: {head_white} white");
}

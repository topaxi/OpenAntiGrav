//! Pulse's caustic pass reaches the frame a player sees, on Vostok Reef's PSP circuit (and not on
//! the PS2's), and Pure's on Vineta K (sixteen frames embedded in the circuit's `.vex`, not read off an archive entry).
//!
//! **`#[ignore]`d and never run in CI.** It needs the Pulse and Pure disc images under
//! `data/images/` and a GPU adapter.
//!
//! ```sh
//! just test-data
//! ```
//!
//! # What only the whole game can say here
//!
//! `crates/vex/tests/caustic_pass_ground_truth.rs` proves which batches carry the bit. This
//! proves the rest of the road: the rule on the title, the sixteen frames read off the disc by
//! their `.pct` name, the pass's drawable, its recording after the circuit's solid lists and its
//! frame following the world clock. The camera hangs over the flat floor of the circuit's
//! second hall, 80 units up and looking down at a flagged batch (`nodes track25Shape`...). Three
//! captures:
//!
//! - `graphics.water = off` and `original` at one clock differ: the pass draws.
//! - `original` at two clocks 1/15 s (two frames) apart differ: the frame follows the clock.
//! - `off` at one clock twice is the same picture: nothing else moved.
//!
//! The same three captures over Vineta K's open sea, the `sea` node (`vex_sea`), where `off`
//! holds the sea still instead (`docs/rendering/water.md`, "Pure: the `sea` node").
//!
//! With the eye just under the open sea and nothing between, `original` and `off` show the sky
//! (the original has back-face culling on at the sea) and `enhanced` its own dark underside
//! (`docs/rendering/water.md`, "Pure: from below").
//!
//! Inside Vineta K's glass tunnel two things are read off the frame: the flagged meshes take the
//! navy underwater fog (`docs/rendering/water.md`, "Pure: the underwater fog"), and `enhanced`
//! draws the sheet overhead with its own look from below ("Enhanced: from below").
//!
//! Dropping any link (the title's rule, the loader's frames, the scene's drawable, the
//! recording) makes `original` the same bytes as `off`.

use std::path::{Path, PathBuf};
use std::process::Command;

const VOSTOK: &str = r"Data\Environments\08_Track\track.vex";
const VINETA: &str = r"Data\Environments\01_Vineta_K\track.vex";
/// Over a flagged seabed batch (`polySurfaceShape1557`), below Vineta K's water plane.
const OVER_THE_SEABED: &str = "--camera-pose=-747,-95,330,0,-0.8,0.6,0,0.6,0.8";
/// Over open water, nothing but `sea_1Shape` below, whose section the grid's row names.
const OVER_THE_OPEN_SEA: &str = "--camera-pose=900,80,600,0,-0.8,0.6,0,0.6,0.8";
const OVER_THE_FLOOR: &str = "--camera-pose=-37,80,-640,0,-0.8,0.6,0,0.6,0.8";
/// A quarter unit under the open sea (`y` -49.56) and above the sheet below it, looking 12
/// degrees up.
const JUST_UNDER_THE_SEA: [&str; 1] =
    ["--camera-pose=900,-49.8,600,0.9781,0.2079,0,-0.2079,0.9781,0"];
/// Looking along the tunnel at section 9: the far ceiling fills the top left.
const IN_THE_TUNNEL: [&str; 2] = [
    "--pose=-838.15,-148.47,202.33",
    "--camera-pose=-838.767,-145.109,209.700,0.5537,-0.0500,0.8312,-0.0265,0.9987,-0.0425",
];
/// Looking up from section 12, so Snell's window is overhead and its outside below it.
const UP_IN_THE_TUNNEL: [&str; 2] = [
    "--pose=-443.45,-121.59,448.42",
    "--camera-pose=-398.769,-109.751,441.126,0.4309,0.8890,-0.1549,-0.8302,0.4579,0.3180",
];

/// A settings directory whose `profile` says `water`.
fn config(scratch: &Path, profile: &str, water: &str) -> PathBuf {
    let dir = scratch.join(format!("config-{water}")).join("oag");
    std::fs::create_dir_all(&dir).expect("creating the config directory");
    std::fs::write(
        dir.join("settings.toml"),
        format!("[render_profiles.\"{profile}\"]\nwater = \"{water}\"\n"),
    )
    .expect("writing the settings");
    dir.parent().expect("has a parent").to_path_buf()
}

/// One headless capture of `track` under `pose` on a disc whose settings profile is `profile`.
fn capture(
    disc: (&Path, &str),
    scratch: &Path,
    (track, pose): (&str, &str),
    at: (&str, &str),
) -> Vec<u8> {
    capture_with(disc, scratch, track, &[pose], at)
}

/// [`capture`] with any number of camera arguments.
fn capture_with(
    (image, profile): (&Path, &str),
    scratch: &Path,
    track: &str,
    pose: &[&str],
    (water, clock): (&str, &str),
) -> Vec<u8> {
    std::fs::create_dir_all(scratch).expect("a scratch directory");
    let dlc = if profile == "Wipeout Pulse (PSP)" {
        // Vostok Reef is in the downloadable packs.
        oag_testdata::repo_root().join("data/dlc")
    } else {
        scratch.join("no-dlc")
    };
    let out = scratch.join(format!("caustic-{water}-{clock}.png"));
    let status = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--size",
            "480x272",
        ])
        .args([
            "--render-scale",
            "100",
            "--msaa",
            "off",
            "--motion-blur",
            "off",
        ])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--track", track, "--ticks", "3", "--camera-fov", "70"])
        .args(["--anim-seconds", clock])
        .args(pose)
        .arg("--screenshot")
        .arg(&out)
        .env("OAG_DLC", dlc)
        .env("XDG_CONFIG_HOME", config(scratch, profile, water))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .status()
        .expect("running oag-game");
    assert!(status.success(), "oag-game water={water} clock={clock}");
    oag_texture::png::picture_only(&std::fs::read(&out).expect("reading the screenshot"))
}

#[test]
#[ignore = "needs the Pulse PSP USA disc image in data/images/ and a GPU adapter"]
fn vostok_reefs_floor_draws_its_caustics_on_the_psp_and_they_follow_the_clock() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("caustic");
    let disc = (image.as_path(), "Wipeout Pulse (PSP)");
    check_pass(disc, &scratch, (VOSTOK, OVER_THE_FLOOR));
}

#[test]
#[ignore = "needs the Pulse PS2 EU disc image in data/images/ and a GPU adapter"]
fn the_ps2_draws_no_caustics_over_vostok_reefs_floor() {
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("caustic-ps2");
    let disc = (image.as_path(), "Wipeout Pulse (PS2)");
    let at = (VOSTOK, OVER_THE_FLOOR);
    let off = capture(disc, &scratch, at, ("off", "1.01"));
    let on = capture(disc, &scratch, at, ("original", "1.01"));
    let off_later = capture(disc, &scratch, at, ("off", "1.0767"));
    let later = capture(disc, &scratch, at, ("original", "1.0767"));
    assert_eq!(off, on, "the PS2 draws no caustic pass at {at:?}");
    assert_eq!(off_later, later, "and none two frames on at {at:?}");
}

/// `off` twice is one picture, `original` differs from it, and `original` two frames later differs
/// again.
fn check_pass(disc: (&Path, &str), scratch: &Path, at: (&str, &str)) {
    let off = capture(disc, scratch, at, ("off", "1.01"));
    // Its own directory, so that a mismatch keeps both pictures.
    let off_again = capture(disc, &scratch.join("again"), at, ("off", "1.01"));
    let on = capture(disc, scratch, at, ("original", "1.01"));
    let later = capture(disc, scratch, at, ("original", "1.0767"));
    assert_eq!(off, off_again, "nothing moves between runs at {at:?}");
    assert_ne!(off, on, "original draws what off does not at {at:?}");
    assert_ne!(on, later, "the frame follows the world clock at {at:?}");
}

#[test]
#[ignore = "needs the Pure PSP EU disc image in data/images/ and a GPU adapter"]
fn vineta_ks_seabed_caustics_and_open_sea_draw_and_follow_the_clock() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("caustic-pure");
    let disc = (image.as_path(), "Wipeout Pure (PSP)");
    check_pass(disc, &scratch, (VINETA, OVER_THE_SEABED));
    let scratch = oag_testdata::scratch::dir("open-sea");
    check_pass(disc, &scratch, (VINETA, OVER_THE_OPEN_SEA));
}

#[test]
#[ignore = "needs the Pure PSP EU disc image in data/images/ and a GPU adapter"]
fn vineta_ks_open_sea_is_seen_from_below_only_under_enhanced() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("under-the-sea");
    let disc = (image.as_path(), "Wipeout Pure (PSP)");
    let mut pose = JUST_UNDER_THE_SEA.to_vec();
    pose.push("--no-hud");
    // The band above the horizon: the sky is bright, the top passes mid, the underside dark.
    let overhead = |water| {
        let frame = capture_with(disc, &scratch, VINETA, &pose, (water, "1.01"));
        mean_green(&frame, [230, 138, 240, 30])
    };
    for water in ["original", "off"] {
        let green = overhead(water);
        assert!(
            green > 175.0,
            "{water}: the sea is culled from below: {green}"
        );
    }
    let green = overhead("enhanced");
    assert!(green < 80.0, "enhanced draws its own underside: {green}");
}

#[test]
#[ignore = "needs the Pure PSP EU disc image in data/images/ and a GPU adapter"]
fn vineta_ks_tunnel_takes_the_underwater_fog_and_its_own_underside() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("tunnel");
    let disc = (image.as_path(), "Wipeout Pure (PSP)");
    check_tunnel_fog(disc, &scratch);
    check_underside(disc, &scratch);
}

/// The mean green of `(x, y, width, height)` of a 480x272 screenshot, hidden HUD.
fn mean_green(png: &[u8], [x, y, width, height]: [u32; 4]) -> f32 {
    let image = oag_texture::replacer::decode_png(png).expect("the screenshot decodes");
    assert_eq!((image.width, image.height), (480, 272));
    let mut sum = 0u64;
    for row in y..y + height {
        for column in x..x + width {
            sum += u64::from(image.rgba[((row * image.width + column) * 4 + 1) as usize]);
        }
    }
    sum as f32 / (width * height) as f32
}

/// The far tunnel ceiling is navy (a green of 31 against 135 without the second fog).
fn check_tunnel_fog(disc: (&Path, &str), scratch: &Path) {
    let mut pose = IN_THE_TUNNEL.to_vec();
    pose.push("--no-hud");
    let frame = capture_with(disc, scratch, VINETA, &pose, ("original", "1.01"));
    let green = mean_green(&frame, [10, 10, 120, 50]);
    assert!(
        green < 70.0,
        "the far ceiling takes the underwater fog: {green}"
    );
}

/// The glass overhead carries its own redraw of the caustics (a mean green of 139 against 127
/// without it), sampled at the register's level bias (a mean step of 2.0 between neighbouring
/// pixels against 4.0 with none). Both bounds are chosen between the two measurements.
fn check_glass_caustics(original: &[u8]) {
    let green = mean_green(original, [0, 0, 480, 100]);
    assert!(green > 133.0, "the glass is redrawn with caustics: {green}");
    let step = mean_green_step(original, [0, 0, 120, 120]);
    assert!(step < 3.0, "the frames take the level bias: {step}");
}

/// The mean difference in green between horizontal neighbours of `(x, y, width, height)`.
fn mean_green_step(png: &[u8], [x, y, width, height]: [u32; 4]) -> f32 {
    let image = oag_texture::replacer::decode_png(png).expect("the screenshot decodes");
    let green = |column: u32, row: u32| image.rgba[((row * image.width + column) * 4 + 1) as usize];
    let mut sum = 0u64;
    for row in y..y + height {
        for column in x..x + width - 1 {
            sum += u64::from(green(column, row).abs_diff(green(column + 1, row)));
        }
    }
    sum as f32 / ((width - 1) * height) as f32
}

/// Seen from below, `enhanced` is brighter in the window and darker outside it than the
/// original's sheet: the sky mirror and glint of its law from above would be brighter in both.
fn check_underside(disc: (&Path, &str), scratch: &Path) {
    let mut pose = UP_IN_THE_TUNNEL.to_vec();
    pose.push("--no-hud");
    let original = capture_with(disc, scratch, VINETA, &pose, ("original", "1.01"));
    let enhanced = capture_with(disc, scratch, VINETA, &pose, ("enhanced", "1.01"));
    check_glass_caustics(&original);
    let window = [0, 0, 480, 80];
    let outside = [0, 192, 480, 80];
    let (a, b) = (mean_green(&original, window), mean_green(&enhanced, window));
    assert!(
        b > a + 15.0,
        "the window is lit from above: {b} against {a}"
    );
    let (a, b) = (
        mean_green(&original, outside),
        mean_green(&enhanced, outside),
    );
    assert!(
        b < a,
        "outside the window the surface mirrors the deep: {b} against {a}"
    );
}

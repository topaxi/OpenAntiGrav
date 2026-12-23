//! Vineta K's tunnel glass shows the behind-the-glass target, on a real disc:
//! the panes over the track are the original's dark teal, and 2048's target holds no sky
//! where the eye is under the water plane.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game hd_behind_glass_frame_ground_truth:: --run-ignored all
//! ```
//!
//! The camera is the original's own at pose A of the RPCS3 capture the target
//! was measured on (`docs/formats/rcsmaterial.md`, "The behind-the-glass
//! target is drawn"): the main view's matrix read out of the frame's command
//! stream. There the right ceiling panes are teal, median `(4, 87, 87)`; drawn
//! over our own frame they were lime and cyan, `(135, 176, 57)`, and drawn
//! with no target at all they would be the glass's own dark lit colour. The
//! threshold sits between the measured counts, which are in the test.

const SIZE: (usize, usize) = (960, 544);

/// The capture's main-view camera at pose A: eye, forward, up.
const POSE_A: &str =
    "-840.8534,-143.7014,202.7764,-0.015665,-0.105703,0.994274,-0.128137,0.986409,0.102848";

/// The share of the dumped target that is exactly black: what the clear leaves where nothing
/// is drawn over it.
fn black_share(png: &[u8]) -> f32 {
    let image = oag_texture::replacer::decode_png(png).expect("the dump is a PNG");
    let pixels = image.rgba.as_chunks::<4>().0;
    let black = pixels.iter().filter(|p| p[..3] == [0, 0, 0]).count();
    black as f32 / pixels.len() as f32
}

/// 2048's refraction job draws its meshes over a black clear and no sky while the eye is under
/// the water plane (`docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`, "The job that
/// draws it"), so most of the dumped target is the clear; with the sky drawn it has no black
/// pixel at all, as on HD below.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU adapter"]
fn vineta_ks_2048_glass_target_takes_no_sky_under_the_water() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("2048-behind-glass");
    let target = scratch.join("target.png");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(source)
        .args(["--race", "--no-audio", "--no-soundtrack", "--no-effects"])
        .args(["--size", "960x544", "--autopilot", "--ticks", "2100"])
        .args([
            "--track",
            r"Data\art\published\DLC1\environments\Vineta_K\track.vex",
        ])
        .arg("--screenshot")
        .arg(scratch.join("frame.png"))
        .env("OAG_DUMP_BEHIND_GLASS", &target)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .status()
        .expect("running oag-game");
    assert!(status.success());
    let black = black_share(&std::fs::read(&target).expect("the target dump"));
    // 0.73 with no sky drawn, 0.00 with it.
    assert!(black > 0.4, "{black} of the target is the clear");
}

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

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn the_ceiling_panes_show_the_teal_behind_the_glass() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("hd-behind-glass");
    let out = scratch.join("frame.png");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--size",
            "960x544",
        ])
        .args(["--track", r"Data\Environments\01_Vineta_K\track.vex"])
        .args(["--team", "feisar_c1", "--variant", "concept1"])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args([
            "--screen-filter",
            "off",
            "--anisotropy",
            "off",
            "--motion-blur",
            "off",
        ])
        .arg(format!("--camera-pose={POSE_A}"))
        .args(["--camera-fov", "60", "--screenshot"])
        .arg(&out)
        .env("OAG_DUMP_BEHIND_GLASS", scratch.join("target.png"))
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .status()
        .expect("running oag-game");
    assert!(status.success());
    let frame = rgb_of(&std::fs::read(&out).expect("the frame"));
    let black = black_share(&std::fs::read(scratch.join("target.png")).expect("the target"));
    assert!(black < 0.01, "HD's sky covers its target, {black} is clear");
    // The right ceiling, the capture's `(1250, 120)-(1880, 380)` at this size.
    // Windows scaled by 0.73 (the encoded value of one half, 2026-10-09): HD's lit programs end on a /2 output scale, so every lit surface reads half the light it did.
    let teal = (62..194)
        .flat_map(|y| (640..958).map(move |x| (x, y)))
        .map(|(x, y)| frame[y * SIZE.0 + x])
        .filter(|&[r, g, b]| r < 33 && (20..102).contains(&g) && (20..102).contains(&b))
        .filter(|&[_, g, b]| g.abs_diff(b) < 15)
        .count();
    // The window's floor moved 33 -> 20 on 2026-10-27 with HD's sRGB final encode: the same pane
    // reads (3, 29, 29) at the median, 34,873 of 41,976 inside it.
    // Teal pixels of 41,976: 33,430 with the target, 3,387 with the glass
    // drawn over our own frame (two blended passes, before 2026-10-07), 116
    // with the target left unbound (the black placeholder).
    assert!(teal > 20_000, "{teal} teal pane pixels");
}

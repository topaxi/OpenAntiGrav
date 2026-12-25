//! `graphics.perf_overlay = dev` lists the threads loading a race in the bottom-left corner of
//! the loading screen, and any other mode draws nothing there (`docs/architecture/load-time.md`,
//! "Watching a load on the overlay").
//!
//! One real race load of Pulse on `oag-game --drive` (no window), shot on the loading screen while
//! `race-load` is still reading the circuit: under `dev` once a thread is listed, which a busy
//! machine can put off past the first ticks. The overlay's block is white text on
//! a dark panel. The race's tip is drawn by chance and one of them is white in that corner, so
//! the draw is pinned to one that is not, and the white pixels of the corner are the block.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^load_overlay_ground_truth::/)'
//! ```

use std::path::Path;

/// A pixel this bright in all three channels is text of the overlay.
const WHITE: u8 = 200;
/// The corner searched, in pixels from the left and from the bottom.
const CORNER: (usize, usize) = (400, 60);

/// The white pixels in the bottom-left corner of the loading screen drawn with `mode`.
fn white_in_corner(image: &Path, mode: &str) -> usize {
    let scratch = oag_testdata::scratch::dir(&format!("load-overlay-{mode}"));
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config directory");
    std::fs::write(
        config.join("settings.toml"),
        format!("[graphics]\nperf_overlay = \"{mode}\"\n"),
    )
    .expect("settings.toml");
    let shot = scratch.join("loading.png");
    let listed = if mode == "dev" {
        "until stage=loading loading_threads>=1 within 600; "
    } else {
        ""
    };
    let script = format!(
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=loading; ticks 2; {listed}screenshot {}",
        shot.display()
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--no-intro",
            "--drive",
            &script,
        ])
        .env("OAG_TEST_RACE_SEED", "1")
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_TRACKS", scratch.join("no-tracks"))
        .env("OAG_MODS", scratch.join("no-mods"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("running oag-game");
    assert!(
        output.status.success(),
        "{:?}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let png = std::fs::read(&shot).expect("the loading screen's screenshot");
    let image = oag_texture::replacer::decode_png(&png).expect("the screenshot is a PNG");
    let (width, height) = (image.width as usize, image.height as usize);
    let mut white = 0;
    for y in height - CORNER.1..height {
        for x in 0..CORNER.0.min(width) {
            let px = &image.rgba[(y * width + x) * 4..][..3];
            white += usize::from(px.iter().all(|&c| c >= WHITE));
        }
    }
    white
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_dev_overlay_lists_the_loading_threads_and_fps_does_not() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let dev = white_in_corner(&image, "dev");
    let fps = white_in_corner(&image, "fps");
    assert!(dev > 100, "the dev overlay's block has white text: {dev}");
    assert_eq!(fps, 0, "no other mode draws in the corner");
}

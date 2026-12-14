//! 2048's track screens play the disc's movie (`docs/formats/2048-status.md`, "Video screens"):
//! a screen beside Subway's grid, the camera parked there, shows another picture later.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game vita_2048_video_screens_ground_truth:: --run-ignored all
//! ```

use std::ops::Range;
use std::path::{Path, PathBuf};

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

/// The frame `ticks` into `circuit`'s grid at 960x544, under `graphics.advert_cards = cards`.
fn frame(source: &Path, circuit: &str, ticks: u32, cards: &str) -> oag_texture::replacer::Image {
    let track = format!(r"Data\art\published\environments\{circuit}\track.vex");
    race_frame(source, ["--track", &track], ticks, cards)
}

/// [`frame`] of the race `what` picks, a flag and its value.
fn race_frame(
    source: &Path,
    what: [&str; 2],
    ticks: u32,
    cards: &str,
) -> oag_texture::replacer::Image {
    let circuit = what[0].trim_start_matches('-');
    let scratch = oag_testdata::scratch::dir(&format!("2048-screens-{circuit}-{cards}-{ticks}"));
    let config = scratch.path().join("config");
    std::fs::create_dir_all(config.join("oag")).expect("the config directory");
    std::fs::write(
        config.join("oag/settings.toml"),
        format!("[graphics]\nadvert_cards = \"{cards}\"\n"),
    )
    .expect("the settings");
    let frame = scratch.path().join("frame.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(source)
        .arg("--race")
        .args(what)
        .args(["--ticks", &ticks.to_string(), "--size", "960x544"])
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-hull-shake",
            "--screenshot",
        ])
        .arg(&frame)
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_DATA_HOME", scratch.path().join("data"))
        .env("XDG_STATE_HOME", scratch.path().join("state"))
        .output()
        .expect("running oag-game");
    assert!(
        out.status.success(),
        "oag-game failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    oag_texture::replacer::decode_png(&std::fs::read(frame).expect("the frame"))
        .expect("the frame is a PNG")
}

/// The pixels of `xs` by `ys`, row by row.
fn crop(image: &oag_texture::replacer::Image, xs: Range<usize>, ys: Range<usize>) -> Vec<&[u8]> {
    let width = image.width as usize;
    ys.flat_map(|y| xs.clone().map(move |x| y * width + x))
        .map(|i| &image.rgba[i * 4..i * 4 + 3])
        .collect()
}

/// The luma of one Subway screen's middle.
fn screen(source: &Path, ticks: u32, cards: &str) -> Vec<f32> {
    let image = frame(source, "subway", ticks, cards);
    crop(&image, 272 - SLACK..328 + SLACK, 94 - SLACK..126 + SLACK)
        .iter()
        .map(|p| 0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2]))
        .collect()
}

/// The camera settles on its springs by a few pixels between the two ticks, so one crop is
/// slid over the other within this.
const SLACK: usize = 4;

/// The least mean absolute difference of `b`'s middle against `a` over every slide, and the
/// spread of `a`.
fn compare(a: &[f32], b: &[f32]) -> (f32, f32) {
    let width = 56 + 2 * SLACK;
    let middle = |crop: &[f32], dx: usize, dy: usize| -> Vec<f32> {
        (dy..dy + 32)
            .flat_map(|y| (dx..dx + 56).map(move |x| y * width + x))
            .map(|i| crop[i])
            .collect()
    };
    let reference = middle(a, SLACK, SLACK);
    let n = reference.len() as f32;
    let difference = (0..=2 * SLACK)
        .flat_map(|dy| (0..=2 * SLACK).map(move |dx| (dx, dy)))
        .map(|(dx, dy)| {
            let other = middle(b, dx, dy);
            reference
                .iter()
                .zip(&other)
                .map(|(a, b)| (a - b).abs())
                .sum::<f32>()
                / n
        })
        .fold(f32::MAX, f32::min);
    let mean = reference.iter().sum::<f32>() / n;
    let spread = (reference.iter().map(|a| (a - mean).powi(2)).sum::<f32>() / n).sqrt();
    (difference, spread)
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_screen_shows_the_movie_and_moves_on_and_holds_one_frame_when_off() {
    let Some(source) = source() else {
        return;
    };
    // The footage is a man at a desk: a picture, not a flat panel.
    let (moved, spread) = compare(&screen(&source, 200, "on"), &screen(&source, 2, "on"));
    assert!(spread > 20.0, "the screen is flat: spread {spread}");
    println!("on: moved {moved}, spread {spread}");
    assert!(moved > 20.0, "the screen did not change: {moved}");

    let (held, spread) = compare(&screen(&source, 200, "off"), &screen(&source, 2, "off"));
    println!("off: held {held}, spread {spread}");
    assert!(spread > 20.0, "the held screen is flat: spread {spread}");
    assert!(held < 10.0, "advert_cards = off moved the screen: {held}");
}

/// Empire Climb's big screen keeps its `ScreenCellTexture` once the movie is swapped in. A swap
/// that drops it leaves the flat normal third, which halves the picture's red and green: the
/// crop, drawn at Tower's `Lighting.Billboard brightness` of 0.4, reads red 74 with the overlay
/// and 49 (blue 65) without it.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_screen_keeps_its_cell_overlay() {
    let Some(source) = source() else {
        return;
    };
    let image = frame(&source, "tower", 183, "off");
    let pixels = crop(&image, 720..760, 15..35);
    let mean = |channel: usize| {
        pixels.iter().map(|p| f32::from(p[channel])).sum::<f32>() / pixels.len() as f32
    };
    let (red, blue) = (mean(0), mean(2));
    println!("red {red}, blue {blue}");
    assert!(red > 62.0, "the screen is not there: red {red}");
    assert!(
        blue < 1.25 * red,
        "the screen is tinted: red {red}, blue {blue}"
    );
}

/// The `billboard2` quad beside Empire Climb's grid is a screen: the original plays movie cell 2
/// on it. Left a placeholder the draw is stripped and the dark wall behind shows, and without the
/// atlas's brightness the white wall in the picture washes out. The crop reads 127 red.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_billboard_stub_plays_the_movie() {
    let Some(source) = source() else {
        return;
    };
    let image = race_frame(&source, ["--event", "2048 - Event 1"], 183, "off");
    let pixels = crop(&image, 750..762, 60..68);
    let red = pixels.iter().map(|p| f32::from(p[0])).sum::<f32>() / pixels.len() as f32;
    println!("billboard2 red {red}");
    assert!((90.0..170.0).contains(&red), "billboard2 reads {red}");
}

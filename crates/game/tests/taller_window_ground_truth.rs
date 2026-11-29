//! Pulse's end-of-race results on a window taller than the PSP's own shape, on a real disc: the
//! top bar stays on the top edge and the footer on the bottom edge, at the distances they have
//! at 480:272, with no empty band.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game taller_window_ground_truth:: --run-ignored all
//! ```
//!
//! See `docs/ui/taller-windows.md`.

use std::path::Path;

/// A column through the middle of the top bar and through the footer's long strip.
const COLUMN: u32 = 300;

/// Brighter than the screen's own dark backdrop: the grey of the bars.
const BAR: u32 = 150;

fn render(image: &Path, dir: &Path, size: &str) -> oag_texture::replacer::Image {
    let config = dir.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config directory");
    std::fs::write(
        config.join("settings.toml"),
        "[display]\naspect = \"free\"\n",
    )
    .expect("settings.toml");
    let out = dir.join(format!("results-{size}.png"));
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--menu-page",
            "endrace-results",
            "--size",
            size,
            "--screenshot",
        ])
        .arg(&out)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("OAG_MODS", dir.join("no-mods"))
        .env("OAG_DLC", dir.join("no-dlc"))
        .status()
        .expect("running oag-game");
    assert!(status.success(), "oag-game on {}", image.display());
    oag_texture::replacer::decode_png(&std::fs::read(&out).expect("the screenshot"))
        .expect("the screenshot decodes")
}

fn sum(image: &oag_texture::replacer::Image, x: u32, y: u32) -> u32 {
    let at = ((y * image.width + x) * 4) as usize;
    image.rgba[at..at + 3].iter().map(|&c| u32::from(c)).sum()
}

/// The first row from the top, and how many rows from the bottom, where [`COLUMN`] shows a bar.
fn bars(image: &oag_texture::replacer::Image) -> (u32, u32) {
    let lit = |y: u32| sum(image, COLUMN, y) > BAR;
    let top = (0..image.height)
        .find(|&y| lit(y))
        .expect("a bar in the column");
    let bottom = (0..image.height)
        .find(|&back| lit(image.height - 1 - back))
        .expect("a bar in the column");
    (top, bottom)
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_results_chrome_reaches_the_edges_of_a_four_by_three_window() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("taller-window");
    let authored = render(&image, &scratch, "960x544");
    let taller = render(&image, &scratch, "960x720");
    assert_eq!((taller.width, taller.height), (960, 720));

    let (top, bottom) = bars(&authored);
    let (tall_top, tall_bottom) = bars(&taller);
    // The top bar is on the top row and the footer keeps its own margin below it.
    assert!(top <= 1, "the authored screen's top bar starts at {top}");
    assert!(
        tall_top <= 1,
        "the top bar starts {tall_top} rows down a 4:3 window"
    );
    assert!(
        tall_bottom.abs_diff(bottom) <= 1,
        "the footer is {tall_bottom} rows above the bottom of a 4:3 window, {bottom} at 480:272"
    );
    // No empty band: the backdrop covers the first and last rows, which were pure black bars.
    for y in [0, taller.height - 1] {
        let lit = (0..taller.width)
            .filter(|&x| sum(&taller, x, y) > 6)
            .count();
        assert!(
            lit > 100,
            "row {y} of the 4:3 window is blank ({lit} lit pixels)"
        );
    }
}

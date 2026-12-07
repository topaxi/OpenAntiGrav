//! Screens on a window taller than their grid's shape, on real discs: Pulse's end-of-race
//! results keep the top bar on the top edge and the footer on the bottom edge, at the distances
//! they have at 480:272, with no empty band, and HD's race load keeps its two rules at theirs.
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
    still(image, dir, size, &["--menu-page", "endrace-results"])
}

/// A headless still of `page`'s flags at `size`, under `aspect = "free"`.
fn still(image: &Path, dir: &Path, size: &str, page: &[&str]) -> oag_texture::replacer::Image {
    let config = dir.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config directory");
    std::fs::write(
        config.join("settings.toml"),
        "[display]\naspect = \"free\"\n",
    )
    .expect("settings.toml");
    let out = dir.join(format!("still-{size}.png"));
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args(["--no-audio", "--no-soundtrack", "--no-effects"])
        .args(page)
        .args(["--size", size, "--screenshot"])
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

/// The first rows from the top and from the bottom that differ from the ground in a column
/// right of the caption and left of the mode icon, where only HD's two rules and its bar are.
fn rules(image: &oag_texture::replacer::Image) -> (u32, u32) {
    let column = image.width * 1400 / 1920;
    let ground = sum(image, 1, 1);
    let lit = |y: u32| sum(image, column, y).abs_diff(ground) > 60;
    let top = (0..image.height).find(|&y| lit(y)).expect("a top rule");
    let bottom = (0..image.height)
        .find(|&back| lit(image.height - 1 - back))
        .expect("a bottom rule");
    (top, bottom)
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn hds_race_load_holds_its_rules_to_the_edges_of_a_four_by_three_window() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("taller-window-loading");
    let page = [
        "--loading-screen",
        "1/2",
        "--loading-step",
        "race",
        "--ticks",
        "0",
    ];
    let authored = still(&image, &scratch, "960x540", &page);
    let taller = still(&image, &scratch, "960x720", &page);
    assert_eq!((taller.width, taller.height), (960, 720));
    let (top, bottom) = rules(&authored);
    let (tall_top, tall_bottom) = rules(&taller);
    assert!(
        tall_top.abs_diff(top) <= 1,
        "the top rule is {tall_top} rows down a 4:3 window, {top} at 16:9"
    );
    assert!(
        tall_bottom.abs_diff(bottom) <= 1,
        "the bottom rule is {tall_bottom} rows above the bottom of a 4:3 window, {bottom} at 16:9"
    );
}

const MOD: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.quick"
name = "Quick"
version = "1.0.0"
authors = ["test"]
license = "MIT"
description = "A one-lap time trial, for reaching a race's end screens."
titles = ["wipeout-pulse"]
"#;

const CAMPAIGN: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }

[campaign]
id = "quick"
name = "QUICK"

[[grid]]
id = "only"
name = "Only"

[[grid.event]]
slot = [2, 1]
id = "one"
name = "One"
mode = "time_trial"
track = "03_Track"
laps = 1
class = "venom"
unlock = { open = true }
medals = { gold = 1000, silver = 2000, bronze = 3000 }
"#;

/// Whether `(x, y)` is the teal tab at the left of the footer's strips.
fn teal(image: &oag_texture::replacer::Image, x: u32, y: u32) -> bool {
    let at = ((y * image.width + x) * 4) as usize;
    let [r, g, b] = [
        i32::from(image.rgba[at]),
        i32::from(image.rgba[at + 1]),
        i32::from(image.rgba[at + 2]),
    ];
    g > r + 30 && b > r + 30
}

/// The window's own screens, not the headless stills: the main menu's top bar is on the top
/// edge, and the footer drawn over the race the player has just finished is at the bottom edge
/// of a 4:3 window.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_live_screens_chrome_reaches_the_edges_of_a_four_by_three_window() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("taller-window-live");
    let mods = scratch.join("mods/quick");
    std::fs::create_dir_all(mods.join("campaigns")).expect("a mod directory");
    std::fs::write(mods.join("oag-mod.toml"), MOD).expect("oag-mod.toml");
    std::fs::write(mods.join("campaigns/quick.toml"), CAMPAIGN).expect("quick.toml");
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config directory");
    std::fs::write(
        config.join("settings.toml"),
        "[display]\naspect = \"free\"\nwindow_size = \"960x720\"\n",
    )
    .expect("settings.toml");
    let shot = scratch.join("results.png");
    let menu = scratch.join("menu.png");
    let script = format!(
        "boot; ticks 20; screenshot {}; select campaign; press cross; until page=campaigns; \
         select campaign-custom:test.quick/quick; press cross; until screen=campaign; ticks 60; \
         press cross; until screen.id=ship-select; press cross; until stage=race within 4000; \
         ticks 2300; until endrace=photo within 20000; ticks 100; press cross; ticks 100; screenshot {}",
        menu.display(),
        shot.display()
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--no-intro",
            "--seed",
            "7",
            "--autopilot",
            "--drive",
            &script,
        ])
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("OAG_MODS", scratch.join("mods"))
        .env("OAG_TRACKS", scratch.join("no-tracks"))
        .env("OAG_DLC", scratch.join("no-dlc"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("running oag-game");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // The live menus, over the same drive: the top bar is on the top row.
    let front = oag_texture::replacer::decode_png(&std::fs::read(&menu).expect("the menu shot"))
        .expect("the menu shot decodes");
    assert_eq!(
        bars(&front).0,
        0,
        "the main menu's top bar is off the top edge"
    );
    let image = oag_texture::replacer::decode_png(&std::fs::read(&shot).expect("the screenshot"))
        .expect("the screenshot decodes");
    assert_eq!((image.width, image.height), (960, 720));
    // The tab is 13 units high, 236 to 249 of 272: 46 to 72 rows above the bottom at two pixels a
    // unit. A grid centred in the window puts it 88 rows higher.
    let at = |back: u32| teal(&image, 90, image.height - back);
    assert!(at(60), "no footer tab 60 rows above the bottom edge");
    assert!(
        !at(60 + 88),
        "the footer tab is where a centred grid puts it"
    );
}

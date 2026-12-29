//! The race HUD under the `hud` settings page (`docs/ui/hud.md`, "The preview under the HUD
//! settings page"): the menu stands aside for a stepped row, the row answers pointer and
//! touch, and nothing is shown over a split screen.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::drive_args;
use super::run::Run;
use super::screens::TO_THE_SEATS;
use oag_texture::replacer::Image;

const PULSE: &str = "pulse-psp-eu.chd";

/// From a boot to the `hud` page, its HUD read.
const TO_THE_PAGE: &str = "boot; select options; press cross; until page=options; select hud; \
    press cross; until page=hud; until hud_preview=ready within 1200";

/// Past the 90 ticks the menu stays aside after a step.
const BACK_AGAIN: &str = "ticks 100; expect hud_preview=ready";

fn run(image: &Path, tag: &str, script: &str, args: &[&str]) -> Run {
    let mods = oag_testdata::scratch::dir(&format!("{tag}-mods"));
    let mods = mods.to_string_lossy().into_owned();
    let run = drive_args(image, tag, script, None, &[("OAG_MODS", &mods)], args);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

/// What the row writing `setting` is set to in `state`.
fn value(state: &Value, setting: &str) -> Option<String> {
    state["screen"]["rows"]
        .as_array()?
        .iter()
        .find(|row| row["setting"] == setting)?["value"]
        .as_str()
        .map(str::to_string)
}

/// The values `setting` has held, in order, repeats dropped.
fn history(run: &Run, setting: &str) -> Vec<String> {
    let mut seen: Vec<String> = run
        .states
        .iter()
        .filter_map(|state| value(state, setting))
        .collect();
    seen.dedup();
    seen
}

/// The leftmost column of the top third of `image` that something bright stands in: the
/// picture under the HUD is darkened far below this and the stepped row stands lower.
fn leftmost_of_the_hud(image: &Image) -> usize {
    let width = image.width as usize;
    let top = image.height as usize / 3;
    (0..width)
        .find(|&x| {
            (0..top)
                .filter(|&y| {
                    image.rgba[(y * width + x) * 4..][..3]
                        .iter()
                        .any(|&channel| channel > 150)
                })
                .count()
                > 2
        })
        .expect("no HUD in the top third")
}

fn shot(path: &PathBuf) -> Image {
    super::stereo::shot(path)
}

/// Stepping a row puts the menu aside and it comes back; the HUD moves with the value while
/// it is aside; up and down bring the menu back at once; a held button goes on stepping.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_stepped_row_puts_the_menu_aside_and_the_hud_follows_it() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-hud-preview-step");
    let (wide, narrow) = (dir.join("wide.png"), dir.join("narrow.png"));
    let script = format!(
        "{TO_THE_PAGE}; select \"HUD WIDTH\"; ticks 20; expect hud_preview=ready; \
         press left; expect hud_preview=up; ticks 40; screenshot {wide}; {BACK_AGAIN}; \
         press right; expect hud_preview=up; press down; expect hud_preview=ready; \
         expect focus=\"HUD HEIGHT\"; press left; expect hud_preview=up; press up; \
         expect hud_preview=ready; expect focus=\"HUD WIDTH\"; \
         lstick -1 0 100; expect hud_preview=up; ticks 40; screenshot {narrow}",
        wide = wide.display(),
        narrow = narrow.display(),
    );
    let run = run(&image, "hud-preview-step", &script, &[]);
    let widths = history(&run, "graphics.hud_width");
    assert!(
        widths.len() > 6,
        "a held button did not go on stepping: {widths:?}"
    );
    let [wide, narrow] = [&wide, &narrow].map(|path| leftmost_of_the_hud(&shot(path)));
    assert!(
        narrow > wide + 40,
        "the HUD did not follow HUD WIDTH: it starts at {wide} and then at {narrow}"
    );
}

/// Leaving the page while the menu is aside keeps the stepped value, and the preview is gone
/// off the page.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn leaving_the_page_keeps_the_stepped_value() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let script = format!(
        "{TO_THE_PAGE}; select \"HUD HEIGHT\"; press left; press left; \
         expect hud_preview=up; press circle; until page=options within 300; ticks 30; \
         expect hud_preview!=up; expect hud_preview!=ready; select hud; press cross; \
         until page=hud; ticks 5"
    );
    let run = run(&image, "hud-preview-back", &script, &[]);
    let heights = history(&run, "graphics.hud_height");
    assert_eq!(heights, ["100", "98", "96"], "Back changed the value");
}

/// A click and a tap on the lone row reach the row the page holds; one beside it only brings
/// the menu back.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_click_or_tap_on_the_stepped_row_steps_it() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    for (tag, on, beside) in [
        ("mouse", "mouse 720 369; click", "mouse 720 560; click"),
        ("touch", "touch tap 720 369", "touch tap 720 560"),
    ] {
        let script = format!(
            "{TO_THE_PAGE}; select \"HUD WIDTH\"; press left; press left; press left; \
             ticks 20; draw; {on}; ticks 5; expect hud_preview=up; ticks 20; draw; {beside}; ticks 5; \
             expect hud_preview=ready; expect page=hud; expect focus=\"HUD WIDTH\""
        );
        let run = run(&image, &format!("hud-preview-{tag}"), &script, &[]);
        let widths = history(&run, "graphics.hud_width");
        assert_eq!(
            widths,
            ["100", "98", "96", "94", "96"],
            "{tag}: the row under the pointer was not stepped once"
        );
    }
}

/// A paused race shows its own HUD; a paused split screen keeps the per-view HUD under the
/// menu and gets no preview.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_paused_race_has_the_preview_and_a_split_screen_has_none() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let pause = "until stage=race within 6000; ticks 300; press start; until page=pause within 300; \
        ticks 30; select pause_options; press cross; until page=options; select hud; press cross; \
        until page=hud; ticks 200";
    let single = format!(
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker; press cross; until screen.id=ship-select; press cross; {pause}; \
         until hud_preview=ready within 1200; select \"HUD WIDTH\"; press left; \
         expect hud_preview=up"
    );
    run(&image, "hud-preview-paused", &single, &[]);
    // A split screen has no pause page: escape parks the race under the main menu.
    let split = format!(
        "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
         press cross; until screen=picker; ticks 30; press cross; until screen.id=ship-select; \
         ticks 30; press cross; ticks 10; press cross@1; until stage=race within 6000; \
         ticks 300; press start; ticks 30; escape; until page=main within 600; ticks 30; \
         select options; press cross; until page=options; select hud; press cross; \
         until page=hud; ticks 30; until background_reads=idle within 1200; ticks 10; \
         select \"HUD WIDTH\"; press left; ticks 30; \
         expect hud_preview!=up; expect hud_preview!=ready"
    );
    let split = run(
        &image,
        "hud-preview-split",
        &split,
        &["--players", "2", "--preseat"],
    );
    assert_eq!(
        split.last()["held_races"],
        serde_json::json!(["paused:scene"]),
        "no split race is parked under the page"
    );
}

//! Stereo 3D on 2048 and Omega, whose eye law is ours (`docs/rendering/stereo.md`, "2048 and
//! Omega"): the eyes are equal at `3D Power` 0 and differ at 100 in a race, the HUD stays on the
//! screen, the 3D rows are offered from the pause menu, and Omega's front-end backdrop and
//! ship-select craft sit at depth.

use std::path::{Path, PathBuf};

use super::stereo::{halves_differ, shift, shot};
use super::{destroyed_race::vita, drive_with, omega};

/// From a fresh 2048 boot, through its front end's race box, to the grid.
macro_rules! vita_to_the_race_page {
    () => {
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 60; press right; ticks 20; press right; \
         ticks 20; press right; ticks 20; press right; ticks 20; press cross; \
         until page=race within 600"
    };
}
macro_rules! vita_to_the_grid {
    () => {
        "set race.mode=single_race; select launch_race; press cross; until stage=race within 6000"
    };
}

pub(super) const VITA_TO_THE_RACE_PAGE: &str = vita_to_the_race_page!();
pub(super) const VITA_TO_THE_GRID: &str = vita_to_the_grid!();
pub(super) const VITA_TO_A_RACE: &str =
    concat!(vita_to_the_race_page!(), "; ", vita_to_the_grid!());

const VITA_PAUSE: &str = "press start; until stage=menu within 300; select pause_options";

/// From a boot to Omega's ship select.
const OMEGA_TO_SHIP_SELECT: &str = "boot; select racebox; press cross; until page=race; \
    select launch_race; press cross; until screen=picker within 600; press cross; \
    until screen.id=ship-select";

const OMEGA_PAUSE: &str = "escape; ticks 60; select \"game options\"";

/// The lap counter's place in the left half of a 1440x816 window.
const LAP: (usize, usize, usize, usize) = (20, 20, 110, 90);

/// A race's side-by-side halves at each of `powers`: equal at 0, differing at 100 with the HUD
/// on the screen.
fn race_at_powers(image: &Path, tag: &str, to_a_race: &str, powers: &[&str]) {
    for &power in powers {
        let dir = oag_testdata::scratch::dir(&format!("drive-stereo-{tag}-{power}"));
        let still = dir.join("race.png");
        let mods = dir.join("no-mods");
        let run = drive_with(
            image,
            &format!("stereo-{tag}-{power}"),
            &format!("{to_a_race}; ticks 320; screenshot {}", still.display()),
            None,
            &[
                ("OAG_STEREO", "side-by-side"),
                ("OAG_STEREO_POWER", power),
                ("OAG_MODS", mods.to_str().expect("a path")),
                ("RUST_LOG", "info,oag_raceplay::scene=debug"),
            ],
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        // Both titles raise shockwave rings, and the window builds its own scene: a capture
        // that draws them says nothing about this one.
        let log = run.stderr();
        assert!(
            log.contains("shockwave rings armed"),
            "{tag}: the window attached no ring pass:\n{log}"
        );
        let image = shot(&still);
        let differ = halves_differ(&image);
        if power == "0" {
            assert_eq!(differ, 0, "{tag}: the eyes are not one picture at 0");
        } else {
            assert!(differ > 10_000, "{tag}: {differ} pixels differ at 100");
            let half = image.width as usize / 2;
            assert_eq!(
                shift((&image, &image), LAP, (half, 0)),
                0,
                "{tag}: the lap counter moved"
            );
        }
    }
}

/// The 3D page's rows, opened from the pause menu with no environment switch, turn 3D on
/// over the paused race. Returns the paused screen's halves' difference at 0 and at 100.
/// From OPTIONS drawn as a list to its 3D page.
const LIST_TO_3D: &str = "until page=options; select display; press cross; until page=display; \
                          select 3D; press cross; until page=stereo";
/// The same from 2048's tiles: DISPLAY's last page, past the window's two and the picture's.
const VITA_TILES_TO_3D: &str = "until page=camera; press down; press right; press right; \
                                until page=window; press r; ticks 2; press r; ticks 2; press r; until page=stereo";

fn rows_from_pause(
    image: &Path,
    tag: &str,
    to_a_race: &str,
    pause: &str,
    to_3d: &str,
) -> [usize; 2] {
    let dir = oag_testdata::scratch::dir(&format!("drive-stereo-{tag}-pause"));
    let (flat, deep) = (dir.join("flat.png"), dir.join("deep.png"));
    let mods = dir.join("no-mods");
    let script = format!(
        "{to_a_race}; ticks 200; {pause}; press cross; {to_3d}; \
         set stereo.mode=on; set stereo.power=0; ticks 10; \
         screenshot {}; set stereo.power=100; ticks 10; screenshot {}",
        flat.display(),
        deep.display(),
    );
    let run = drive_with(
        image,
        &format!("stereo-{tag}-pause"),
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let [flat, deep] = [flat, deep].map(|still| halves_differ(&shot(&still)));
    assert!(deep > 10_000, "{tag}: paused at 100, {deep} pixels differ");
    [flat, deep]
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_2048_race_in_3d_has_two_eyes_and_a_flat_hud() {
    let Some(image) = vita() else { return };
    race_at_powers(&image, "2048", VITA_TO_A_RACE, &["100"]);
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_2048_race_at_no_depth_is_one_picture_to_both_eyes() {
    let Some(image) = vita() else { return };
    race_at_powers(&image, "2048-flat", VITA_TO_A_RACE, &["0"]);
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn the_3d_rows_are_offered_from_2048s_pause_menu() {
    let Some(image) = vita() else { return };
    rows_from_pause(&image, "2048", VITA_TO_A_RACE, VITA_PAUSE, VITA_TILES_TO_3D);
}

fn omega_race() -> String {
    format!("{OMEGA_TO_SHIP_SELECT}; press cross; until stage=race within 6000")
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_race_in_3d_has_two_eyes_and_a_flat_hud() {
    let Some(image): Option<PathBuf> = omega() else {
        return;
    };
    race_at_powers(&image, "omega", &omega_race(), &["0", "100"]);
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn the_3d_rows_are_offered_from_omegas_pause_menu() {
    let Some(image): Option<PathBuf> = omega() else {
        return;
    };
    let [flat, _] = rows_from_pause(&image, "omega", &omega_race(), OMEGA_PAUSE, LIST_TO_3D);
    assert_eq!(flat, 0, "omega: paused at 0");
}

/// Omega's scene backdrop and picker craft sit behind the screen; its menu text stays on it.
#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn omegas_front_end_backdrop_and_ship_select_craft_are_at_depth() {
    let Some(image): Option<PathBuf> = omega() else {
        return;
    };
    for power in ["0", "100"] {
        let dir = oag_testdata::scratch::dir(&format!("drive-stereo-omega-front-{power}"));
        let (menu, pick) = (dir.join("menu.png"), dir.join("pick.png"));
        let mods = dir.join("no-mods");
        let script = format!(
            "boot; ticks 240; screenshot {}; {}; wait 8000; ticks 600; screenshot {}",
            menu.display(),
            OMEGA_TO_SHIP_SELECT.trim_start_matches("boot; "),
            pick.display(),
        );
        let run = drive_with(
            &image,
            &format!("stereo-omega-front-{power}"),
            &script,
            None,
            &[
                ("OAG_STEREO", "side-by-side"),
                ("OAG_STEREO_POWER", power),
                ("OAG_MODS", mods.to_str().expect("a path")),
            ],
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        for still in [menu, pick] {
            let image = shot(&still);
            let differ = halves_differ(&image);
            if power == "0" {
                assert_eq!(differ, 0, "{}", still.display());
            } else {
                assert!(differ > 1_000, "{}: {differ}", still.display());
                let half = image.width as usize / 2;
                // The screen's title stays put.
                assert_eq!(shift((&image, &image), (60, 40, 200, 30), (half, 0)), 0);
            }
        }
    }
}

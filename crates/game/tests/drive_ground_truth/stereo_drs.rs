//! Dynamic resolution in 3D through the window's own draw
//! (`docs/rendering/dynamic-resolution.md`, "Stereo 3D"): the controller is fed both eyes of one
//! frame, and both eyes are drawn at the one extent it picks, the frame it changes on included.

use std::path::Path;

use oag_texture::replacer::decode_png;

use super::screens::TO_THE_SEATS;
use super::stereo_block::{Apart, Found, reach, repeated_once, told};

/// Frames drawn in a row once the race runs: past the controller's first steps down.
const FRAMES: usize = 40;

/// Milliseconds of the budget at `target_fps = 480`, the tightest there is.
const PERIOD: f32 = 1000.0 / 480.0;

/// The columns of one eye at render scale 200: twice its half of the default 1440x816 window.
const EYE_WIDTH: u32 = 1440;

/// How the two halves of a side-by-side picture differ. `None` when they are equal.
fn halves_differ(path: &Path) -> Option<Apart> {
    let image = decode_png(&std::fs::read(path).expect("a screenshot")).expect("a PNG");
    let row = image.width as usize * 4;
    Apart::of(
        image
            .rgba
            .chunks_exact(row)
            .map(|both| both.split_at(row / 2)),
    )
}

/// One frame's `left ms`, `right ms`, `fed ms`, `passes ms` and the extent drawn when it was fed.
fn fed(line: &str) -> Option<([f32; 4], String)> {
    let (_, rest) = line.split_once("dynamic resolution, 3D: frame ")?;
    let number =
        |after: &str| -> Option<f32> { rest.split_once(after)?.1.split(' ').next()?.parse().ok() };
    let extent = rest.split_once("now drawing ")?.1.trim().to_string();
    Some((
        [
            number("left ")?,
            number("right ")?,
            number("fed ")?,
            number("passes ")?,
        ],
        extent,
    ))
}

/// The largest side the known wrong block can have in a run's pictures: the widest over the
/// extents the controller drew them at.
fn widest_block(log: &str) -> usize {
    let shown = EYE_WIDTH as usize / 2;
    log.lines()
        .filter_map(|line| fed(line)?.1.split_once('x')?.0.parse().ok())
        .chain([shown])
        .map(|drawn| reach(drawn, shown))
        .max()
        .expect("the shown width itself")
}

/// From a boot to the grid on a title with a race box on its main menu.
const RACEBOX: &str = "boot; select racebox; press cross; until page=race; select launch_race; \
    press cross; until screen=picker; press cross; until screen.id=ship-select; press cross; \
    until stage=race within 6000";

/// The same for a disc image under `data/images`.
fn eyes_hold_one_extent(name: &str, profile: &str, reconstruction: &str) {
    let Some(image) = oag_testdata::image(name) else {
        return;
    };
    one_extent_from(&image, RACEBOX, (name, profile), reconstruction);
}

/// A 3D race of `name`, reached by `to_a_race`, under the tightest budget there is,
/// at `3D Power` 0: the game's log, the frames whose halves differ and the run's scratch.
fn halves_of_a_race(
    image: &Path,
    to_a_race: &str,
    (name, profile): (&str, &str),
    reconstruction: &str,
) -> (String, Found, impl Sized) {
    // At 100 FSR 1 can cost less than the budget, which leaves the controller nothing to do.
    let scratch = oag_testdata::scratch::dir(&format!("drive-stereo-drs-{reconstruction}"));
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config dir");
    // The default frame limit of 240 keeps a fast GPU inside even this budget.
    std::fs::write(
        config.join("settings.toml"),
        format!(
            "[display]\nframe_limit = \"unlimited\"\n\n\
             [render_profiles.\"{profile}\"]\ntarget_fps = \"480\"\nminimum_resolution = 50\n\
             render_scale = 200\n"
        ),
    )
    .expect("a profile");
    let shots = scratch.join("shots");
    std::fs::create_dir_all(&shots).expect("a shot dir");
    let frames: String = (0..FRAMES)
        .map(|at| {
            format!(
                "ticks 1; screenshot {}; ",
                shots.join(format!("{at}.png")).display()
            )
        })
        .collect();
    let script = format!("{to_a_race}; until sim_tick=200 within 6000; {frames}quit");
    let mods = scratch.join("no-mods");
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        image,
        &script,
        None,
        &[
            ("OAG_MODS", mods.to_str().expect("a path")),
            ("OAG_STEREO", "side-by-side"),
            ("OAG_STEREO_POWER", "0"),
            // RADV's wrong block needs colour compression, and FSR 3's history carries it over
            // many frames (`docs/rendering/stereo.md`, "Known fault: a wrong block of 2 x 2
            // pixels on AMD"). Other drivers ignore this.
            ("RADV_DEBUG", "nodcc"),
            (
                "RUST_LOG",
                "info,oag_game=debug,oag_game::app::session::timing=trace",
            ),
        ],
        &["--reconstruction", reconstruction],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    let what = format!("{name}, {reconstruction}");
    assert!(
        run.output.status.success(),
        "{what}: {}",
        run.why_not_success()
    );
    let log = run.stderr();
    // Beside the pictures, which a failure keeps: the extents say what each eye was drawn at.
    std::fs::write(shots.join("stderr.log"), log.as_bytes()).expect("the log kept");
    let block = widest_block(&log);
    let apart = (0..FRAMES)
        .filter_map(|at| {
            let differing = halves_differ(&shots.join(format!("{at}.png")))?;
            Some((format!("frame {at}"), differing.with_block(block)))
        })
        .collect();
    (log, apart, run)
}

/// Both eyes of every frame of [`halves_of_a_race`] are equal, and the controller was fed both.
fn one_extent_from(
    image: &Path,
    to_a_race: &str,
    (name, profile): (&str, &str),
    reconstruction: &str,
) {
    let what = format!("{name}, {reconstruction}");
    let (log, apart, _kept) = repeated_once(&what, || {
        halves_of_a_race(image, to_a_race, (name, profile), reconstruction)
    });
    assert!(apart.is_empty(), "{what}:\n{}", told(&apart));
    let lines: Vec<_> = log.lines().filter_map(fed).collect();
    // A device with no GPU timer feeds nothing and holds the scale, as mono does.
    if !log.contains("are timed") {
        assert!(lines.is_empty(), "{what}: fed without a timer");
        return;
    }
    assert!(
        lines.len() > FRAMES / 2,
        "{what}: {} frames fed",
        lines.len()
    );
    for (_, extent) in &lines {
        let (width, _) = extent.split_once('x').expect("WxH");
        let width: u32 = width.parse().expect("a width");
        assert!(
            width <= EYE_WIDTH,
            "{what}: an eye of {extent} has pixels its slot cannot show"
        );
    }
    for ([left, right, total, _], _) in &lines {
        assert!(*left > 0.0 && *right > 0.0, "{what}: one eye only");
        assert!(
            (left + right - total).abs() < 0.01,
            "{what}: {left} + {right} != {total}"
        );
    }
    // A fast GPU draws even this inside the budget, and then the scale must hold instead.
    let first = &lines[0].1;
    let moved = lines.iter().any(|(_, extent)| extent != first);
    let mut sums: Vec<f32> = lines.iter().map(|(costs, _)| costs[2] + costs[3]).collect();
    sums.sort_by(f32::total_cmp);
    let (median, dearest) = (sums[sums.len() / 2], sums[sums.len() - 1]);
    println!("{what}: median {median} ms, dearest {dearest} ms, moved {moved}");
    if median > PERIOD {
        assert!(moved, "{what}: {median} ms a frame never moved {first}");
    }
    if dearest < PERIOD * (1.0 - oag_present::drs::RESIDUAL_SHARE) {
        assert!(!moved, "{what}: {dearest} ms at most moved {first}");
    }
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_eyes_are_fed_together_and_drawn_at_one_extent() {
    for reconstruction in ["fsr3", "fsr1"] {
        eyes_hold_one_extent("hdfury-ps3-eu-dec.iso", "Wipeout HD (PS3)", reconstruction);
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_eyes_are_fed_together_and_drawn_at_one_extent() {
    for reconstruction in ["fsr3", "fsr1"] {
        eyes_hold_one_extent("pulse-psp-eu.chd", "Wipeout Pulse (PSP)", reconstruction);
    }
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_eyes_are_fed_together_and_drawn_at_one_extent() {
    for reconstruction in ["fsr3", "fsr1"] {
        eyes_hold_one_extent("pure-psp-eu.chd", "Wipeout Pure (PSP)", reconstruction);
    }
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn omega_eyes_are_fed_together_and_drawn_at_one_extent() {
    let Some(image) = super::omega() else { return };
    for reconstruction in ["fsr3", "fsr1"] {
        one_extent_from(
            &image,
            RACEBOX,
            ("omega", "Wipeout: Omega Collection (PS4)"),
            reconstruction,
        );
    }
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn vita_2048_eyes_are_fed_together_and_drawn_at_one_extent() {
    let Some(image) = super::destroyed_race::vita() else {
        return;
    };
    for reconstruction in ["fsr3", "fsr1"] {
        one_extent_from(
            &image,
            super::stereo_modern::VITA_TO_A_RACE,
            ("2048", "Wipeout 2048 (Vita)"),
            reconstruction,
        );
    }
}

/// Frames drawn in a row of a split race: the controller reads two or more behind.
const SPLIT_FRAMES: usize = 60;

/// From a two-seat preseat on the window layout to a split race.
fn to_a_split_race() -> String {
    format!(
        "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
         press cross; until screen=picker; ticks 30; press cross; \
         until screen.id=ship-select; ticks 30; press cross; ticks 10; press cross@1; \
         until stage=race within 6000"
    )
}

/// The seconds of each view of one eye, by frame, from the split's trace lines.
fn split_views(log: &str, eye: &str) -> std::collections::BTreeMap<u64, Vec<f32>> {
    let marker = format!(" {eye} views ");
    log.lines()
        .filter_map(|line| {
            let (_, rest) = line.split_once("dynamic resolution, split: frame ")?;
            let (frame, rest) = rest.split_once(&marker)?;
            let views = rest
                .split_whitespace()
                .map_while(|word| word.parse().ok())
                .collect();
            Some((frame.parse().ok()?, views))
        })
        .collect()
}

/// A frame the controller was fed: its number, its milliseconds (the passes included in the
/// second) and the extent it was drawn at.
fn fed_split(line: &str, stereo: bool) -> Option<(u64, f32, f32, (u32, u32))> {
    let marker = if stereo {
        "dynamic resolution, 3D: frame "
    } else {
        "dynamic resolution, split: frame "
    };
    let (_, rest) = line.split_once(marker)?;
    let frame: u64 = rest.split([' ', ':']).next()?.parse().ok()?;
    let number =
        |after: &str| -> Option<f32> { rest.split_once(after)?.1.split(' ').next()?.parse().ok() };
    let (width, height) = rest.split_once("now drawing ")?.1.trim().split_once('x')?;
    Some((
        frame,
        number("fed ")?,
        number("passes ")?,
        (width.parse().ok()?, height.parse().ok()?),
    ))
}

/// A two-seat race of `name`, started from the menus, under the tightest budget there is: every
/// view's scene pass is in the cost the controller is fed (both eyes' in 3D), and the scale
/// leaves its ceiling when the frame is over budget and holds it with room to spare.
fn a_split_is_fed_its_views(name: &str, profile: &str, stereo: bool) {
    let Some(image) = oag_testdata::image(name) else {
        return;
    };
    let what = format!("{name}, {}", if stereo { "3D split" } else { "2D split" });
    let scratch = oag_testdata::scratch::dir(&format!("drive-split-drs-{stereo}"));
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config dir");
    std::fs::write(
        config.join("settings.toml"),
        format!(
            "[display]\nframe_limit = \"unlimited\"\n\n\
             [render_profiles.\"{profile}\"]\ntarget_fps = \"480\"\nminimum_resolution = 50\n\
             render_scale = 200\n"
        ),
    )
    .expect("a profile");
    let mods = scratch.join("no-mods");
    let shots = scratch.join("shots");
    std::fs::create_dir_all(&shots).expect("a shot dir");
    // A scripted run draws the race for a screenshot, so each frame takes one.
    let frames: String = (0..SPLIT_FRAMES)
        .map(|at| {
            format!(
                "ticks 1; screenshot {}; ",
                shots.join(format!("{at}.png")).display()
            )
        })
        .collect();
    let script = format!(
        "{}; until sim_tick=200 within 6000; {frames}quit",
        to_a_split_race()
    );
    let mut env = vec![
        ("OAG_MODS", mods.to_str().expect("a path")),
        (
            "RUST_LOG",
            "info,oag_game=debug,oag_game::app::session::timing=trace",
        ),
    ];
    if stereo {
        env.extend([("OAG_STEREO", "side-by-side"), ("OAG_STEREO_POWER", "0")]);
    }
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        &script,
        None,
        &env,
        &["--reconstruction", "fsr3", "--players", "2", "--preseat"],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(
        run.output.status.success(),
        "{what}: {}",
        run.why_not_success()
    );
    let log = run.stderr();
    // Beside the pictures, which a failure keeps.
    std::fs::write(shots.join("stderr.log"), log.as_bytes()).expect("the log kept");
    let fed: Vec<_> = log
        .lines()
        .filter_map(|line| fed_split(line, stereo))
        .collect();
    // A device with no GPU timer feeds nothing and holds the scale.
    if !log.contains("are timed") {
        assert!(fed.is_empty(), "{what}: fed without a timer");
        return;
    }
    assert!(
        fed.len() > SPLIT_FRAMES / 2,
        "{what}: {} frames fed",
        fed.len()
    );
    let eyes: &[&str] = if stereo {
        &["left", "right"]
    } else {
        &["left"]
    };
    let views: Vec<_> = eyes.iter().map(|eye| split_views(&log, eye)).collect();
    for (frame, total, _, _) in &fed {
        let mut scene = 0.0;
        for eye in &views {
            let each = eye
                .get(frame)
                .unwrap_or_else(|| panic!("{what}: frame {frame} was fed without its views"));
            assert_eq!(each.len(), 2, "{what}: frame {frame}: {each:?}");
            assert!(each.iter().all(|&ms| ms > 0.0), "{what}: {each:?}");
            scene += each.iter().sum::<f32>();
        }
        assert!(
            *total >= scene - 0.01,
            "{what}: frame {frame} fed {total} ms, its views cost {scene}"
        );
    }
    let ceiling = if stereo { EYE_WIDTH } else { 2 * EYE_WIDTH };
    let moved = fed.iter().any(|(_, _, _, extent)| extent.0 < ceiling);
    assert!(
        fed.iter().all(|(_, _, _, extent)| extent.0 <= ceiling),
        "{what}: drawn past the ceiling"
    );
    let mut sums: Vec<f32> = fed.iter().map(|(_, ms, passes, _)| ms + passes).collect();
    sums.sort_by(f32::total_cmp);
    let (median, dearest) = (sums[sums.len() / 2], sums[sums.len() - 1]);
    println!("{what}: median {median} ms, dearest {dearest} ms, moved {moved}");
    if median > PERIOD {
        assert!(moved, "{what}: {median} ms a frame never left the ceiling");
    }
    if dearest < PERIOD * (1.0 - oag_present::drs::RESIDUAL_SHARE) {
        assert!(!moved, "{what}: {dearest} ms at most moved the scale");
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_split_views_share_one_scale() {
    for stereo in [false, true] {
        a_split_is_fed_its_views("pulse-psp-eu.chd", "Wipeout Pulse (PSP)", stereo);
    }
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_split_views_share_one_scale() {
    for stereo in [false, true] {
        a_split_is_fed_its_views("hdfury-ps3-eu-dec.iso", "Wipeout HD (PS3)", stereo);
    }
}

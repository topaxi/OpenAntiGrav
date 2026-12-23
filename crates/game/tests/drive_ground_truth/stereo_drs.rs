//! Dynamic resolution in 3D through the window's own draw
//! (`docs/rendering/dynamic-resolution.md`, "Stereo 3D"): the controller is fed both eyes of one
//! frame, and both eyes are drawn at the one extent it picks, the frame it changes on included.

use std::path::Path;

use oag_texture::replacer::decode_png;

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

//! Dynamic resolution in 3D through the window's own draw
//! (`docs/rendering/dynamic-resolution.md`, "Stereo 3D"): the controller is fed both eyes of one
//! frame, and both eyes are drawn at the one extent it picks, the frame it changes on included.

use std::path::Path;

use oag_texture::replacer::decode_png;

/// Frames drawn in a row once the race runs: past the controller's first steps down.
const FRAMES: usize = 40;

/// Milliseconds of the budget at `target_fps = 480`, the tightest there is.
const PERIOD: f32 = 1000.0 / 480.0;

/// The eyes are not byte equal under FSR 3 at `3D Power` 0 on some runs, a handful of pixels, at
/// a fixed scale too (`docs/rendering/dynamic-resolution.md`, "Stereo 3D"). Eyes drawn at two
/// extents differ in hundreds of thousands.
pub(super) const FSR3_NOISE: usize = 200;

/// Differing pixels between the two halves of a side-by-side picture.
fn halves_differ(path: &Path) -> usize {
    let image = decode_png(&std::fs::read(path).expect("a screenshot")).expect("a PNG");
    let half = image.width as usize / 2;
    image
        .rgba
        .chunks_exact(image.width as usize * 4)
        .map(|row| {
            row[..half * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .zip(row[half * 4..half * 8].as_chunks::<4>().0)
                .filter(|(left, right)| left != right)
                .count()
        })
        .sum()
}

/// One frame's `left ms`, `right ms`, `fed ms` and the extent drawn when it was fed.
fn fed(line: &str) -> Option<([f32; 3], String)> {
    let (_, rest) = line.split_once("dynamic resolution, 3D: frame ")?;
    let number =
        |after: &str| -> Option<f32> { rest.split_once(after)?.1.split(' ').next()?.parse().ok() };
    let extent = rest.split_once("now drawing ")?.1.trim().to_string();
    Some((
        [number("left ")?, number("right ")?, number("fed ")?],
        extent,
    ))
}

/// A 3D race of `name` under the tightest budget there is, at `3D Power` 0.
fn eyes_hold_one_extent(name: &str, profile: &str, reconstruction: &str) {
    let Some(image) = oag_testdata::image(name) else {
        return;
    };
    // At 100 all but HD under FSR 3 can cost less than the budget, which leaves the controller
    // nothing to do.
    let scale = if name.starts_with("hdfury") && reconstruction == "fsr3" {
        100
    } else {
        200
    };
    let scratch = oag_testdata::scratch::dir(&format!("drive-stereo-drs-{reconstruction}"));
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config dir");
    std::fs::write(
        config.join("settings.toml"),
        format!(
            "[display]\nframe_limit = \"unlimited\"\n\n\
             [render_profiles.\"{profile}\"]\ntarget_fps = \"480\"\nminimum_resolution = 50\n\
             render_scale = {scale}\n"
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
    let script = format!(
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker; press cross; until screen.id=ship-select; press cross; \
         until stage=race within 6000; until sim_tick=200 within 6000; {frames}quit"
    );
    let mods = scratch.join("no-mods");
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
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
    let allowed = if reconstruction == "fsr3" {
        FSR3_NOISE
    } else {
        0
    };
    assert!(
        run.output.status.success(),
        "{what}: {}",
        run.why_not_success()
    );
    for at in 0..FRAMES {
        let path = shots.join(format!("{at}.png"));
        let differing = halves_differ(&path);
        assert!(
            differing <= allowed,
            "{what}: frame {at}, {differing} pixels"
        );
    }
    let log = String::from_utf8_lossy(&run.output.stderr);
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
    for ([left, right, total], _) in &lines {
        assert!(*left > 0.0 && *right > 0.0, "{what}: one eye only");
        assert!(
            (left + right - total).abs() < 0.01,
            "{what}: {left} + {right} != {total}"
        );
    }
    // A fast GPU draws even this inside the budget, and then the scale must hold instead.
    let first = &lines[0].1;
    let moved = lines.iter().any(|(_, extent)| extent != first);
    let mut sums: Vec<f32> = lines.iter().map(|(costs, _)| costs[2]).collect();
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

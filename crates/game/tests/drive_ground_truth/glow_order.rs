//! Where the PSP bloom's composite lands against the HUD, through the window's own draw and
//! through a headless capture: under it on Pure, over it on Pulse
//! (`Looks::bloom_under_hud`, listed by the frame plan;
//! `docs/ghidra/functions/psp-pulse-usa/bloom.md`, "The bloom draws over the HUD").
//!
//! A picture's solid HUD pixels are the ones several frames of a race agree on while the
//! camera moves, read with the bloom off. With the bloom on, the glow changes none of them
//! where it lands under the HUD and many where it lands over it.

use std::path::{Path, PathBuf};

use oag_texture::replacer::{Image, decode_png};

/// A title, its render profile, and where its glow reaches the HUD on each path.
struct Case {
    image: &'static str,
    profile: &'static str,
    under_hud: bool,
    /// The window's frame, in holds of [`HOLD`] ticks from the grid.
    window: usize,
    /// The capture's frame, in ticks.
    capture: u32,
}

const PURE: Case = Case {
    image: "pure-psp-eu.chd",
    profile: "Wipeout Pure (PSP)",
    under_hud: true,
    window: 27,
    capture: 1000,
};

const PULSE: Case = Case {
    image: "pulse-psp-eu.chd",
    profile: "Wipeout Pulse (PSP)",
    under_hud: false,
    window: 8,
    capture: 420,
};

const HOLD: u32 = 40;
/// The window frames that make the HUD mask.
const WINDOW_STILLS: [usize; 5] = [3, 9, 15, 21, 27];
/// The capture ticks that make the HUD mask.
const CAPTURE_STILLS: [u32; 3] = [540, 660, 780];

fn read(path: &Path) -> Image {
    decode_png(&std::fs::read(path).expect("a screenshot")).expect("a PNG")
}

fn pixels(image: &Image) -> &[[u8; 4]] {
    image.rgba.as_chunks::<4>().0
}

/// The solid HUD pixels of `stills`, and how many of them `on` changed against `off`.
fn check(case: &Case, path: &str, stills: &[Image], on: &Image, off: &Image) {
    let first = pixels(&stills[0]);
    let hud: Vec<usize> = (0..first.len())
        .filter(|&at| {
            let pixel = first[at];
            pixel[..3].iter().any(|&c| c > 40)
                && pixels(off)[at] == pixel
                && stills.iter().all(|still| pixels(still)[at] == pixel)
        })
        .collect();
    assert!(
        hud.len() > 1000,
        "{} {path}: only {} solid HUD pixels, so nothing is compared",
        case.image,
        hud.len()
    );
    assert!(
        pixels(on) != pixels(off),
        "{} {path}: no glow in the frame",
        case.image
    );
    let changed = hud
        .iter()
        .filter(|&&at| {
            let (on, off) = (pixels(on)[at], pixels(off)[at]);
            (0..3)
                .map(|c| u32::from(on[c].abs_diff(off[c])))
                .sum::<u32>()
                > 12
        })
        .count();
    if case.under_hud {
        assert_eq!(
            changed, 0,
            "{} {path}: the glow is drawn over the HUD",
            case.image
        );
    } else {
        assert!(
            changed > 100,
            "{} {path}: the glow is not drawn over the HUD ({changed} pixels)",
            case.image
        );
    }
}

/// A front-end race on the window's draw path, a screenshot after each listed hold.
fn window_frames(image: &Path, case: &Case, bloom: &str) -> Vec<(usize, Image)> {
    let scratch = oag_testdata::scratch::dir("drive-glow-order");
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config dir");
    std::fs::write(
        config.join("settings.toml"),
        format!(
            "[display]\nwindow_size = \"1280x720\"\n[render_profiles.\"{}\"]\n\
             bloom = \"{bloom}\"\ntarget_fps = \"off\"\n",
            case.profile
        ),
    )
    .expect("a profile");
    let mut wanted = WINDOW_STILLS.to_vec();
    wanted.push(case.window);
    wanted.sort_unstable();
    wanted.dedup();
    let shots: Vec<(usize, PathBuf)> = wanted
        .iter()
        .map(|&at| (at, scratch.join(format!("{at}.png"))))
        .collect();
    let holds: String = (1..=*wanted.last().expect("a frame"))
        .map(|at| {
            let shot = shots
                .iter()
                .find(|(wanted, _)| *wanted == at)
                .map_or_else(String::new, |(_, path)| {
                    format!("screenshot {}; ", path.display())
                });
            format!("hold cross {HOLD}; {shot}")
        })
        .collect();
    let script = format!(
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker; press cross; until screen.id=ship-select; press cross; \
         until stage=race within 6000; {holds}quit"
    );
    let mods = scratch.join("no-mods");
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        image,
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(
        run.output.status.success(),
        "{}: {}",
        case.image,
        run.why_not_success()
    );
    shots.iter().map(|(at, path)| (*at, read(path))).collect()
}

fn through_the_window(case: &Case) {
    let Some(image) = oag_testdata::image(case.image) else {
        return;
    };
    let on = window_frames(&image, case, "original");
    let off = window_frames(&image, case, "off");
    let frame = |frames: &[(usize, Image)], at: usize| -> Image {
        let (_, image) = frames.iter().find(|(n, _)| *n == at).expect("shot");
        Image {
            width: image.width,
            height: image.height,
            rgba: image.rgba.clone(),
        }
    };
    let stills: Vec<Image> = WINDOW_STILLS.iter().map(|&at| frame(&off, at)).collect();
    check(
        case,
        "window",
        &stills,
        &frame(&on, case.window),
        &frame(&off, case.window),
    );
}

fn capture_frame(image: &Path, case: &Case, tick: u32, bloom: &str) -> Image {
    let scratch = oag_testdata::scratch::dir("capture-glow-order");
    let shot = scratch.join("shot.png");
    let output = super::game_binary()
        .arg(image)
        .args(["--race", "--no-audio", "--no-effects", "--seed", "7"])
        .args(["--hold", "cross", "--bloom", bloom])
        .args(["--ticks", &tick.to_string()])
        .arg("--screenshot")
        .arg(&shot)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_MODS", scratch.join("no-mods"))
        .env("OAG_TRACKS", scratch.join("no-tracks"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("running oag-game");
    assert!(
        output.status.success(),
        "{}: {}",
        case.image,
        String::from_utf8_lossy(&output.stderr)
    );
    read(&shot)
}

fn through_a_capture(case: &Case) {
    let Some(image) = oag_testdata::image(case.image) else {
        return;
    };
    let stills: Vec<Image> = CAPTURE_STILLS
        .iter()
        .map(|&tick| capture_frame(&image, case, tick, "off"))
        .collect();
    let on = capture_frame(&image, case, case.capture, "original");
    let off = capture_frame(&image, case, case.capture, "off");
    check(case, "capture", &stills, &on, &off);
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_lands_its_glow_under_the_hud_in_the_window() {
    through_the_window(&PURE);
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_lands_its_glow_over_the_hud_in_the_window() {
    through_the_window(&PULSE);
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_lands_its_glow_under_the_hud_in_a_capture() {
    through_a_capture(&PURE);
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_lands_its_glow_over_the_hud_in_a_capture() {
    through_a_capture(&PULSE);
}

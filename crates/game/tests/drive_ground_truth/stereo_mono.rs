//! A stereo eye against the mono picture at `3D Power` 0, through the window's own draw
//! (`docs/rendering/stereo.md`, "An eye against the mono picture"). The two runs have to be the
//! same race drawn under the same conditions, which takes three things:
//!
//! - frame-packed in a window of 1280x1470, so an eye is 1280x720 on screen unscaled;
//! - one menu frame drawn before the race loads: `--drive` draws only what a screenshot asks
//!   for, and a load's warm-up frame drawn before any other takes the window's size rather than
//!   the eye's, which HD's exposure then starts from;
//! - the circuit's blended list sorted by depth in both, as 3D draws Pulse and Pure.

use std::path::Path;

use oag_texture::replacer::{Image, decode_png};

use super::run::Run;
use super::stereo_block::{Apart, Found, repeated_once, told};

const FRAMES: usize = 3;

/// From a boot to the race page and from there to the grid.
type Route = (&'static str, &'static str);

/// A title with a race box on its main menu.
const RACEBOX: Route = (
    "boot; select racebox; press cross; until page=race",
    "select launch_race; press cross; until screen=picker; press cross; \
     until screen.id=ship-select; press cross; until stage=race within 6000",
);

/// The run's own guard and its screenshots: the pictures are kept on a failure only while the
/// guard is held across the assertion.
fn frames(
    image: &Path,
    tag: &str,
    profile: &str,
    (reconstruction, (to_race_page, to_grid)): (&str, Route),
    stereo: bool,
) -> (Run, Vec<Image>) {
    let scratch = oag_testdata::scratch::dir(tag);
    let config = scratch.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config dir");
    let window = if stereo { "1280x1470" } else { "1280x720" };
    std::fs::write(
        config.join("settings.toml"),
        format!(
            "[display]\nwindow_size = \"{window}\"\n[render_profiles.\"{profile}\"]\n\
             target_fps = \"off\"\nscenery_sort = \"depth\"\n"
        ),
    )
    .expect("a profile");
    let path = |name: &str| scratch.join(format!("{name}.png"));
    let race: String = (0..FRAMES)
        .map(|at| format!("ticks 1; screenshot {}; ", path(&at.to_string()).display()))
        .collect();
    let script = format!(
        "{to_race_page}; screenshot {}; {to_grid}; until sim_tick=200 within 6000; {race}quit",
        path("menu").display()
    );
    let mods = scratch.join("no-mods");
    let mut env = vec![("OAG_MODS", mods.to_str().expect("a path").to_string())];
    if stereo {
        env.push(("OAG_STEREO", "frame-packed".to_string()));
        env.push(("OAG_STEREO_POWER", "0".to_string()));
    }
    let env: Vec<_> = env
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let shots: Vec<_> = (0..FRAMES).map(|at| path(&at.to_string())).collect();
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        image,
        &script,
        None,
        &env,
        &["--reconstruction", reconstruction],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(
        run.output.status.success(),
        "{tag}: {}",
        run.why_not_success()
    );
    let images = shots
        .iter()
        .map(|shot| decode_png(&std::fs::read(shot).expect("a screenshot")).expect("a PNG"))
        .collect();
    (run, images)
}

/// How the eye in the 720 rows of `packed` from `top` differs from `mono`.
fn differing(mono: &Image, packed: &Image, top: usize) -> Option<Apart> {
    assert_eq!((mono.width, mono.height), (1280, 720));
    assert_eq!((packed.width, packed.height), (1280, 1470));
    let row = 1280 * 4;
    Apart::of(
        mono.rgba
            .chunks_exact(row)
            .zip(packed.rgba[top * row..].chunks_exact(row)),
    )
}

fn each_eye_is_the_mono_picture(name: &str, profile: &str) {
    let Some(image) = oag_testdata::image(name) else {
        return;
    };
    eyes_are_the_mono_picture(&image, (name, profile), RACEBOX);
}

fn eyes_are_the_mono_picture(image: &Path, (name, profile): (&str, &str), route: Route) {
    for reconstruction in ["fsr3", "fsr1"] {
        let what = format!("{name}, {reconstruction}");
        let (_, wrong, _kept) = repeated_once(&what, || {
            let tag = format!("drive-stereo-mono-{reconstruction}");
            let (mono_run, mono) = frames(image, &tag, profile, (reconstruction, route), false);
            let (packed_run, packed) = frames(image, &tag, profile, (reconstruction, route), true);
            // Both eyes of every frame, because a spot in both is the mono picture's own.
            let wrong: Found = mono
                .iter()
                .zip(&packed)
                .enumerate()
                .flat_map(|(at, (mono, packed))| {
                    [("left", 0), ("right", 750)].map(|(eye, top)| {
                        Some((format!("frame {at}, {eye}"), differing(mono, packed, top)?))
                    })
                })
                .flatten()
                .collect();
            (packed_run.stderr(), wrong, (mono_run, packed_run))
        });
        assert!(wrong.is_empty(), "{what}:\n{}", told(&wrong));
    }
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_eyes_are_the_mono_picture_at_zero_power() {
    each_eye_is_the_mono_picture("hdfury-ps3-eu-dec.iso", "Wipeout HD (PS3)");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_eyes_are_the_mono_picture_at_zero_power() {
    each_eye_is_the_mono_picture("pulse-psp-eu.chd", "Wipeout Pulse (PSP)");
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_eyes_are_the_mono_picture_at_zero_power() {
    each_eye_is_the_mono_picture("pure-psp-eu.chd", "Wipeout Pure (PSP)");
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn omega_eyes_are_the_mono_picture_at_zero_power() {
    let Some(image) = super::omega() else { return };
    let profile = "Wipeout: Omega Collection (PS4)";
    eyes_are_the_mono_picture(&image, ("omega", profile), RACEBOX);
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn vita_2048_eyes_are_the_mono_picture_at_zero_power() {
    let Some(image) = super::destroyed_race::vita() else {
        return;
    };
    eyes_are_the_mono_picture(
        &image,
        ("2048", "Wipeout 2048 (Vita)"),
        (
            super::stereo_modern::VITA_TO_THE_RACE_PAGE,
            super::stereo_modern::VITA_TO_THE_GRID,
        ),
    );
}

//! A packed 3D eye is drawn with its slot's pixels alone (`docs/rendering/stereo.md`, "A packed
//! eye has its slot's pixels"), and still shows the picture 2D shows: its camera, its exposure,
//! its menu backdrop and its HUD at the same places.

use std::path::Path;

use oag_texture::replacer::Image;

use super::stereo::shot;

/// Cells the pictures are averaged into, across and down.
const CELLS: (usize, usize) = (48, 27);

/// The mean grey of each cell of the part of `image` inside `x, y, width, height`.
fn cells(image: &Image, (x, y, w, h): (usize, usize, usize, usize)) -> Vec<f64> {
    let mut out = Vec::with_capacity(CELLS.0 * CELLS.1);
    for row in 0..CELLS.1 {
        for column in 0..CELLS.0 {
            let across = x + column * w / CELLS.0..x + (column + 1) * w / CELLS.0;
            let down = y + row * h / CELLS.1..y + (row + 1) * h / CELLS.1;
            let count = across.len() * down.len();
            let mut sum = 0.0;
            for line in down {
                for at in across.clone() {
                    let texel = (line * image.width as usize + at) * 4;
                    let rgb = &image.rgba[texel..texel + 3];
                    sum += rgb.iter().map(|&c| f64::from(c)).sum::<f64>() / 3.0;
                }
            }
            out.push(sum / count as f64);
        }
    }
    out
}

/// The mean over the cells of how far `eye` is from `whole`, in grey levels, and the mean level
/// of each.
fn apart(whole: &[f64], eye: &[f64]) -> (f64, f64, f64) {
    let mean = |cells: &[f64]| cells.iter().sum::<f64>() / cells.len() as f64;
    let off: Vec<f64> = whole.iter().zip(eye).map(|(a, b)| (a - b).abs()).collect();
    (mean(&off), mean(whole), mean(eye))
}

/// The main menu, the race at tick 400 and its pause screen of `image`, in 2D and in each
/// packing at `3D DEPTH` 0. `to_a_race` shoots `{menu}` on its way.
fn a_packed_eye_shows_the_2d_picture(image: &Path, name: &str, to_a_race: &str) {
    let dir = oag_testdata::scratch::dir(&format!("drive-stereo-slot-{name}"));
    let mods = dir.join("no-mods");
    let mods = mods.to_str().expect("a path");
    let at = |mode: &str, screen: &str| dir.join(format!("{mode}-{screen}.png"));
    for mode in ["off", "side-by-side", "top-bottom"] {
        let script = format!(
            "{}; until sim_tick=400 within 6000; screenshot {}; escape; ticks 60; screenshot {}",
            to_a_race.replace("{menu}", at(mode, "menu").to_str().expect("a path")),
            at(mode, "race").display(),
            at(mode, "pause").display(),
        );
        let mut env = vec![("OAG_MODS", mods)];
        if mode != "off" {
            env.extend([("OAG_STEREO", mode), ("OAG_STEREO_POWER", "0")]);
        }
        let run = super::drive_with(image, &format!("slot-{name}-{mode}"), &script, None, &env);
        assert!(
            run.output.status.success(),
            "{name} {mode}: {}",
            run.why_not_success()
        );
    }
    for screen in ["menu", "race", "pause"] {
        let whole = shot(&at("off", screen));
        let (w, h) = (whole.width as usize, whole.height as usize);
        let whole = cells(&whole, (0, 0, w, h));
        for (mode, eye) in [
            ("side-by-side", (0, 0, w / 2, h)),
            ("top-bottom", (0, 0, w, h / 2)),
        ] {
            let packed = shot(&at(mode, screen));
            let (off, level, eye_level) = apart(&whole, &cells(&packed, eye));
            println!("{name} {screen} {mode}: {off:.2} apart, {level:.2} against {eye_level:.2}");
            assert!(
                off < 2.0,
                "{name} {screen}: a {mode} eye is {off:.2} from 2D"
            );
        }
    }
}

/// From a boot to the grid on a title with a race box on its main menu.
const RACEBOX: &str = "boot; ticks 30; screenshot {menu}; select racebox; press cross; \
    until page=race; select launch_race; press cross; until screen=picker within 600; \
    press cross; until screen.id=ship-select; press cross; until stage=race within 6000";

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn an_hd_eye_in_its_slot_is_the_2d_picture() {
    let Some(image) = super::hd() else { return };
    a_packed_eye_shows_the_2d_picture(&image, "hd", RACEBOX);
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_eye_in_its_slot_is_the_2d_picture() {
    let Some(image) = super::omega() else { return };
    a_packed_eye_shows_the_2d_picture(&image, "omega", RACEBOX);
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_eye_in_its_slot_is_the_2d_picture() {
    let Some(image) = super::pulse() else { return };
    a_packed_eye_shows_the_2d_picture(&image, "pulse", RACEBOX);
}

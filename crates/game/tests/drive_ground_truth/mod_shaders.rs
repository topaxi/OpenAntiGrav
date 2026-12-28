//! MOD SHADERS from a race's pause menu reaches the race that is already running
//! (`docs/architecture/wasm-extensions/mod-shaders.md`, "MOD SHADERS"). Three frames of one
//! held tick under the pause menu: on, off, on again.

use std::path::Path;

use oag_texture::replacer::{Image, decode_png};

use super::{drive_with, official_remix, pulse};

/// Pixels that differ over the hologram sign beside the pause menu's header, and the box's size.
fn sign_changes(a: &Image, b: &Image) -> (usize, usize) {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let (width, height) = (a.width as usize, a.height as usize);
    let (left, right) = (width * 52 / 100, width * 76 / 100);
    let (top, bottom) = (height * 5 / 100, height * 25 / 100);
    let changed = (top..bottom)
        .flat_map(|y| (left..right).map(move |x| (y * width + x) * 4))
        .filter(|&at| (at..at + 3).any(|c| a.rgba[c].abs_diff(b.rgba[c]) > 4))
        .count();
    (changed, (right - left) * (bottom - top))
}

/// Into the pause menu's graphics page, turn the row once, and back to the pause menu.
const TURN: &str = "select pause_options; press cross; ticks 30; select GRAPHICS; press cross; \
     until page=graphics; select graphics.mod_shaders; press right; press circle; ticks 40; \
     press circle; ticks 40; until page=pause";

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mod_shaders_row_switches_the_race_already_running() {
    let Some(image) = pulse() else {
        return;
    };
    if !official_remix() {
        return;
    }
    let mods = oag_testdata::scratch::dir("drive-mod-shaders-mods");
    let shots = oag_testdata::scratch::dir("drive-mod-shaders-shots");
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods");
    for (name, from) in [
        ("remix", "official/remix"),
        ("hologram", "examples/hologram"),
    ] {
        std::os::unix::fs::symlink(assets.join(from), mods.join(name)).expect("a mod link");
    }
    let shot = |name: &str| shots.join(format!("{name}.png"));
    let script = format!(
        "boot; select remix; press cross; until page=oag.remix/remix; \
         set mod.oag.remix.track_title=CUSTOM; set mod.oag.remix.track=hologram.track.toml; \
         select launch_remix; press cross; until stage=race within 3000; \
         until sim_tick=300 within 3000; press start; until page=pause; ticks 40; \
         screenshot {}; {TURN}; ticks 40; screenshot {}; {TURN}; ticks 40; screenshot {}",
        shot("on").display(),
        shot("off").display(),
        shot("again").display(),
    );
    let run = drive_with(
        &image,
        "mod-shaders",
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let read = |name: &str| decode_png(&std::fs::read(shot(name)).expect(name)).expect("a PNG");
    let (on, off, again) = (read("on"), read("off"), read("again"));
    // Under the pause menu's dimming the frames of one held tick are the same to the pixel
    // where nothing was switched, so a small floor tells them apart.
    let (changed, pixels) = sign_changes(&on, &off);
    assert!(
        changed * 50 > pixels,
        "off changes the sign: {changed} of {pixels}"
    );
    let (changed, pixels) = sign_changes(&on, &again);
    assert!(
        changed * 500 < pixels,
        "on again restores it: {changed} of {pixels}"
    );
}

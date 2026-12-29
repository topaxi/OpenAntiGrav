//! MOD SHADERS (`docs/architecture/wasm-extensions/mod-shaders.md`, "MOD SHADERS"): the row is
//! there only while a mod that is on has a shader, and from a race's pause menu it reaches the
//! race that is already running.

use std::path::Path;

use oag_texture::replacer::{Image, decode_png};

use super::{drive_with, official_remix, pulse, text};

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

/// A mods folder of the official RACE REMIX and the hologram example, the mod with a shader.
fn mods_folder(label: &str) -> oag_testdata::scratch::TempDir {
    let mods = oag_testdata::scratch::dir(label);
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods");
    for (name, from) in [
        ("remix", "official/remix"),
        ("hologram", "examples/hologram"),
    ] {
        std::os::unix::fs::symlink(assets.join(from), mods.join(name)).expect("a mod link");
    }
    mods
}

/// Into the pause menu's effects page, turn the row once, and back to the pause menu.
const TURN: &str = "select pause_options; press cross; ticks 30; select GRAPHICS; press cross; \
     until page=graphics; select EFFECTS; press cross; until page=effects; \
     select graphics.mod_shaders; press right; press circle; ticks 40; press circle; ticks 40; \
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
    let mods = mods_folder("drive-mod-shaders-mods");
    let shots = oag_testdata::scratch::dir("drive-mod-shaders-shots");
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

/// The row follows the MODS list without a restart, and keeps what it was set to.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mod_shaders_row_is_there_only_while_a_mod_with_a_shader_is_on() {
    let Some(image) = pulse() else {
        return;
    };
    if !official_remix() {
        return;
    }
    let mods = mods_folder("drive-mod-shaders-row-mods");
    let graphics = "select OPTIONS; press cross; until page=options; select GRAPHICS; \
         press cross; until page=graphics; select EFFECTS; press cross; until page=effects";
    let back = "press circle; until page=graphics; press circle; until page=options; press circle; until page=main";
    let toggle = "select mods; press cross; until page=mods; select oag.hologram; \
         press square; ticks 5; press circle; until page=main";
    let script = format!(
        "boot; {graphics}; expect rows=\"MOD SHADERS\"; select graphics.mod_shaders; \
         press right; ticks 5; {back}; {toggle}; {graphics}; \
         expect rows!=\"MOD SHADERS\"; {back}; {toggle}; {graphics}; \
         expect rows=\"MOD SHADERS\""
    );
    let run = drive_with(
        &image,
        "mod-shaders-row",
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let rows = run.last()["screen"]["rows"].as_array().expect("rows");
    let row = rows
        .iter()
        .find(|row| text(row, &["setting"]) == Some("graphics.mod_shaders"))
        .expect("the row");
    assert_eq!(text(row, &["value"]), Some("off"), "kept while hidden");
}

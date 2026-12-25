//! A mod's `oag-textures.toml` switched on or off on the MODS page changes the Ship Select
//! craft and the front end's own pictures at once (ADR-0135).

use std::path::{Path, PathBuf};

use super::{drive_with, pulse};

const ID: &str = "test.marked-pictures";

/// The craft's part of the frame and the title bar's, as fractions of its size.
const CRAFT: [f32; 4] = [0.10, 0.24, 0.48, 0.58];
const TITLE_BAR: [f32; 4] = [0.05, 0.01, 0.50, 0.08];

const OPEN: &str = "select racebox; press cross; until page=race; select launch_race; \
                    press cross; until screen.id=track-select; until opening_reads=landed; ticks 30; press cross; \
                    until screen.id=ship-select; ticks 400";
const LEAVE: &str = "press circle; until screen.id=track-select; press circle; \
                     until page=race; press circle; until page=main; ticks 200";

/// A mod folder that paints the Assegai's skin and the front end's sheet one flat magenta.
fn write_mod(base: &Path) {
    let dir = base.join("marked");
    std::fs::create_dir_all(dir.join("art")).unwrap();
    std::fs::write(
        dir.join("oag-mod.toml"),
        format!(
            "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\"\nversion = \"1.0.0\"\n\
             [mod]\nid = \"{ID}\"\nname = \"Marked\"\nversion = \"1.0.0\"\nauthors = [\"test\"]\nlicense = \"MIT\"\ndescription = \"marked\"\n"
        ),
    )
    .unwrap();
    let mut names = vec!["data/fe/images/pulse_assets".to_string()];
    for n in 1..=3 {
        names.push(format!("data/ships/assegai/textures/texture{n}"));
    }
    let lines: String = names
        .iter()
        .map(|n| format!("\"{n}\" = \"art/mark.png\"\n"))
        .collect();
    std::fs::write(
        dir.join("oag-textures.toml"),
        format!(
            "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd\"\nversion = \"1.0.0\"\n[wipeout-pulse]\n{lines}"
        ),
    )
    .unwrap();
    let rgba: Vec<u8> = [255, 0, 255, 255].repeat(256 * 256);
    std::fs::write(
        dir.join("art/mark.png"),
        oag_texture::png::encode_rgba(256, 256, &rgba),
    )
    .unwrap();
}

/// The share of the pixels inside `part` that are the mark's magenta, or near it under light.
fn magenta(path: &Path, part: [f32; 4]) -> f32 {
    let image = oag_texture::replacer::decode_png(&std::fs::read(path).expect("a screenshot"))
        .expect("a PNG");
    let [x0, y0, x1, y1] = [
        (part[0], image.width),
        (part[1], image.height),
        (part[2], image.width),
        (part[3], image.height),
    ]
    .map(|(f, side)| (f * side as f32) as usize);
    let (mut marked, mut all) = (0, 0);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = &image.rgba[(y * image.width as usize + x) * 4..][..4];
            all += 1;
            marked += u32::from(p[0] > 100 && p[2] > 100 && p[1] < p[0] / 4);
        }
    }
    marked as f32 / all as f32
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mods_page_switches_a_texture_files_pictures_at_once() {
    let Some(image) = pulse() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("drive-texture-file");
    let mods = shots.join("mods");
    write_mod(&mods);
    let names = ["on", "off", "again"];
    let [on, off, again]: [PathBuf; 3] = names.map(|name| shots.join(format!("{name}.png")));
    let switch = |to: &str| {
        format!(
            "select mods; press cross; until page=mods; select {ID}; press cross; \
             until page=mod_detail; set mods.enabled={to}; ticks 200; press circle; \
             until page=mods; press circle; until page=main; ticks 200"
        )
    };
    let script = format!(
        "boot; until stage=menu within 3000; ticks 200; {OPEN}; screenshot {}; {LEAVE}; {}; \
         {OPEN}; screenshot {}; {LEAVE}; {}; {OPEN}; screenshot {}",
        on.display(),
        switch("off"),
        off.display(),
        switch("on"),
        again.display(),
    );
    let run = drive_with(
        &image,
        "texture-file",
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("utf-8"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    for (shot, marked) in [(&on, true), (&off, false), (&again, true)] {
        let (craft, bar) = (magenta(shot, CRAFT), magenta(shot, TITLE_BAR));
        if marked {
            assert!(
                craft > 0.05 && bar > 0.5,
                "{}: {craft} {bar}",
                shot.display()
            );
        } else {
            assert!(
                craft < 0.005 && bar < 0.005,
                "{}: {craft} {bar}",
                shot.display()
            );
        }
    }
}

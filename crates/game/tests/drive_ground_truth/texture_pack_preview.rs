//! A texture pack switched on or off on the MODS page changes the Ship Select craft at once,
//! including the read a selection screen had made ahead of the tap.

use std::path::{Path, PathBuf};

use super::{drive_with, pulse};

const ID: &str = "ppsspp.wipeout-pulse-upscale-version";

/// The part of the frame the craft stands in, as fractions of its size: no front-end art or
/// face the pack also changes reaches into it.
const CRAFT: [f32; 4] = [0.10, 0.24, 0.48, 0.58];

const OPEN: &str = "select racebox; press cross; until page=race; select launch_race; \
                    press cross; until screen.id=track-select; until opening_reads=landed; ticks 30; press cross; \
                    until screen.id=ship-select; ticks 400";
const LEAVE: &str = "press circle; until screen.id=track-select; press circle; \
                     until page=race; press circle; until page=main; ticks 200";

fn craft(path: &Path) -> Vec<u8> {
    let image = oag_texture::replacer::decode_png(&std::fs::read(path).expect("a screenshot"))
        .expect("a PNG");
    let [x0, y0, x1, y1] = [
        (CRAFT[0], image.width),
        (CRAFT[1], image.height),
        (CRAFT[2], image.width),
        (CRAFT[3], image.height),
    ]
    .map(|(f, side)| (f * side as f32) as usize);
    (y0..y1)
        .flat_map(|y| {
            let row = y * image.width as usize * 4;
            image.rgba[row + x0 * 4..row + x1 * 4].to_vec()
        })
        .collect()
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count()
}

#[test]
#[ignore = "needs a disc image in data/images/ and the Pulse pack (just fetch-texture-packs)"]
fn the_mods_page_switches_the_ship_select_crafts_textures_at_once() {
    let Some(image) = pulse() else {
        return;
    };
    let pack = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/texture-packs/WipEout-Pulse-Upscale-Version/textures.ini");
    if !pack.is_file() {
        eprintln!(
            "skipped: {} is absent (just fetch-texture-packs)",
            pack.display()
        );
        return;
    }
    let shots = oag_testdata::scratch::dir("drive-pack-preview");
    let [never, on, off]: [PathBuf; 3] =
        ["never", "on", "off"].map(|name| shots.join(format!("{name}.png")));
    let switch = |to: &str| {
        format!(
            "select mods; press cross; until page=mods; select {ID}; press cross; \
             until page=mod_detail; set mods.enabled={to}; ticks 200; press circle; \
             until page=mods; press circle; until page=main; ticks 200"
        )
    };
    let boot = "boot; until stage=menu within 3000; ticks 200";
    for (tag, script) in [
        (
            "pack-preview-never",
            format!("{boot}; {OPEN}; screenshot {}", never.display()),
        ),
        (
            "pack-preview-switched",
            format!(
                "{boot}; {}; {OPEN}; screenshot {}; {LEAVE}; {}; {OPEN}; screenshot {}",
                switch("on"),
                on.display(),
                switch("off"),
                off.display()
            ),
        ),
    ] {
        let run = drive_with(&image, tag, &script, None, &[]);
        assert!(run.output.status.success(), "{}", run.why_not_success());
    }
    let (never, on, off) = (craft(&never), craft(&on), craft(&off));
    let pixels = never.len() / 4;
    assert!(
        differing(&never, &on) > pixels / 50,
        "switched on, the craft draws the pack: {} of {pixels} pixels differ",
        differing(&never, &on)
    );
    assert_eq!(
        differing(&never, &off),
        0,
        "switched off, the craft draws the disc's own again"
    );
}

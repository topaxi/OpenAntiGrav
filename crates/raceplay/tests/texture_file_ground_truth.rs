//! A mod's `oag-textures.toml` reaches the models a disc draws, by the names the disc uses
//! (ADR-0135).
//!
//! **`#[ignore]`d and never run in CI.** Needs `pulse-psp-eu.chd`, `pulse-ps2-eu.chd` and
//! `pure-psp-eu.chd` in `data/images/`; skips a title whose image is absent.

use std::sync::Arc;

use oag_assets::Archives;
use oag_mesh::mesh::{self, Model};
use oag_mod::texture_file::{self, For};
use oag_texture::replacer::{self, Files, Replacements};

/// A width no disc picture has, so a slot that wears it wears the mod's.
const MARK: u32 = 320;

struct Marked(Vec<u8>);

impl Files for Marked {
    fn read(&self, _name: &str) -> Option<Vec<u8>> {
        Some(self.0.clone())
    }
}

/// Puts a texture file naming `names` on, as a mod on `platform` gives it.
fn switch_on(title: &str, platform: &str, names: &[&str]) {
    let mut text = String::from(
        "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd\"\nversion = \"1.0.0\"\n",
    );
    text.push_str(&format!("[{title}]\n"));
    for name in names {
        text.push_str(&format!("\"{name}\" = \"art/mark.png\"\n"));
    }
    let disc = For {
        title,
        platform: Some(platform),
    };
    let read = texture_file::parse(&text, disc, &|_| true).expect("a texture file");
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    let png = oag_texture::png::encode_rgba(MARK, MARK, &[200; (MARK * MARK * 4) as usize]);
    replacer::install(vec![Arc::new(Replacements::by_name(
        "marked",
        read.names,
        Box::new(Marked(png)),
    ))]);
}

fn marked(model: &Model) -> Vec<&str> {
    let mut labels: Vec<&str> = model
        .textures
        .iter()
        .flatten()
        .filter(|texture| texture.width == MARK)
        .map(|texture| texture.label.as_str())
        .collect();
    labels.sort_unstable();
    labels.dedup();
    labels
}

fn built(archives: &mut Archives, entry: &str) -> Model {
    let blob = archives.read_name(entry).expect("the model");
    let set = oag_livery::entry::ps2_texture_set(archives, entry)
        .filter(|_| archives.layout.platform == oag_assets::Platform::Ps2);
    mesh::build_with_textures(entry, &blob, set.as_ref()).expect("a model")
}

/// The disc's own build marks nothing, and the file marks exactly what it names.
fn check(
    archives: &mut Archives,
    title: &str,
    platform: &str,
    entry: &str,
    names: &[&str],
    labels: &[&str],
) {
    replacer::install(Vec::new());
    assert!(marked(&built(archives, entry)).is_empty());
    switch_on(title, platform, names);
    let model = built(archives, entry);
    replacer::install(Vec::new());
    assert_eq!(marked(&model), labels, "{title} {platform} {entry}");
}

#[test]
#[ignore = "needs pulse-psp-eu.chd"]
fn pulse_psp_draws_the_named_hull_picture() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("the disc");
    let ship = r"Data\Ships\Assegai\Ship.vex";
    check(
        &mut archives,
        "wipeout-pulse",
        "psp",
        ship,
        &["data/ships/assegai/textures/texture1"],
        &["texture1.tga"],
    );

    // `name@model` reaches that model's picture and no other's.
    switch_on(
        "wipeout-pulse",
        "psp",
        &["data/ships/assegai/textures/texture1@data/ships/assegai/ship_fe"],
    );
    assert!(marked(&built(&mut archives, ship)).is_empty());
    let menu = built(&mut archives, r"Data\Ships\Assegai\ship_FE.vex");
    assert_eq!(marked(&menu), ["texture1.tga"]);

    // `name:N` reaches block N of a skin file.
    let file = r"Data\Ships\Assegai\ship_alt.dat";
    switch_on("wipeout-pulse", "psp", &["data/ships/assegai/ship_alt:2"]);
    let mut hull = built(&mut archives, ship);
    let skin = oag_texture::ship_skin::parse(&archives.read_name(file).expect("the skin"))
        .expect("a skin file");
    mesh::ship_skin::apply(&mut hull, &skin, file);
    replacer::install(Vec::new());
    assert_eq!(marked(&hull), ["texture2.tga"]);
}

#[test]
#[ignore = "needs pulse-ps2-eu.chd"]
fn pulse_ps2_draws_the_named_hull_sheet() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("the disc");
    let ship = r"Data\Ships\Assegai\Ship.vex";
    let number = format!(
        "#{:08X}",
        oag_formats::wad::hash_name(r"Data\Ships\Assegai\Textures\ALL_Textures.pct")
    );
    for name in ["data/ships/assegai/textures/all_textures", &number] {
        check(
            &mut archives,
            "wipeout-pulse",
            "ps2",
            ship,
            &[name],
            &["ALL_Textures.tga"],
        );
    }
}

#[test]
#[ignore = "needs pure-psp-eu.chd"]
fn pure_draws_the_named_hull_picture() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let mut archives = oag_pure::open(&image.display().to_string()).expect("the disc");
    check(
        &mut archives,
        "wipeout-pure",
        "psp",
        r"Data\Ships\Assegai\Ship.vex",
        &["data/ships/assegai/textures/ass001_shinemap"],
        &["ass001_shinemap.tga"],
    );
}

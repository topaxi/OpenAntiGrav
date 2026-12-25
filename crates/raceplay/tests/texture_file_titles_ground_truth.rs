//! A mod's `oag-textures.toml` reaches a loaded race's hull and road on Wipeout HD/Fury, 2048
//! and the Omega Collection (ADR-0135).
//!
//! **`#[ignore]`d and never run in CI.** Needs the title's own image under `data/`; skips a
//! title whose image is absent.

use std::sync::Arc;

use oag_mesh::mesh::Model;
use oag_mod::texture_file::{self, For};
use oag_raceplay as race;
use oag_raceplay::texture_pack::Finder;
use oag_texture::replacer::{Files, Replacements};

/// A width no disc picture has, so a slot that wears it wears the mod's.
const MARK: u32 = 320;

struct Marked(Vec<u8>);

impl Files for Marked {
    fn read(&self, _name: &str) -> Option<Vec<u8>> {
        Some(self.0.clone())
    }
}

/// The race's finder for one texture file naming `names`, as a mod on `platform` gives it.
fn mod_naming(title: &str, platform: &str, names: &[&str]) -> Finder {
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
    Finder(Arc::new(move |_, _| {
        vec![Ok(Arc::new(Replacements::by_name(
            "marked",
            read.names.clone(),
            Box::new(Marked(png.clone())),
        )))]
    }))
}

fn marked(model: &Model) -> Vec<String> {
    let mut labels: Vec<String> = model
        .textures
        .iter()
        .flatten()
        .filter(|texture| texture.width == MARK)
        .map(|texture| texture.label.to_ascii_lowercase())
        .collect();
    labels.sort_unstable();
    labels.dedup();
    labels
}

fn load(source: &std::path::Path, find_texture_packs: Option<Finder>) -> race::Loaded {
    race::load(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        find_texture_packs,
        ..race::Options::default()
    })
    .expect("loading the race")
}

/// The disc's own race marks nothing; with the file on, the player's hull and the road wear it.
fn check(source: &std::path::Path, title: &str, platform: &str, hull: &str, road: &str) {
    let disc = load(source, None);
    assert!(marked(&disc.liveries[0].hull).is_empty());
    assert!(marked(&disc.track_model).is_empty());
    let loaded = load(source, Some(mod_naming(title, platform, &[hull, road])));
    let tail = |name: &str| name.rsplit('/').next().unwrap().to_string();
    for (what, model, name) in [
        ("hull", &loaded.liveries[0].hull, hull),
        ("road", &loaded.track_model, road),
    ] {
        let found = marked(model);
        assert!(
            found.iter().any(|label| label.contains(&tail(name))),
            "{title} {what}: {name} not among {found:?}; disc pictures: {:?}",
            model
                .textures
                .iter()
                .flatten()
                .map(|t| t.label.as_str())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
#[ignore = "needs hdfury-ps3-eu-dec.iso"]
fn hd_draws_the_named_hull_and_road_pictures() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    check(
        &image,
        "wipeout-hd",
        "ps3",
        "data/ships/assegai/livery1/assegai_tp_1024",
        "data/environments/talons_junction/textures/dds/track/ds_floor_cs",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn w2048_draws_the_named_hull_and_road_pictures() {
    let Some(image) = oag_testdata::image("data/extracted/vita/PCSF00007") else {
        return;
    };
    check(
        &image,
        "wipeout-2048",
        "vita",
        "data/art/published/ships/feisar2048/3/textures_1/feisar_speed_livery",
        "data/art/published/environments/shared/objectlibrary/textures/track_a_floor_ds",
    );
}

#[test]
#[ignore = "needs omega-ps4-eu.pkg"]
fn omega_draws_the_named_hull_and_road_pictures() {
    let Some(image) = oag_testdata::image("omega-ps4-eu.pkg") else {
        return;
    };
    check(
        &image,
        "wipeout-omega-collection",
        "ps4",
        "data/art/published/hdships/ag_systems/livery1/ag_systems_ca_1024",
        "data/environments/tech_de_ra/textures/track_de_ra",
    );
}

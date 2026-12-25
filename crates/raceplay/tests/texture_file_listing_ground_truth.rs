//! `oag-unpack textures` against the game: every line it lists is one `--check` takes and, for
//! the hull and road of a race, one the load draws (ADR-0135).
//!
//! **`#[ignore]`d and never run in CI.** Needs the title's own image under `data/`; skips a
//! title whose image is absent. The Omega Collection is not listed here: it takes minutes.

use std::sync::Arc;

use oag_mesh::mesh::Model;
use oag_mod::texture_file::{self, For};
use oag_raceplay as race;
use oag_raceplay::texture_pack::Finder;
use oag_texture::replacer::{Files, Replacements};
use oag_tools::textures::{self, Listing, Section};

/// A width no disc picture has, so a slot that wears it wears the mod's.
const MARK: u32 = 320;

struct Marked(Vec<u8>);

impl Files for Marked {
    fn read(&self, _name: &str) -> Option<Vec<u8>> {
        Some(self.0.clone())
    }
}

fn file(title: &str, lines: &[String]) -> String {
    let mut text = String::from(
        "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd\"\nversion = \"1.0.0\"\n",
    );
    text.push_str(&format!("[{title}]\n"));
    for line in lines {
        text.push_str(&format!("\"{line}\" = \"art/mark.png\"\n"));
    }
    text
}

fn mark() -> Vec<u8> {
    oag_texture::png::encode_rgba(MARK, MARK, &[200; (MARK * MARK * 4) as usize])
}

/// What a check says is wrong with a mod folder holding `lines`.
fn check(listing: &Listing, lines: &[String]) -> Vec<String> {
    findings(listing, lines)
        .into_iter()
        .filter(|finding| !finding.advice)
        .map(|finding| finding.text)
        .collect()
}

/// Everything a check says, advice included.
fn findings(listing: &Listing, lines: &[String]) -> Vec<textures::Finding> {
    let dir = oag_testdata::scratch::dir("texture-file-check");
    let root = dir.join("mod");
    std::fs::create_dir_all(root.join("art")).unwrap();
    std::fs::write(
        root.join("oag-mod.toml"),
        "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", \
         version = \"1.0.0\" }\n[mod]\nid = \"test.textures\"\nname = \"T\"\nversion = \"1.0.0\"\nauthors = [\"t\"]\nlicense = \"MIT\"\ndescription = \"t\"\n",
    )
    .unwrap();
    std::fs::write(root.join("art/mark.png"), mark()).unwrap();
    std::fs::write(root.join("oag-textures.toml"), file(&listing.title, lines)).unwrap();
    let module = oag_mod::Mod::open(&root).expect("the mod opens");
    textures::check(&module, listing).expect("the file reads")
}

/// Whether `line` draws one note holding `words`, and no fault.
fn noted(listing: &Listing, line: &str, words: &str) -> bool {
    let said = findings(listing, &[line.to_string()]);
    said.len() == 1 && said[0].advice && said[0].text.contains(words)
}

/// The two notes: a menu picture far larger than the disc's, and an effect picture, which the
/// listing leaves out.
fn notes(listing: &Listing) {
    let small = listing
        .pictures
        .iter()
        .find(|p| p.section == Section::Other && p.width > 0 && p.width * 4 < MARK && p.height > 0)
        .expect("a small menu picture");
    assert!(
        noted(listing, &small.line, "for a menu picture"),
        "{} is not noted as oversized",
        small.line
    );
    assert!(
        !listing
            .pictures
            .iter()
            .any(|p| p.section == Section::Other && p.line.starts_with("data/psys/")),
        "a particle picture is listed"
    );
    let particle = listing
        .unhooked
        .iter()
        .find(|name| name.starts_with("data/psys/") || name.starts_with("data/tex/"))
        .expect("an effect picture left out");
    assert!(
        noted(listing, particle, "not known to take a file"),
        "{particle} draws no note"
    );
}

/// How many of the hull's and the road's pictures wear the mark.
fn marked(model: &Model) -> usize {
    model
        .textures
        .iter()
        .flatten()
        .filter(|texture| texture.width == MARK)
        .count()
}

/// How many marked pictures the hull, the road and the advert billboards wear.
fn drawn(source: &std::path::Path, listing: &Listing, lines: &[String]) -> (usize, usize, usize) {
    let disc = For {
        title: &listing.title,
        platform: listing.platform,
    };
    let read = texture_file::parse(&file(&listing.title, lines), disc, &|_| true).unwrap();
    let png = mark();
    let finder = Finder(Arc::new(move |_, _| {
        vec![Ok(Arc::new(Replacements::by_name(
            "marked",
            read.names.clone(),
            Box::new(Marked(png.clone())),
        )))]
    }));
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        find_texture_packs: Some(finder),
        ..race::Options::default()
    })
    .expect("loading the race");
    (
        marked(&loaded.liveries[0].hull),
        marked(&loaded.track_model),
        loaded
            .billboards
            .adverts
            .iter()
            .map(|card| marked(&card.model))
            .sum(),
    )
}

fn run(image: &str, hull_at_least: usize, road_at_least: usize) -> Option<(Listing, usize)> {
    let source = oag_testdata::image(image)?;
    let cache = oag_testdata::scratch::cache("dlc-cache");
    let listing = textures::list(&source.display().to_string(), &cache, None).expect("listing");
    let all: Vec<String> = listing.pictures.iter().map(|p| p.line.clone()).collect();
    assert_eq!(check(&listing, &all), Vec::<String>::new());

    let bad = check(&listing, &["data/no/such_picture".to_string()]);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].contains("no such picture"), "{bad:?}");
    if let Some(name) = listing.data.first() {
        let said = check(&listing, std::slice::from_ref(name));
        assert!(said[0].contains("as data"), "{said:?}");
    }

    // PS2 lists no model section: its models' pictures are entries like a menu's.
    let lines: Vec<String> = listing
        .pictures
        .iter()
        .filter(|p| p.section == Section::Model || listing.platform == Some("ps2"))
        .map(|p| p.line.clone())
        .collect();
    notes(&listing);
    let (hull, road, adverts) = drawn(&source, &listing, &lines);
    println!(
        "{image}: {} lines, hull {hull}, road {road}, adverts {adverts} marked",
        lines.len()
    );
    assert!(
        hull >= hull_at_least && road >= road_at_least,
        "hull {hull}, road {road}"
    );
    Some((listing, adverts))
}

#[test]
#[ignore = "needs pulse-psp-eu.chd"]
fn pulse_psp_lines_are_the_games() {
    run("pulse-psp-eu.chd", 1, 1);
}

#[test]
#[ignore = "needs pulse-ps2-eu.chd"]
fn pulse_ps2_lines_are_the_games() {
    run("pulse-ps2-eu.chd", 1, 1);
}

#[test]
#[ignore = "needs pure-psp-eu.chd"]
fn pure_lines_are_the_games() {
    run("pure-psp-eu.chd", 1, 1);
}

#[test]
#[ignore = "needs hdfury-ps3-eu-dec.iso"]
fn hd_lines_are_the_games() {
    if let Some((_, adverts)) = run("hdfury-ps3-eu-dec.iso", 1, 1) {
        assert!(adverts > 0, "no advert billboard wears a listed picture");
    }
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn w2048_lines_are_the_games() {
    let Some((listing, adverts)) = run("data/extracted/vita/PCSF00007", 1, 1) else {
        return;
    };
    assert!(adverts > 0, "no advert billboard wears a listed picture");
    let atlas = "data/xml/2048_hud/texture/hud_2048";
    assert!(
        listing.pictures.iter().any(|p| p.line == atlas),
        "the HUD atlas is not listed"
    );
}

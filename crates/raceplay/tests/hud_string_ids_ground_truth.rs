//! Every string id a title's race HUD layouts author resolves in the table the HUD load builds,
//! on every language the source offers.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^hud_string_ids_ground_truth::/)'
//! ```
//!
//! The HD disc is opened with no update mounted: the update's `entries.xml` carries ids the
//! disc's served copy lacks, so a run with one installed hides the fault
//! (`docs/formats/hd-updates.md`, "Copies of a language table").

use std::collections::{BTreeMap, BTreeSet};

use oag_title::{HudLayouts, Title};

/// Every layout file `hud` names, its skins' included.
fn entries(hud: &HudLayouts, out: &mut BTreeSet<&'static str>) {
    out.extend([
        hud.arcade,
        hud.time_trial,
        hud.speed_lap,
        hud.zone,
        hud.elimination,
        hud.detonator,
        hud.zone_battle,
    ]);
    out.extend(hud.player_tags);
    if let Some(split) = hud.split {
        out.extend(split.arcade);
        out.extend(split.elimination);
        if let Some(vertical) = split.vertical {
            out.extend(vertical.arcade);
            out.extend(vertical.elimination);
        }
    }
    for skin in hud.skins {
        entries(skin.layouts, out);
    }
}

/// `language: id` for every label id the table lacks, and the number of layouts read.
fn unresolved(
    archives: &mut oag_assets::Archives,
    title: &'static Title,
) -> (BTreeMap<String, BTreeSet<String>>, usize) {
    let mut layouts = BTreeSet::new();
    entries(title.hud, &mut layouts);
    for lineage in title.race.circuit_lineages {
        entries(lineage.layouts, &mut layouts);
    }

    let mut read = 0;
    let mut ids = BTreeSet::new();
    for entry in layouts {
        let Some(composed) = oag_hud::compose(entry, |path| archives.read_name(path).ok()) else {
            continue;
        };
        read += 1;
        ids.extend(
            composed
                .layout
                .labels
                .into_iter()
                .filter_map(|label| label.idstring)
                .filter(|id| !id.is_empty()),
        );
    }

    let front_end = title.front_end.expect("a title with a front end");
    let mut report = Vec::new();
    let languages = oag_ui::language::load::with_overlays(
        oag_ui::language::load::load_languages(
            archives,
            front_end.language_plugins,
            front_end.disc_strings,
            &mut report,
        ),
        front_end.language_overlays(archives.layout.serial.as_deref()),
    );
    assert!(!languages.is_empty(), "{report:?}");

    let mut missing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // A plugin no release reaches is not a language a player can race in (2048's Korean and
    // Traditional Chinese).
    let offered = front_end.offered_languages(archives.layout.serial.as_deref());
    let reachable = languages
        .iter()
        .filter(|language| offered.is_empty() || offered.contains(&language.plugin.as_str()));
    let mut checked = 0;
    for language in reachable {
        checked += 1;
        let strings = oag_ui::language::load::load_strings(
            archives,
            &languages,
            Some(&language.name),
            &mut report,
        );
        for id in ids.iter().filter(|id| strings.get(id).is_none()) {
            missing
                .entry(id.clone())
                .or_default()
                .insert(language.name.clone());
        }
    }
    assert!(checked > 1, "{}: {checked} language(s) checked", title.name);
    (missing, read)
}

fn check(path: Option<std::path::PathBuf>) {
    let Some(path) = path else {
        return;
    };
    let path = path.canonicalize().expect("the source exists");
    let mut opened =
        oag_source::title::open_source(&path.display().to_string(), Vec::new(), Vec::new())
            .expect("the source opens");
    let (missing, read) = unresolved(&mut opened.archives, opened.title);
    assert!(read > 0, "no HUD layout read");
    assert!(
        missing.is_empty(),
        "{}: HUD ids with no string: {missing:#?}",
        opened.title.name
    );
}

#[test]
#[ignore = "needs a disc image in data/images"]
fn pulse_psp_names_every_hud_string() {
    check(oag_testdata::image("pulse-psp-eu.chd"));
}

#[test]
#[ignore = "needs a disc image in data/images"]
fn pulse_ps2_names_every_hud_string() {
    check(oag_testdata::image("pulse-ps2-eu.chd"));
}

#[test]
#[ignore = "needs a disc image in data/images"]
fn pure_names_every_hud_string() {
    check(oag_testdata::image("pure-psp-eu.chd"));
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn hd_without_an_update_names_every_hud_string() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    // Alone in a folder of its own, so no update beside the image is mounted.
    let alone = oag_testdata::scratch::dir("hd-no-update");
    let linked = alone.join("hd.iso");
    std::os::unix::fs::symlink(image.canonicalize().expect("the image"), &linked)
        .expect("the image link");
    check(Some(linked));
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn wipeout_2048_names_every_hud_string() {
    check(oag_testdata::exact("data/extracted/vita/PCSF00007"));
}

#[test]
#[ignore = "needs the Omega packages in data/images"]
fn omega_names_every_hud_string() {
    check(oag_testdata::image("omega-ps4-eu.pkg"));
}

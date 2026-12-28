//! The MODS page's ENABLED row: a mod turned off adds nothing and stays listed, the
//! built-in cannot be turned off, and the row follows the MOD row.

use std::collections::BTreeSet;
use std::path::Path;

use oag_game::mods::{self, Mods};
use oag_ui::language::StringTable;
use oag_ui::menu::{BUILT_IN, Menu, Value, ValueSource};

const MANIFEST: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.garage"
name = "Garage"
version = "0.3.0"
authors = ["A. Modder"]
license = "CC0-1.0"
description = "One extra row."
"#;

const MENU: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod-menu.tosd", version = "1.0.0" }

[[entry]]
id = "garage"
parent = "options"
kind = "submenu"
label = "GARAGE"
target = "records"
"#;

/// Garage, a mod that adds one row, and a file that is not a zip.
fn base(name: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(&format!("mods-switch-{name}"));
    let garage = dir.join("garage");
    std::fs::create_dir_all(&garage).unwrap();
    std::fs::write(garage.join("oag-mod.toml"), MANIFEST).unwrap();
    std::fs::write(garage.join("menu.toml"), MENU).unwrap();
    std::fs::write(dir.join("broken.oagmod"), b"not a zip").unwrap();
    dir
}

fn off(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_string()).collect()
}

fn load(base: &Path, disabled: &BTreeSet<String>) -> Mods {
    let switches = oag_game::settings::Mods {
        disabled: disabled.clone(),
        ..Default::default()
    };
    Mods::load_from(&[base.to_path_buf()], &switches).unwrap()
}

fn build(mods: &Mods) -> mods::Built {
    mods.build(
        BUILT_IN,
        None,
        Some(oag_ui::menu::For {
            title: oag_pulse::TITLE,
            platform: oag_assets::Platform::Psp,
            updated: false,
        }),
    )
    .unwrap()
}

fn has_row(built: &mods::Built, id: &str) -> bool {
    built.definition.pages[built.definition.root]
        .row_with_id(id)
        .is_some()
}

#[test]
fn a_mod_turned_off_adds_no_row_and_stays_listed_to_be_turned_back_on() {
    let dir = base("off");
    let on = build(&load(&dir, &BTreeSet::new()));
    assert!(has_row(&on, "garage"), "{:?}", on.listing);
    let turned_off = load(&dir, &off(&["test.garage"]));
    let built = build(&turned_off);
    assert!(!has_row(&built, "garage"), "its row is gone");
    assert!(!turned_off.has_player_mods());
    assert_eq!(
        turned_off.player().count(),
        0,
        "no campaign, pilot or track reads it"
    );
    let garage = built
        .listing
        .iter()
        .find(|m| m.id == "test.garage")
        .unwrap();
    assert_eq!(garage.enabled, Some(false));
    assert!(garage.rows.is_empty() && garage.error.is_none());
    let strings = StringTable::default();
    assert!(
        garage
            .table(&strings)
            .iter()
            .any(|(label, value)| label == "ADDS" && value == "NOTHING, TURNED OFF"),
        "{:?}",
        garage.table(&strings)
    );
    assert!(
        built
            .report
            .iter()
            .any(|line| line.contains("test.garage") && line.contains("turned off")),
        "{:?}",
        built.report
    );
    let order: Vec<&str> = built.listing.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        order,
        ["oag.extras", "test.garage", "broken.oagmod"],
        "the extras, the mods, what failed"
    );
}

#[test]
fn the_built_in_cannot_be_turned_off() {
    let dir = base("builtin");
    let built = build(&load(&dir, &off(&[oag_mod::extras::ID])));
    assert!(
        has_row(&built, "mods"),
        "the MODS row is the built-in's; it stays"
    );
    assert_eq!(built.listing[0].enabled, Some(true));
    let mut switches = oag_game::settings::Mods::default();
    assert!(!mods::switch(
        &mut switches,
        oag_mod::extras::ID,
        false,
        true
    ));
    assert!(switches.disabled.is_empty());
    let (choices, value) = mods::switch_for(&built.listing[0], &StringTable::default());
    assert_eq!(value, "on");
    assert_eq!(choices.len(), 1, "one value: nothing to step to");
    assert_eq!(choices[0].label, "ALWAYS ON", "the one value says why");
    assert!(
        choices[0].unavailable.is_none(),
        "no note to draw over the detail lines"
    );
}

/// The row is built outside the menu tree, so it has to ask for the disc's word itself.
#[test]
fn the_enabled_row_says_on_and_off_as_the_disc_does() {
    let dir = base("disc-words");
    let built = build(&load(&dir, &off(&["test.garage"])));
    let mut strings = oag_ui::strings::project_table(Some("German"));
    strings.merge(
        [("FE_ON", "Ein"), ("FE_OFF", "Aus")]
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .into_iter()
            .collect(),
    );
    let garage = built
        .listing
        .iter()
        .find(|mod_| mod_.id == "test.garage")
        .expect("the mod is listed");
    let (choices, value) = mods::switch_for(garage, &strings);
    assert_eq!(value, "off");
    let labels: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
    assert_eq!(labels, ["Ein", "Aus"]);
}

#[test]
fn the_switch_turns_a_mod_off_and_on_again_in_the_set() {
    let mut switches = oag_game::settings::Mods::default();
    assert!(mods::switch(&mut switches, "test.garage", false, true));
    assert!(
        !mods::switch(&mut switches, "test.garage", false, true),
        "already off"
    );
    assert_eq!(switches.disabled, off(&["test.garage"]));
    assert!(mods::switch(&mut switches, "test.garage", true, true));
    assert!(switches.disabled.is_empty());
    assert!(switches.enabled.is_empty());
}

#[test]
fn the_enabled_row_follows_the_mod_row() {
    let dir = base("row");
    let built = build(&load(&dir, &off(&["test.garage"])));
    let strings = StringTable::default();
    let mut model = Menu::new(built.definition.clone());
    model.supply(
        ValueSource::Mods,
        &mods::choices(&built.listing, &strings, Some(24)),
    );
    assert!(model.open(mods::DETAIL));
    let enabled = |model: &Menu| -> Vec<String> {
        let entry = model
            .page()
            .entries
            .iter()
            .find(|entry| entry.setting() == Some(mods::ENABLED))
            .expect("the MODS page has an ENABLED row");
        let Some(Value::Text(value)) = entry.chosen() else {
            panic!("ENABLED holds nothing");
        };
        let oag_ui::menu::Entry::Choice { values, .. } = entry else {
            panic!("ENABLED is a choice");
        };
        let mut out = vec![value];
        out.extend(values.iter().map(|v| v.value.clone()));
        out
    };
    model.seed(mods::SELECTED, &Value::Text("test.garage".into()));
    mods::resupply_switch(&mut model, &built.listing, &strings);
    assert_eq!(
        enabled(&model),
        ["off", "on", "off"],
        "held off, offered both"
    );
    model.seed(mods::SELECTED, &Value::Text("oag.extras".into()));
    mods::resupply_switch(&mut model, &built.listing, &strings);
    assert_eq!(enabled(&model), ["on", "on"]);
    model.seed(mods::SELECTED, &Value::Text("broken.oagmod".into()));
    mods::resupply_switch(&mut model, &built.listing, &strings);
    assert_eq!(
        enabled(&model),
        ["off", "off"],
        "never opened: nothing to switch"
    );
}

/// A mod `folder` (id `test.<folder>`) with the manifest `extra` appended and `files` beside it.
fn fingerprint_mod(dir: &Path, folder: &str, extra: &str, files: &[&str]) {
    let path = dir.join(folder);
    std::fs::create_dir_all(&path).unwrap();
    let text = MANIFEST
        .replace("test.garage", &format!("test.{folder}"))
        .replace("Garage", folder)
        + extra;
    std::fs::write(path.join("oag-mod.toml"), text).unwrap();
    for file in files {
        let target = path.join(file);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, b"x").unwrap();
    }
}

fn fingerprint_of(dir: &Path) -> u64 {
    load(dir, &BTreeSet::new())
        .race_facts("Wipeout Pulse", &Default::default())
        .content()
}

fn empty_base(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("mods-switch-{name}"))
}

#[test]
fn a_page_or_string_only_mod_leaves_the_lan_fingerprint_alone() {
    let dir = base("fingerprint-pages");
    let none = fingerprint_of(&empty_base("fingerprint-pages-none"));
    assert_eq!(none, oag_net::discovery::NO_MODS);
    assert_eq!(fingerprint_of(&dir), none, "a row-only mod");
    fingerprint_mod(&dir, "words", "", &["strings/english.toml"]);
    fingerprint_mod(&dir, "pilots", "", &["pilots/ace.toml"]);
    assert_eq!(fingerprint_of(&dir), none, "strings and pilots too");
}

#[test]
fn a_simulation_track_or_campaign_mod_changes_the_lan_fingerprint() {
    let none = oag_net::discovery::NO_MODS;
    let simulation = "\n[extension]\nsimulation = true\napi = 1\nstate_bytes = 64\n\n[extension.rules]\nmodule = \"ext/rules.wasm\"\n";
    let cases: [(&str, &str, &[&str]); 3] = [
        ("sim", simulation, &["ext/rules.wasm"]),
        ("track", "", &["tracks/lagoon.track.toml"]),
        ("campaign", "", &["campaigns/run.toml"]),
    ];
    for (folder, extra, files) in cases {
        let dir = base(&format!("fingerprint-{folder}"));
        fingerprint_mod(&dir, folder, extra, files);
        assert_ne!(fingerprint_of(&dir), none, "a {folder} mod changes a race");
        // A lobby's server room leaves out what runs code, and only that.
        let facts = load(&dir, &BTreeSet::new()).race_facts("Wipeout Pulse", &Default::default());
        let code: Vec<_> = facts.mods.iter().map(|m| m.whole).collect();
        assert_eq!(
            facts.runs_code,
            if folder == "sim" { code } else { Vec::new() }
        );
        let off = load(&dir, &off(&[&format!("test.{folder}")]))
            .race_facts("Wipeout Pulse", &Default::default())
            .content();
        assert_eq!(off, none, "and does not when it is off");
    }
}

fn channel_mod(dir: &Path, folder: &str, id: &str, channels: &str) {
    let path = dir.join(folder);
    std::fs::create_dir_all(&path).unwrap();
    let text = MANIFEST
        .replace("test.garage", id)
        .replace("Garage", folder)
        + "\n[channels]\n"
        + channels;
    std::fs::write(path.join("oag-mod.toml"), text).unwrap();
}

#[test]
fn a_channel_nobody_loaded_sends_is_warned_about_by_name_on_the_listener() {
    let dir = base("channels");
    channel_mod(
        &dir,
        "ear",
        "test.ear",
        "listens = [\"test.mouth/hello\"]\n",
    );
    channel_mod(
        &dir,
        "mouth",
        "test.mouth",
        "publishes = [\"test.mouth/hello\"]\n",
    );
    let strings = StringTable::default();
    let lines = |built: &mods::Built, id: &str| {
        built
            .listing
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .table(&strings)
    };
    let both = build(&load(&dir, &BTreeSet::new()));
    let ear = lines(&both, "test.ear");
    assert!(
        ear.contains(&("HEARS".into(), "test.mouth/hello".into())),
        "{ear:?}"
    );
    assert!(ear.iter().all(|(l, _)| l != "NO ONE SENDS"), "{ear:?}");
    assert!(lines(&both, "test.mouth").contains(&("SENDS".into(), "test.mouth/hello".into())));
    let silent = build(&load(&dir, &off(&["test.mouth"])));
    assert!(
        lines(&silent, "test.ear").contains(&("NO ONE SENDS".into(), "test.mouth/hello".into())),
        "{:?}",
        lines(&silent, "test.ear")
    );
}

#[test]
fn a_flat_list_front_end_with_four_lines_keeps_the_no_one_sends_warning() {
    let dir = base("narrow");
    channel_mod(
        &dir,
        "ear",
        "test.ear",
        "listens = [\"test.mouth/hello\"]\n",
    );
    let strings = StringTable::default();
    let built = build(&load(&dir, &BTreeSet::new()));
    let ear = built.listing.iter().find(|m| m.id == "test.ear").unwrap();
    let lines = ear.table_within(&strings, 4);
    assert!(lines.len() <= 4, "{lines:?}");
    assert!(
        lines.contains(&("NO ONE SENDS".into(), "test.mouth/hello".into())),
        "{lines:?}"
    );
    assert!(lines.iter().any(|(l, _)| l == "ADDS"), "{lines:?}");
    let two = ear.table_within(&strings, 2);
    let labels: Vec<&str> = two.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(labels, ["ADDS", "NO ONE SENDS"]);
}

/// A mod that starts off (a texture pack) is off until the player turns it on, and the switch
/// is the `enabled` list, not `disabled`: so it is a mod installed later that takes its own
/// default, and turning it off again leaves nothing behind.
#[test]
fn a_texture_pack_starts_off_and_its_switch_is_the_enabled_list() {
    let dir = base("pack");
    let pack = dir.join("Some Pulse Pack");
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::write(
        pack.join("textures.ini"),
        "[options]\nhash = xxh64\n[games]\nUCES00465 = textures.ini\n[hashes]\n",
    )
    .unwrap();
    let id = "ppsspp.some-pulse-pack";

    let mut switches = oag_game::settings::Mods::default();
    let loaded = Mods::load_from(&[dir.to_path_buf()], &switches).unwrap();
    assert!(
        loaded.is_disabled(id),
        "off before the player says otherwise"
    );
    assert!(loaded.player().all(|m| m.manifest.id != id));
    let listing = build(&loaded).listing;
    let entry = listing.iter().find(|l| l.id == id).expect("listed");
    assert_eq!(entry.enabled, Some(false));
    assert!(!entry.default_enabled);

    assert!(mods::switch(&mut switches, id, true, entry.default_enabled));
    assert!(switches.enabled.contains(id) && switches.disabled.is_empty());
    let loaded = Mods::load_from(&[dir.to_path_buf()], &switches).unwrap();
    assert!(!loaded.is_disabled(id));
    assert!(loaded.player().any(|m| m.manifest.id == id));

    assert!(mods::switch(
        &mut switches,
        id,
        false,
        entry.default_enabled
    ));
    assert!(switches.enabled.is_empty() && switches.disabled.is_empty());
    assert!(
        Mods::load_from(&[dir.to_path_buf()], &switches)
            .unwrap()
            .is_disabled(id)
    );
}

const TUNER_MENU: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod-menu.tosd", version = "1.0.0" }

settings = "tuning"

[[page]]
id = "tuning"
title = "TUNING"

[[page.entry]]
kind = "choice"
label = "GRIP"
setting = "mod.test.tuner.grip"
values = ["low", "high"]
"#;

/// Whether the MODS page offers the SETTINGS row with `id` on the MOD row.
fn offers_settings(model: &mut Menu, built: &mods::Built, id: &str) -> bool {
    let strings = StringTable::default();
    model.seed(mods::SELECTED, &Value::Text(id.into()));
    mods::resupply_switch(model, &built.listing, &strings);
    model.page().entries.iter().any(|entry| {
        matches!(
            entry,
            oag_ui::menu::Entry::Run {
                action: oag_ui::menu::Action::OpenModSettings,
                ..
            }
        )
    })
}

#[test]
fn the_settings_row_opens_the_selected_mods_own_page_and_only_while_it_has_one() {
    let dir = base("settings");
    let tuner = dir.join("tuner");
    std::fs::create_dir_all(&tuner).unwrap();
    let manifest = MANIFEST
        .replace("test.garage", "test.tuner")
        .replace("Garage", "Tuner");
    std::fs::write(tuner.join("oag-mod.toml"), manifest).unwrap();
    std::fs::write(tuner.join("menu.toml"), TUNER_MENU).unwrap();

    let built = build(&load(&dir, &off(&[])));
    let strings = StringTable::default();
    let mut model = Menu::new(built.definition.clone());
    model.supply(
        ValueSource::Mods,
        &mods::choices(&built.listing, &strings, Some(24)),
    );
    assert!(model.open(mods::DETAIL));
    assert!(offers_settings(&mut model, &built, "test.tuner"));
    assert_eq!(
        mods::settings_page(&model, &built.listing).as_deref(),
        Some("test.tuner/tuning")
    );
    assert!(model.push("test.tuner/tuning"), "the page is in the tree");
    assert!(model.open(mods::DETAIL));
    assert!(
        !offers_settings(&mut model, &built, "test.garage"),
        "garage names no settings page"
    );
    assert!(!offers_settings(&mut model, &built, "oag.extras"));

    let built = build(&load(&dir, &off(&["test.tuner"])));
    let mut model = Menu::new(built.definition.clone());
    model.supply(
        ValueSource::Mods,
        &mods::choices(&built.listing, &strings, Some(24)),
    );
    assert!(model.open(mods::DETAIL));
    assert!(
        !offers_settings(&mut model, &built, "test.tuner"),
        "an off mod's page is not in the tree"
    );
}

#[test]
fn a_submodule_at_another_commit_than_the_build_pins_is_named() {
    let pins = "assets/mods/examples=b71dfaf;assets/mods/official=0d2c1da";
    let lines = mods::stale_submodules(pins, |path| {
        Some(
            if path.ends_with("official") {
                "c6cd38a"
            } else {
                "b71dfaf"
            }
            .to_string(),
        )
    });
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("assets/mods/official is at c6cd38a"));
    assert!(lines[0].contains("pins 0d2c1da"));
    assert!(mods::stale_submodules("", |_| Some("x".into())).is_empty());
    assert!(
        mods::stale_submodules(pins, |_| None).is_empty(),
        "not a checkout"
    );
}

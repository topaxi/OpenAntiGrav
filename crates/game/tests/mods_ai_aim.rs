//! A mod's `[ai-aim]` at the composition root: what an enabled mod hands every later load,
//! and that it is a mod a network race lists, hashes and mounts (`docs/tools/mods.md`,
//! "AI aim"; ADR-0103).

use std::path::Path;

use oag_game::mods::Mods;
use oag_game::settings;
use oag_net::discovery::NO_MODS;

/// A folder holding one mod, `test.aim`, that sets our driver's Rocket `pull` to `pull`.
fn aim_mod(label: &str, pull: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(&format!("mods-ai-aim-{label}"));
    std::fs::create_dir_all(dir.join("aim")).unwrap();
    std::fs::write(
        dir.join("aim/oag-mod.toml"),
        format!(
            r#"toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }}

[mod]
id = "test.aim"
name = "Aim"
version = "1.0.0"
authors = ["A. Modder"]
license = "MIT"
description = "Our driver's Rocket leans harder."
titles = ["wipeout-pulse"]

[ai-aim.rocket]
pull = {pull}
"#
        ),
    )
    .unwrap();
    dir
}

fn load(base: &Path, on: bool) -> Mods {
    let mut switches = settings::Mods::default();
    if !on {
        switches.disabled.insert("test.aim".to_string());
    }
    Mods::load_from(&[base.to_path_buf()], &switches).unwrap()
}

fn fingerprint(mods: &Mods) -> u64 {
    mods.race_facts("Wipeout Pulse", &Default::default())
        .content()
}

#[test]
fn an_aim_mod_reaches_a_load_only_when_on() {
    let dir = aim_mod("load", "0.5");
    let carried = |mods: &Mods| -> Vec<String> {
        mods.for_loads()
            .enabled
            .iter()
            .filter(|m| m.id == "test.aim")
            .flat_map(|m| m.ai_aim.iter())
            .map(|patch| format!("{}={}", patch.path(), patch.value()))
            .collect()
    };
    assert_eq!(carried(&load(&dir, true)), ["rocket.pull=0.5"]);
    assert!(carried(&load(&dir, false)).is_empty());
}

/// An aim value changes a race, so it is in the network fingerprint and the content hash a
/// joiner finds the mod by: another value is another race.
#[test]
fn an_aim_value_is_in_what_a_race_hashes() {
    let half = aim_mod("half", "0.5");
    let on = fingerprint(&load(&half, true));
    assert_ne!(
        on, NO_MODS,
        "a mod setting only [ai-aim] counted for nothing"
    );
    assert_eq!(fingerprint(&load(&half, false)), NO_MODS);
    let most = aim_mod("most", "0.9");
    assert_ne!(fingerprint(&load(&most, true)), on);
    let again = aim_mod("again", "0.5");
    assert_eq!(fingerprint(&load(&again, true)), on);
}

/// A joiner mounts what the host's list names, off or on, and the mount carries the values.
#[test]
fn a_joiner_mounts_the_listed_aim_mod() {
    let dir = aim_mod("join", "0.5");
    let listed: Vec<_> = load(&dir, true)
        .race_facts("Wipeout Pulse", &Default::default())
        .mods
        .into_iter()
        .filter(|m| m.id == "test.aim")
        .collect();
    assert_eq!(listed.len(), 1, "the host did not list it");
    let layering = load(&dir, false)
        .race_layering("Wipeout Pulse", &listed)
        .unwrap();
    let mounted = layering
        .enabled
        .iter()
        .find(|m| m.id == "test.aim")
        .expect("listed and off, but not mounted");
    assert_eq!(mounted.ai_aim.len(), 1);
    assert_eq!(mounted.ai_aim[0].value(), 0.5);
    let other = aim_mod("join-other", "0.9");
    assert!(
        load(&other, true)
            .race_layering("Wipeout Pulse", &listed)
            .is_err(),
        "a joiner with another value mounted the host's mod"
    );
}

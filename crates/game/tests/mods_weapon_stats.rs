//! A mod's `[weapon-stats]` at the composition root: what an enabled mod hands every later
//! load, what it does to the LAN fingerprint, and its ADDS line
//! (`docs/tools/mods.md`, "Weapon tuning"). The official `oag.rebalance` is the mod read;
//! it skips when the official-mods submodule is not checked out.

use std::path::{Path, PathBuf};

use oag_game::mods::Mods;
use oag_game::settings;
use oag_net::discovery::NO_MODS;

fn official() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods/official");
    if dir.join("rebalance/oag-mod.toml").is_file() {
        Some(dir)
    } else {
        eprintln!("skipped: the official-mods submodule is not checked out");
        None
    }
}

/// The mods under `base`, `oag.rebalance` turned off unless `on`.
fn load(base: &Path, on: bool) -> Mods {
    let mut switches = settings::Mods::default();
    if !on {
        switches.disabled.insert("oag.rebalance".to_string());
    }
    Mods::load_from(&[base.to_path_buf()], &switches).unwrap()
}

/// A copy of the mod with `from` replaced by `to` in its manifest, under a scratch folder.
fn edited(label: &str, from: &str, to: &str) -> Option<oag_testdata::scratch::TempDir> {
    let manifest = std::fs::read_to_string(official()?.join("rebalance/oag-mod.toml")).unwrap();
    assert!(manifest.contains(from), "{from}");
    let dir = oag_testdata::scratch::dir(&format!("mods-weapon-stats-{label}"));
    std::fs::create_dir_all(dir.join("rebalance")).unwrap();
    std::fs::write(
        dir.join("rebalance/oag-mod.toml"),
        manifest.replace(from, to),
    )
    .unwrap();
    Some(dir)
}

fn carried(mods: &Mods) -> Vec<String> {
    mods.for_loads()
        .enabled
        .iter()
        .filter(|m| m.id == "oag.rebalance")
        .flat_map(|m| m.weapon_stats.iter())
        .map(|patch| format!("{}={}", patch.path(), patch.value()))
        .collect()
}

fn fingerprint(mods: &Mods) -> u64 {
    mods.race_facts("Wipeout Pulse", &Default::default())
        .content()
}

#[test]
fn it_ships_on_and_carries_its_four_values_to_a_load_only_when_on() {
    let Some(dir) = official() else { return };
    let default = Mods::load_from(std::slice::from_ref(&dir), &settings::Mods::default()).unwrap();
    assert!(!default.is_disabled("oag.rebalance"), "it ships on");
    let off = load(&dir, false);
    assert!(off.is_disabled("oag.rebalance"));
    assert!(carried(&off).is_empty());
    assert_eq!(
        carried(&load(&dir, true)),
        [
            "elimination.leachbeam.active_time=5",
            "elimination.leachbeam.damage=0.2",
            "elimination.leachbeam.slowShipFactor=0.6",
            "elimination.shield.time=2.5",
        ]
    );
}

#[test]
fn the_lan_fingerprint_counts_it_and_its_values() {
    let Some(dir) = official() else { return };
    let on = fingerprint(&load(&dir, true));
    assert_ne!(on, NO_MODS);
    assert_eq!(fingerprint(&load(&dir, false)), NO_MODS);
    // The same id and version with another value is another race.
    let other = edited("value", "time = 2.5", "time = 3.0").unwrap();
    assert_ne!(fingerprint(&load(&other, true)), on);
    // A single-player mod counts for nothing and is dropped from a network race.
    let alone = edited("single", "network-races = true", "network-races = false").unwrap();
    let mods = load(&alone, true);
    assert_eq!(fingerprint(&mods), NO_MODS);
    let layering = oag_source::layers::Layering {
        enabled: mods.for_loads().enabled,
        ..oag_source::layers::Layering::none()
    };
    assert_eq!(layering.enabled.len(), 1);
    assert!(layering.for_network().enabled.is_empty());
}

/// A network race compares every file, so what the mod calls itself moves its whole-mod hash; a
/// recording compares the files that change a race, which that leaves alone.
#[test]
fn what_it_calls_itself_is_another_version_to_a_network_race_and_not_to_a_replay() {
    if official().is_none() {
        return;
    }
    let compared = |mods: &Mods| {
        let facts = mods.race_facts("Wipeout Pulse", &Default::default());
        let rebalance = facts.mods.iter().find(|m| m.id == "oag.rebalance").unwrap();
        (rebalance.whole, rebalance.hash)
    };
    // A copy of the manifest alone, as each edit below is.
    let base = edited("unedited", "name = \"Rebalance\"", "name = \"Rebalance\"").unwrap();
    let (network, replay) = compared(&load(&base, true));
    for (label, from, to) in [
        ("renamed", "name = \"Rebalance\"", "name = \"Other\""),
        ("released", "\nversion = \"1.0.0\"", "\nversion = \"1.0.1\""),
    ] {
        let other = edited(label, from, to).unwrap();
        let (theirs, race) = compared(&load(&other, true));
        assert_ne!(theirs, network, "{label}");
        assert_eq!(race, replay, "{label}");
    }
}

/// A network race mounts what its list names, from the installed mods on or off, and nothing
/// else that changes a race.
#[test]
fn a_races_list_mounts_an_off_mod_and_leaves_an_unlisted_on_one_out() {
    let Some(dir) = official() else { return };
    let listed = load(&dir, true)
        .race_facts("Wipeout Pulse", &Default::default())
        .mods;
    let listed: Vec<_> = listed
        .into_iter()
        .filter(|m| m.id == "oag.rebalance")
        .collect();
    assert_eq!(listed.len(), 1);
    let mounts = |mods: &Mods, listed: &[oag_replay::RaceMod]| {
        let layering = mods.race_layering("Wipeout Pulse", listed).unwrap();
        layering.enabled.iter().any(|m| m.id == "oag.rebalance")
    };
    assert!(mounts(&load(&dir, false), &listed), "listed and off");
    assert!(!mounts(&load(&dir, true), &[]), "on and unlisted");
    let none = oag_testdata::scratch::dir("mods-weapon-stats-none");
    let why = load(&none, false)
        .race_layering("Wipeout Pulse", &listed)
        .unwrap_err()
        .to_string();
    assert!(why.contains("Rebalance (oag.rebalance) 1.0.0"), "{why}");
}

/// A replay's list is mounted the same way, but a single-player race also counts a mod that
/// serves only single-player races (`network-races = false`), which a room never lists.
#[test]
fn a_replay_lists_and_mounts_single_player_mods_a_room_leaves_out() {
    let Some(dir) = official() else { return };
    let alone = edited("replay", "network-races = true", "network-races = false").unwrap();
    let on = load(&alone, true);
    let entries = on.replay_entries(&["oag.rebalance".to_string()], &[], &Default::default());
    assert_eq!(entries.len(), 1, "a single-player race ran it");
    assert!(
        on.race_facts("Wipeout Pulse", &Default::default())
            .mods
            .is_empty()
    );

    let mounts = |mods: &Mods, listed: &[oag_replay::RaceMod], network: bool| {
        let layering = mods.replay_layering(listed, &[], network).unwrap();
        layering.enabled.iter().any(|m| m.id == "oag.rebalance")
    };
    assert!(
        mounts(&load(&alone, false), &entries, false),
        "listed and off"
    );
    assert!(!mounts(&load(&alone, true), &[], false), "on and unlisted");
    assert!(
        !mounts(&load(&alone, false), &entries, true),
        "a room never mounts it"
    );
    let shipped = load(&dir, false).replay_layering(&entries, &[], false);
    assert!(
        shipped.is_ok(),
        "the files are the same: the identity ignores the flag"
    );
}

/// A custom track or campaign mod a single-player race did not use is not part of the replay:
/// removing it must not refuse an unrelated recording. A module that ran is.
#[test]
fn a_replay_does_not_demand_a_track_mod_the_race_did_not_run() {
    let dir = oag_testdata::scratch::dir("mods-weapon-stats-track-only");
    std::fs::create_dir_all(dir.join("hill/tracks")).unwrap();
    std::fs::write(dir.join("hill/tracks/hill.track.toml"), "").unwrap();
    std::fs::write(
        dir.join("hill/oag-mod.toml"),
        r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.hill"
name = "Hill"
version = "1.0.0"
authors = ["A. Modder"]
license = "MIT"
description = "One track."
"#,
    )
    .unwrap();
    let mods = Mods::load_from(&[dir.to_path_buf()], &settings::Mods::default()).unwrap();
    let on = ["test.hill".to_string()];
    assert!(
        mods.replay_entries(&on, &[], &Default::default())
            .is_empty()
    );
    assert_eq!(
        mods.replay_entries(&on, &on, &Default::default()).len(),
        1,
        "its module ran"
    );
    // A network room still lists it: that is the room's rule, not the replay's.
    assert_eq!(
        mods.race_facts("Wipeout Pulse", &Default::default())
            .mods
            .len(),
        1
    );
}

/// Another build of one id and version is another mod: the replay is refused by name.
#[test]
fn a_replay_of_another_build_of_a_mod_is_refused_by_name() {
    let Some(dir) = official() else { return };
    let entries =
        load(&dir, true).replay_entries(&["oag.rebalance".to_string()], &[], &Default::default());
    let other = edited("replay-build", "time = 2.5", "time = 3.0").unwrap();
    let why = load(&other, true)
        .replay_layering(&entries, &[], false)
        .unwrap_err()
        .to_string();
    assert!(why.contains("Rebalance (oag.rebalance) 1.0.0"), "{why}");
}

#[test]
fn its_adds_line_says_weapon_tuning_on_pulse_and_hd_does_not_list_it() {
    let Some(dir) = official() else { return };
    let adds = |title: &'static oag_title::Title, on: bool| {
        let target = oag_ui::menu::For {
            title,
            platform: oag_assets::Platform::Psp,
            updated: false,
        };
        let built = load(&dir, on)
            .build(oag_ui::menu::BUILT_IN, None, Some(target))
            .unwrap();
        let listing = built.listing.iter().find(|m| m.id == "oag.rebalance");
        listing.map(|m| m.rows.clone())
    };
    assert_eq!(
        adds(oag_pulse::TITLE, true),
        Some(vec!["WEAPON TUNING".to_string()])
    );
    assert_eq!(adds(oag_pulse::TITLE, false), Some(Vec::new()));
    assert_eq!(adds(oag_hd::TITLE, true), None, "not a mod for HD");
}

/// Two mods patching one attribute: of the two the first mounted wins, so a rebuild mounts them
/// in the order the recording names, here the search order, which is not the id order.
#[test]
fn a_replay_mounts_its_mods_in_the_order_the_recording_lists_them() {
    let dir = oag_testdata::scratch::dir("mods-weapon-stats-order");
    for (folder, id, damage) in [
        ("a-first", "test.zeta", "0.2"),
        ("b-second", "test.alpha", "0.4"),
    ] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::write(
            dir.join(folder).join("oag-mod.toml"),
            format!(
                r#"
toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }}

[mod]
id = "{id}"
name = "{id}"
version = "1.0.0"
authors = ["A. Modder"]
license = "MIT"
description = "One patch."
titles = ["wipeout-pulse"]

[weapon-stats.elimination.leachbeam]
damage = {damage}
"#
            ),
        )
        .unwrap();
    }
    let mods = Mods::load_from(&[dir.to_path_buf()], &settings::Mods::default()).unwrap();
    let enabled = |enabled: &[oag_source::layers::EnabledMod]| {
        enabled
            .iter()
            .map(|m| oag_replay::ActiveMod::new(&m.id, &m.version))
            .collect::<Vec<_>>()
    };
    let recorded = enabled(&mods.for_loads().enabled);
    assert_eq!(
        recorded[0].id, "test.zeta",
        "the search order, not the id order"
    );
    let ids: Vec<String> = recorded.iter().map(|m| m.id.clone()).collect();
    let listed = mods.replay_entries(&ids, &[], &Default::default());
    assert_eq!(listed.len(), 2);

    let rebuilt = mods.replay_layering(&listed, &recorded, false).unwrap();
    assert_eq!(
        oag_replay::ActiveMod::differences(&recorded, &enabled(&rebuilt.enabled)),
        None
    );
}

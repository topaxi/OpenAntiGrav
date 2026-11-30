//! A mod's `[effects]` with an `as` at the composition root: what an enabled mod hands every
//! later load, what it does to the LAN fingerprint, and its ADDS line
//! (`docs/tools/mods.md`, "Effects that take over a trigger"). The official
//! `oag.own-rockets` is the mod read; it skips when the official-mods submodule is not
//! checked out.

use std::path::{Path, PathBuf};

use oag_game::mods::Mods;
use oag_game::settings;
use oag_title::Trigger;

fn official() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods/official");
    if dir.join("own-rockets/oag-mod.toml").is_file() {
        Some(dir)
    } else {
        eprintln!("skipped: the official-mods submodule is not checked out");
        None
    }
}

/// The mods under `base`, `oag.own-rockets` turned on when `on`.
fn load(base: &Path, on: bool) -> Mods {
    let mut switches = settings::Mods::default();
    if on {
        switches.enabled.insert("oag.own-rockets".to_string());
    }
    Mods::load_from(&[base.to_path_buf()], &switches).unwrap()
}

/// The triggers a load of `title` on `platform` plays this mod's effects on.
fn claims(mods: &Mods, title: &oag_title::Title, platform: oag_assets::Platform) -> Vec<Trigger> {
    let layering = oag_source::layers::Layering {
        enabled: mods.for_loads().enabled,
        ..oag_source::layers::Layering::none()
    };
    layering
        .effect_claims(title, platform)
        .iter()
        .filter(|claim| claim.mod_id == "oag.own-rockets")
        .map(|claim| claim.trigger)
        .collect()
}

#[test]
fn it_starts_off_and_takes_the_three_rocket_triggers_of_pulse_and_pure_when_on() {
    use oag_assets::Platform::{Ps2, Psp};
    let Some(dir) = official() else { return };
    let rockets = [
        Trigger::RocketFlare,
        Trigger::TrackBlast,
        Trigger::CraftBlast,
    ];
    let default = Mods::load_from(std::slice::from_ref(&dir), &settings::Mods::default()).unwrap();
    assert!(default.is_disabled("oag.own-rockets"), "it ships off");
    assert!(claims(&default, oag_pulse::TITLE, Psp).is_empty());
    let on = load(&dir, true);
    for (title, platform) in [
        (oag_pulse::TITLE, Psp),
        (oag_pulse::TITLE, Ps2),
        (oag_pure::TITLE, Psp),
    ] {
        assert_eq!(claims(&on, title, platform), rockets, "{}", title.name);
    }
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        assert!(claims(&on, title, Psp).is_empty(), "{}", title.name);
    }
    // The effect file is read through the mod when a race asks for it.
    let enabled = on.for_loads().enabled;
    let effects = &enabled
        .iter()
        .find(|m| m.id == "oag.own-rockets")
        .expect("on")
        .effects;
    assert_eq!(effects.len(), 3);
    for effect in effects {
        let text = (effect.files.0)(&effect.file).unwrap();
        assert!(!text.is_empty(), "{}", effect.file);
    }
}

/// A look changes no race: two players, one with it on and one without, race each other and
/// a network race still draws it.
#[test]
fn it_counts_for_nothing_in_the_lan_fingerprint_and_a_network_race_keeps_it() {
    let Some(dir) = official() else { return };
    let fingerprint = |mods: &Mods| {
        mods.race_facts("Wipeout Pulse", &Default::default())
            .content()
    };
    // The other official mods that are on by default count; this one adds nothing to them.
    assert_eq!(
        fingerprint(&load(&dir, true)),
        fingerprint(&load(&dir, false))
    );
    let layering = load(&dir, true)
        .race_layering("Wipeout Pulse", &[])
        .unwrap();
    assert!(layering.enabled.iter().any(|m| m.id == "oag.own-rockets"));
}

#[test]
fn its_adds_line_says_effects_on_pulse_and_hd_does_not_list_it() {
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
        let listing = built.listing.iter().find(|m| m.id == "oag.own-rockets");
        listing.map(|m| m.rows.clone())
    };
    assert_eq!(
        adds(oag_pulse::TITLE, true),
        Some(vec!["EFFECTS".to_string()])
    );
    assert_eq!(adds(oag_pulse::TITLE, false), Some(Vec::new()));
    assert_eq!(adds(oag_hd::TITLE, true), None, "not a mod for HD");
}

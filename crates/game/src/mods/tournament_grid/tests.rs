//! The example mod `oag.grid-order`, read off the `assets/mods/examples` submodule and skipped
//! by name where it is not checked out.

use std::path::{Path, PathBuf};

use oag_raceplay::tournament::GridRule;

use super::*;
use crate::settings::mod_settings;

const SETTING: &str = "mod.oag.grid-order.order";

fn examples() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(oag_mod::EXAMPLES);
    let there = dir.join("grid-order/oag-mod.toml").is_file();
    if !there {
        eprintln!("skipped: the mod examples submodule is not checked out");
    }
    there.then_some(dir)
}

fn switched(on: bool) -> crate::settings::Mods {
    let mut switches = crate::settings::Mods::default();
    if on {
        switches.enabled.insert("oag.grid-order".to_string());
    }
    switches
}

fn rule_with(on: bool, pick: Option<&str>) -> Option<GridRule> {
    let mods = Mods::load_from(&[examples()?], &switched(on)).expect("the examples load");
    let mut picks = ModSettings::default();
    if let Some(pick) = pick {
        assert!(mod_settings::set(&mut picks, SETTING, pick));
    }
    Some(rule(&mods, oag_pulse::TITLE, &picks))
}

#[test]
fn the_mod_picks_the_rule_its_setting_names_only_while_it_is_on() {
    let Some(unsaved) = rule_with(true, None) else {
        return;
    };
    assert_eq!(unsaved, GridRule::Standings, "the row's own default");
    assert_eq!(rule_with(true, Some(STANDINGS)), Some(GridRule::Standings));
    assert_eq!(
        rule_with(true, Some(PREVIOUS_LEG)),
        Some(GridRule::PreviousLeg)
    );
    assert_eq!(rule_with(true, Some("by lot")), Some(GridRule::Original));
    assert_eq!(
        rule_with(false, Some(PREVIOUS_LEG)),
        Some(GridRule::Original)
    );
    assert_eq!(rule_with(false, None), Some(GridRule::Original));
}

/// The row's values are the two the engine reads, and a pick of it saved in the profile comes
/// back as the rule.
#[test]
fn the_settings_row_round_trips_through_the_profile() {
    let Some(dir) = examples() else {
        return;
    };
    let module = oag_mod::Mod::open(&dir.join("grid-order")).expect("the mod opens");
    let menu: toml::Table = module
        .menu()
        .expect("reads")
        .expect("a menu.toml")
        .parse()
        .expect("parses");
    let row = &menu["page"][0]["entry"][0];
    assert_eq!(row["setting"].as_str(), Some(SETTING));
    let values: Vec<&str> = row["values"]
        .as_array()
        .expect("values")
        .iter()
        .filter_map(toml::Value::as_str)
        .collect();
    assert_eq!(values, [STANDINGS, PREVIOUS_LEG]);

    let mut settings = crate::settings::Settings::default();
    assert!(mod_settings::set(
        &mut settings.mod_settings,
        SETTING,
        PREVIOUS_LEG
    ));
    settings.mods = switched(true);
    let written = toml::to_string(&settings).expect("writes");
    assert!(
        written.contains("[mod_settings.\"oag.grid-order\"]"),
        "{written}"
    );
    let back: crate::settings::Settings = toml::from_str(&written).expect("reads back");
    let mods = Mods::load_from(&[dir], &back.mods).expect("the examples load");
    assert_eq!(
        rule(&mods, oag_pulse::TITLE, &back.mod_settings),
        GridRule::PreviousLeg
    );
}

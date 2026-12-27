//! Which simulation modules a race runs: the rules modules and the track modules of the
//! mods that are on (`oag_mod::Extension`), for the title, never in an original campaign
//! (`docs/architecture/wasm-extensions/README.md`, section 1.2).
//!
//! Only the manifests are read here; each `.wasm` is read by the race load
//! (`oag_raceplay::extensions::prepare`, on the load thread), so a menu, the MODS page
//! and a vanilla race open no module and build no wasm engine (README 4.5).

use std::sync::Arc;

use oag_raceplay::race_mods::modules::sources_with;

use crate::settings::mod_settings::ModSettings;

/// Sets `options.find_extensions` for a race: the load thread searches the mods that are
/// on (as `switches` has them) for rules modules, or none for a race that stays
/// `vanilla` (an original campaign). A network race takes the modules of the mods it lists
/// in their place (`NetPlay::race_options`). Nothing is read here.
pub fn attach(
    options: &mut oag_raceplay::Options,
    switches: &crate::settings::Mods,
    picks: &ModSettings,
    vanilla: bool,
) {
    options.mods_off = switches.disabled.clone();
    options.find_extensions = (!vanilla).then(|| {
        let switches = switches.clone();
        let picks = picks.clone();
        oag_raceplay::extensions::Finder(Arc::new(move || {
            crate::mods::Mods::load(&switches)
                .map(|mods| sources_with(mods.player(), &picks))
                .map_err(|e| format!("{e:#}"))
        }))
    });
}

/// [`attach`] for a replay: the load thread searches the mods its rebuild mounts
/// ([`crate::mods::Mods::replay_set`] of `listed`), on or off, for the recorded modules.
pub fn attach_listed(
    options: &mut oag_raceplay::Options,
    switches: &crate::settings::Mods,
    picks: &ModSettings,
    listed: &[oag_replay::RaceMod],
) {
    let (switches, picks, listed) = (switches.clone(), picks.clone(), listed.to_vec());
    options.find_extensions = Some(oag_raceplay::extensions::Finder(Arc::new(move || {
        let mods = crate::mods::Mods::load(&switches).map_err(|e| format!("{e:#}"))?;
        let mounted = mods.replay_set(&listed).map_err(|e| e.to_string())?;
        Ok(sources_with(mounted, &picks))
    })));
}

/// The dev overlay's `mods` block for `race`, `None` in a race with no simulation mod.
#[must_use]
pub fn readout(race: &oag_raceplay::Race) -> Option<oag_present::perf::mods::Readout> {
    race.core
        .sim
        .is_modded()
        .then(|| oag_present::perf::mods::Readout {
            modules: race
                .core
                .sim
                .extension_reports()
                .into_iter()
                .map(|r| oag_present::perf::mods::Module {
                    id: r.mod_id,
                    fuel_used: r.fuel_used,
                    fuel_peak: r.fuel_peak,
                    fuel_budget: r.fuel_budget,
                    memory_bytes: r.memory_bytes,
                    memory_peak: r.memory_peak,
                    memory_cap: r.memory_cap,
                    state_bytes: r.state_bytes,
                    call_us: r.call_us,
                    faulted: r.faulted,
                })
                .collect(),
        })
}

#[cfg(test)]
mod tests {
    use oag_raceplay::race_mods::modules::sources;

    use super::*;

    /// A mod's `[strings]` and `[icons]` reach the race's source, and an icon is read
    /// through its reader, from a folder and from a zip alike.
    #[test]
    fn a_mods_strings_files_and_icons_reach_its_source() {
        let dir = oag_testdata::scratch::dir("modext");
        std::fs::create_dir_all(dir.join("ext")).unwrap();
        std::fs::create_dir_all(dir.join("ui")).unwrap();
        std::fs::write(dir.join("ext/m.wasm"), b"\0asm").unwrap();
        std::fs::write(dir.join("ui/badge.png"), b"png bytes").unwrap();
        std::fs::create_dir_all(dir.join("strings")).unwrap();
        std::fs::write(
            dir.join("strings/english.toml"),
            "[strings]\nboost = { text = \"BOOST\", human = true }\nonly_english = { text = \"E\", human = true }\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("strings/german.toml"),
            "[strings]\nboost = { text = \"SCHUB\", human = true }\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("oag-mod.toml"),
            r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.hudmod"
name = "Hud mod"
version = "1.0.0"
authors = ["A. Modder"]
license = "MIT"
description = "Strings and icons."

[extension]
simulation = true
api = 1

[extension.rules]
module = "ext/m.wasm"

[icons]
badge = "ui/badge.png"
"#,
        )
        .unwrap();
        let module = oag_mod::Mod::open(&dir).unwrap();
        let found = sources([&module]);
        assert_eq!(found.len(), 1);
        let text = |language: Option<&str>, id: &str| (found[0].strings)(language).get(id).cloned();
        assert_eq!(text(Some("German"), "boost").as_deref(), Some("SCHUB"));
        assert_eq!(
            text(Some("French"), "boost").as_deref(),
            Some("BOOST"),
            "English"
        );
        assert_eq!(text(None, "boost").as_deref(), Some("BOOST"));
        assert_eq!(
            text(Some("german"), "only_english").as_deref(),
            Some("E"),
            "over English"
        );
        assert_eq!(text(Some("german"), "nope"), None);
        assert_eq!(found[0].icons.len(), 1);
        assert_eq!(found[0].icons[0].name, "badge");
        assert_eq!((found[0].icons[0].read)().unwrap(), b"png bytes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A mod's choice rows reach its source as indices into each row's `values`: the saved
    /// value, else the row's `default`, else the first value for one the row does not list.
    #[test]
    fn a_mods_choice_rows_reach_its_source_as_indices_into_their_values() {
        let dir = oag_testdata::scratch::dir("modopt");
        std::fs::create_dir_all(dir.join("ext")).unwrap();
        std::fs::write(dir.join("ext/m.wasm"), b"\0asm").unwrap();
        std::fs::write(
            dir.join("menu.toml"),
            r#"
[[page]]
id = "p"
title = "P"
[[page.entry]]
kind = "choice"
label = "A"
setting = "mod.test.opt.quality"
values = ["low", "medium", "high"]
default = "high"
[[page.entry]]
kind = "toggle"
label = "B"
setting = "mod.test.opt.flag"
[[page.entry]]
kind = "choice"
label = "C"
setting = "mod.test.opt.mode"
values = ["x", "y"]
scope = "view"
[[page.entry]]
kind = "choice"
label = "Other mod's"
setting = "mod.other.thing"
values = ["a", "b"]
"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("oag-mod.toml"),
            r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }
[mod]
id = "test.opt"
name = "Opt"
version = "1.0.0"
authors = ["x"]
license = "MIT"
description = "d"
[extension]
simulation = true
api = 1
memory_pages = 2
state_bytes = 8
[extension.rules]
module = "ext/m.wasm"
"#,
        )
        .unwrap();
        let module = oag_mod::Mod::open(&dir).unwrap();
        let picks = |saved: &[(&str, &str)]| {
            let mut table = ModSettings::new();
            for (key, value) in saved {
                crate::settings::mod_settings::set(
                    &mut table,
                    &format!("mod.test.opt.{key}"),
                    value,
                );
            }
            sources_with([&module], &table)[0].options
        };
        assert_eq!(
            picks(&[]).sim,
            [2, 0, 0, 0],
            "high by default, the other rows first"
        );
        assert!(!picks(&[]).differs(), "nothing saved: no view call");
        // Row 1 (`mode`) is a view row: the simulation reads its default, the view call the pick.
        let both = picks(&[("quality", "low"), ("mode", "y")]);
        assert_eq!(both.sim, [0, 0, 0, 0]);
        assert_eq!(both.view, [0, 1, 0, 0]);
        assert_eq!(both.view_rows, 0b10);
        assert_eq!(
            both.identity().collect::<Vec<_>>(),
            Vec::<(usize, u8)>::new()
        );
        assert_eq!(picks(&[("quality", "medium")]).sim, [1, 0, 0, 0]);
        assert_eq!(
            picks(&[("quality", "medium")])
                .identity()
                .collect::<Vec<_>>(),
            [(0, 1)]
        );
        assert_eq!(
            picks(&[("quality", "gone")]).sim,
            [0, 0, 0, 0],
            "a value the row does not list"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

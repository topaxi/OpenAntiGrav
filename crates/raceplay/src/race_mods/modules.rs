//! The simulation modules of a race's mods as the load reads them ([`Source`]): one builder for
//! every machine that runs a race, so a host's modules and its clients' are the same files under
//! the same picks. Only manifests and menu files are read here; a `.wasm` is read by the load
//! ([`crate::extensions::prepare`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use oag_replay::RaceMod;

use super::mounting::files_reader;
use crate::extensions::{
    Declared, IconSource, OPTIONS, Picks, Reader, Scope, Source, StringsReader,
};

/// What the player picked on the mods' own menu rows: mod id, then key, then the value.
pub type SavedPicks = BTreeMap<String, BTreeMap<String, String>>;

/// The rules and track modules of `mods`, in id order, with no saved picks. The race load keeps
/// the ones for its title.
#[must_use]
pub fn sources<'a>(mods: impl IntoIterator<Item = &'a oag_mod::Mod>) -> Vec<Source> {
    sources_with(mods, &SavedPicks::new())
}

/// [`sources`] with the picks the mods' own menu rows saved ([`options_of`]).
#[must_use]
pub fn sources_with<'a>(
    mods: impl IntoIterator<Item = &'a oag_mod::Mod>,
    settings: &SavedPicks,
) -> Vec<Source> {
    let mut found: Vec<Source> = mods
        .into_iter()
        .flat_map(|m| {
            let Some(extension) = m.manifest.extension.as_ref() else {
                return Vec::new();
            };
            let source = |module: &String, scope: Scope| Source {
                mod_id: m.manifest.id.clone(),
                version: m.manifest.version.to_string(),
                module: module.clone(),
                titles: m.manifest.titles.clone(),
                api: extension.api,
                memory_pages: extension.memory_pages,
                state_bytes: extension.state_bytes,
                drives_ai_pickup: extension.drives_ai_pickup,
                scope,
                read: reader(m, module),
                strings: strings_reader(m),
                icons: m
                    .manifest
                    .icons
                    .iter()
                    .map(|(name, path)| IconSource {
                        name: name.clone(),
                        path: path.clone(),
                        read: reader(m, path),
                    })
                    .collect(),
                effects: m
                    .manifest
                    .effects
                    .iter()
                    .map(|(name, effect)| (name.clone(), effect.file.clone()))
                    .collect(),
                shaders: m
                    .manifest
                    .shaders
                    .iter()
                    .map(|(name, path)| (name.clone(), path.clone()))
                    .collect(),
                sounds: m
                    .manifest
                    .sounds
                    .iter()
                    .map(|(name, path)| (name.clone(), path.clone()))
                    .collect(),
                files: files_reader(m),
                options: options_of(m, settings),
                pickup: m.manifest.pickup.clone(),
                pickup_titles: m.manifest.pickup_titles.clone(),
                pickup_odds: m.manifest.pickup_odds.clone(),
                channels: Declared {
                    publishes: m.manifest.channels.publishes.clone(),
                    listens: m.manifest.channels.listens.clone(),
                },
            };
            let rules = extension
                .rules
                .iter()
                .map(|rules| source(&rules.module, Scope::Rules));
            let track = extension.track.iter().map(|t| {
                let scope = if extension.simulation {
                    Scope::Track
                } else {
                    Scope::Picture
                };
                source(&t.module, scope(m.local_path(&t.track)))
            });
            rules.chain(track).collect()
        })
        .collect();
    found.sort_by(|a, b| a.mod_id.cmp(&b.mod_id));
    found
}

/// The player's picks on the mod's own `choice` rows, as indices into each row's `values`:
/// the rows of its `menu.toml` pages whose `setting` is `mod.<id>.<key>`, in file order, the
/// first [`OPTIONS`] of them. A row with nothing saved takes its `default`,
/// and a value the row does not list is index 0. What `Observation::option` reads.
///
/// A row's `scope` is `sim` (the default) or `view`: the simulation call reads a `view` row's
/// default, only the view call reads the saved pick ([`Picks`]).
pub fn options_of(module: &oag_mod::Mod, settings: &SavedPicks) -> Picks {
    let mut picks = Picks::default();
    let Ok(Some(text)) = module.menu() else {
        return picks;
    };
    let Ok(menu) = text.parse::<toml::Table>() else {
        return picks;
    };
    let id = &module.manifest.id;
    let prefix = format!("mod.{id}.");
    let rows = menu
        .get("page")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|page| page.get("entry")?.as_array())
        .flatten()
        .filter(|row| row.get("kind").and_then(toml::Value::as_str) == Some("choice"))
        .filter_map(|row| {
            let key = row.get("setting")?.as_str()?.strip_prefix(&prefix)?;
            let values = row.get("values")?.as_array()?;
            let default = row.get("default").and_then(toml::Value::as_str);
            let view = row.get("scope").and_then(toml::Value::as_str) == Some("view");
            Some((key, values, default, view))
        });
    for (row, (key, values, default, view)) in rows.take(OPTIONS).enumerate() {
        let index = |name: Option<&str>| {
            values
                .iter()
                .position(|value| value.as_str() == name)
                .map_or(0, |at| u8::try_from(at).unwrap_or(0))
        };
        let saved = settings.get(id).and_then(|keys| keys.get(key));
        let pick = index(saved.map(String::as_str).or(default));
        picks.view[row] = pick;
        picks.sim[row] = if view { index(default) } else { pick };
        picks.view_rows |= u8::from(view) << row;
    }
    picks
}

/// The mod's own text for a language: `strings/english.toml` with `strings/<language>.toml`
/// over it, the files its menu rows already use ([`oag_mod::Mod::strings`]). Read when the race
/// loads; a file that is missing or does not parse is skipped. Text is drawn and never reaches
/// the simulation, so a build that draws nothing reads none.
#[cfg(feature = "view")]
fn strings_reader(module: &oag_mod::Mod) -> StringsReader {
    // A clone, not the label: a mod held in memory has no path to open again.
    let module = module.clone();
    Arc::new(move |language| {
        let mut table = oag_ui::language::StringTable::default();
        let mut languages = vec!["english".to_string()];
        languages.extend(
            language
                .map(str::to_ascii_lowercase)
                .filter(|l| l != "english"),
        );
        for language in languages {
            if let Ok(Some(text)) = module.strings(&language) {
                let _ = oag_ui::strings::overlay_text(&mut table, &text);
            }
        }
        table
            .ids()
            .filter_map(|id| table.get(id).map(|text| (id.to_string(), text.to_string())))
            .collect()
    })
}

#[cfg(not(feature = "view"))]
fn strings_reader(_: &oag_mod::Mod) -> StringsReader {
    Arc::new(|_| std::collections::BTreeMap::new())
}

/// Reads the file `name` of `module` when the race loads.
fn reader(module: &oag_mod::Mod, name: &str) -> Reader {
    let files = files_reader(module);
    let name = name.to_string();
    let label = module.label();
    Arc::new(move || files(&name).map_err(|e| format!("{label}: {e}")))
}

/// `picks` as a [`RaceMod`] lists them: the `sim` rows that are not at index 0.
#[must_use]
pub fn listed_picks(picks: &Picks) -> Vec<(u8, u8)> {
    picks
        .identity()
        .map(|(row, pick)| (u8::try_from(row).unwrap_or(u8::MAX), pick))
        .collect()
}

/// The modules a network race that lists `listed` runs, of the mods `mounted` for it. Every
/// `sim` row takes the pick the list carries, 0 where it carries none, so each machine hands
/// its module the host's picks; a `view` row keeps this machine's own from `settings`.
#[must_use]
pub fn network_sources<'a>(
    mounted: impl IntoIterator<Item = &'a oag_mod::Mod>,
    listed: &[RaceMod],
    settings: &SavedPicks,
) -> Vec<Source> {
    let entry = |id: &str| listed.iter().find(|entry| entry.id == id);
    let mut found = sources_with(
        mounted
            .into_iter()
            .filter(|m| entry(&m.manifest.id).is_some()),
        settings,
    );
    for source in &mut found {
        let mut picks = [0; OPTIONS];
        for &(row, pick) in entry(&source.mod_id).map_or(&[][..], |entry| &entry.picks) {
            if let Some(slot) = picks.get_mut(usize::from(row)) {
                *slot = pick;
            }
        }
        source.options = source.options.with_sim_picks(&picks);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A joiner's own saved pick on a `sim` row never reaches a network race: the host's does,
    /// and a row the list leaves out is the host's index 0, not this machine's pick or default.
    #[test]
    fn a_network_race_takes_the_hosts_sim_picks_and_keeps_this_machines_view_picks() {
        let dir = oag_testdata::scratch::dir("network-picks");
        std::fs::create_dir_all(dir.join("ext")).unwrap();
        std::fs::write(dir.join("ext/m.wasm"), b"\0asm").unwrap();
        let row = |key: &str, more: &str| {
            format!(
                "[[page.entry]]\nkind = \"choice\"\nlabel = \"{key}\"\n\
                 setting = \"mod.test.net.{key}\"\nvalues = [\"a\", \"b\", \"c\"]\n{more}\n"
            )
        };
        std::fs::write(
            dir.join("menu.toml"),
            format!(
                "[[page]]\nid = \"p\"\ntitle = \"P\"\n{}{}{}",
                row("first", ""),
                row("second", "default = \"c\""),
                row("look", "scope = \"view\""),
            ),
        )
        .unwrap();
        std::fs::write(
            dir.join("oag-mod.toml"),
            r#"toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }
[mod]
id = "test.net"
name = "Net"
version = "1.0.0"
authors = ["x"]
license = "MIT"
description = "d"
[extension]
simulation = true
api = 1
[extension.rules]
module = "ext/m.wasm"
"#,
        )
        .unwrap();
        let module = oag_mod::Mod::open(&dir).unwrap();
        let saved = |first: &str, look: &str| {
            SavedPicks::from([(
                "test.net".to_string(),
                BTreeMap::from([
                    ("first".to_string(), first.to_string()),
                    ("look".to_string(), look.to_string()),
                ]),
            )])
        };
        let host = options_of(&module, &saved("b", "a"));
        let listed = RaceMod {
            id: "test.net".to_string(),
            picks: listed_picks(&host),
            ..RaceMod::default()
        };
        let mine = saved("c", "c");
        let joined = network_sources([&module], std::slice::from_ref(&listed), &mine);
        assert_eq!(joined.len(), 1);
        assert_eq!(joined[0].options.sim, host.sim);
        assert_eq!(joined[0].options.sim, [1, 2, 0, 0]);
        assert_eq!(joined[0].options.view, [1, 2, 2, 0]);
        // The list carries nothing for a row at index 0.
        let zero = RaceMod {
            picks: Vec::new(),
            ..listed
        };
        let joined = network_sources([&module], &[zero], &mine);
        assert_eq!(joined[0].options.sim, [0; 4]);
        // A mod the race does not list runs nothing, whatever is mounted.
        assert!(network_sources([&module], &[], &mine).is_empty());
    }
}

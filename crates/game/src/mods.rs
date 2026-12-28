//! Mods in the running game: finding them, building the menu tree from the
//! title's own main menu plus their rows, and saying what each one did.
//!
//! The format and the reader are `oag_mod`; the merge is
//! `oag_ui::menu::Definition::build`. This is the composition root's half: where
//! to look, which title and language the tree is built for, and what to do with a
//! mod that does not fit - leave it out and name it, never stop the game.
//! ADR-0066.

use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::{Context, Result};
use oag_ui::language::StringTable;
use oag_ui::menu::{Added, Definition, Error, For, ModMenu, RowItem};
use oag_ui::strings;

pub mod build_limits;
pub mod order;
pub mod race_mods;
pub mod tournament_grid;
use build_limits::BuildLimits;
use oag_raceplay::race_mods::mounting::{
    FALLBACK_DIR, enabled_of, fallbacks_of, has_fallback_entries, pack_platform,
};

/// The title a texture pack's `[games]` serial belongs to, as a mod's `titles` spells it.
fn pack_title(serial: &str) -> Option<String> {
    oag_source::title::by_serial(serial).map(|title| title.slug())
}

/// Whether `manifest` is a PCSX2 pack for a disc serial none of our titles ships (another
/// game's pack, such as Fusion's): its files are keyed to GS memory of that disc, so it can
/// draw nothing here. A PPSSPP pack with serials we do not list stays offered for every title
/// (`docs/tools/mods.md`, "Texture packs"); an author's own `titles` always counts.
fn is_pack_for_no_title(manifest: &oag_mod::Manifest) -> bool {
    manifest.titles.is_empty()
        && manifest.texture_pack.as_ref().is_some_and(|pack| {
            pack.format == oag_mod::PackFormat::Pcsx2
                && !pack.serials.is_empty()
                && pack.serials.iter().all(|s| pack_title(s).is_none())
        })
}

/// Whether `module` is for a source of `platform`. A mod is, except one that is a texture pack
/// and nothing of ours besides: a pack is the platform of its emulator's alone
/// ([`pack_platform`]).
#[must_use]
pub fn is_for_platform(module: &oag_mod::Mod, platform: oag_assets::Platform) -> bool {
    module.manifest.texture_pack.is_none()
        || module.has_texture_file()
        || pack_is_for(module, platform)
}

/// Whether `module` is a texture pack made for `platform`.
#[must_use]
pub fn pack_is_for(module: &oag_mod::Mod, platform: oag_assets::Platform) -> bool {
    module
        .manifest
        .texture_pack
        .as_ref()
        .is_some_and(|pack| pack_platform(pack.format) == platform)
}

/// Whether `module` replaces pictures, as a texture pack or by its own texture file. The front
/// end's faces and models are built with the shell, so switching or reordering such a mod
/// reloads it.
#[must_use]
pub fn changes_pictures(module: &oag_mod::Mod) -> bool {
    module.manifest.texture_pack.is_some() || module.has_texture_file()
}

#[derive(Debug)]
/// The mods this run has: the built-in extras and what the search found.
///
/// **The one place a mod the player turned off is gated.** Every consumer reaches the
/// loaded mods through [`Self::player`] (campaigns, pilots, tracks, the LAN fingerprint)
/// or [`Self::build`] (menu rows, strings), and both skip a mod in the disabled set
/// (`settings::Mods::disabled`). Only the MODS page's listing still names it, so it can
/// be turned back on.
pub struct Mods {
    extras: oag_mod::Mod,
    /// Every mod the search opened, on or off, in load order ([`order`]): of two setting one
    /// thing the first wins.
    player: Vec<oag_mod::Mod>,
    /// The ids the player turned off.
    disabled: BTreeSet<String>,
    /// What this build can do with a mod.
    limits: BuildLimits,
    /// Each candidate the search left out, with the reason.
    pub failed: Vec<oag_mod::Failed>,
}

#[derive(Debug)]
/// A tree built for one title and language.
pub struct Built {
    /// The tree.
    pub definition: Definition,
    /// What each mod added, extras first.
    pub added: Vec<Added>,
    /// The strings the tree's labels were resolved against.
    pub strings: StringTable,
    /// Lines for the load report: every mod, its version, licence and rows.
    pub report: Vec<String>,
    /// One entry per mod for the MODS page: the built-in first, then what loaded, then
    /// what was left out with its error.
    pub listing: Vec<Listing>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// One mod as the MODS page shows it. The page and the load report are built from the
/// same facts in the same call, so they cannot name different things.
pub struct Listing {
    /// The mod's id; for a candidate that never opened, its file name.
    pub id: String,
    /// The name a player reads; the file name for a candidate that never opened.
    pub name: String,
    /// The mod's release, empty for a candidate that never opened.
    pub version: String,
    /// Who made it.
    pub authors: Vec<String>,
    /// `None` for a candidate that never opened.
    pub license: Option<oag_mod::License>,
    /// The ids of the menu rows it added.
    pub rows: Vec<String>,
    /// Whether this is the built-in mod.
    pub builtin: bool,
    /// The player's switch for it: `None` for a candidate that never opened (its id is a
    /// file name, nothing to switch). The built-in is always `Some(true)`.
    pub enabled: Option<bool>,
    /// What the mod is when the player has not switched it: off for a texture pack.
    pub default_enabled: bool,
    /// Whether the mod is a texture pack, which adds no rows.
    pub texture_pack: bool,
    /// Whether the mod replaces pictures ([`changes_pictures`]).
    pub pictures: bool,
    /// Whether the mod declares a shader of its own (`[shaders]`), which is what MOD SHADERS
    /// switches.
    pub shaders: bool,
    /// Why it is not in the game, when it is not.
    pub error: Option<String>,
    /// What of it is left out while the mod itself is in, as detail lines (label,
    /// value): the mod a campaign needs that is off or missing, or a campaign file that
    /// did not compile ([`note_left_out`]). The log has the whole reason.
    pub problems: Vec<(String, String)>,
    /// The channels its modules and its track files send, and the ones it hears
    /// (`[channels]`; the track files' own `publishes` count as sent).
    pub publishes: Vec<String>,
    /// See [`Self::publishes`].
    pub listens: Vec<String>,
}

/// The string id and English text of each label and word the MODS page draws.
pub mod words {
    /// `ID`, `VERSION`, `AUTHORS`, `LICENSE` and `ADDS`.
    pub const ID: (&str, &str) = ("OAG_MODS_ID", "ID");
    /// See [`ID`].
    pub const VERSION: (&str, &str) = ("OAG_MODS_VERSION", "VERSION");
    /// See [`ID`].
    pub const AUTHORS: (&str, &str) = ("OAG_MODS_AUTHORS", "AUTHORS");
    /// See [`ID`].
    pub const LICENSE: (&str, &str) = ("OAG_MODS_LICENSE", "LICENSE");
    /// See [`ID`].
    pub const ADDS: (&str, &str) = ("OAG_MODS_ADDS", "ADDS");
    /// A mod with no licence, visibly marked.
    pub const NO_LICENSE: (&str, &str) = ("OAG_MODS_NO_LICENSE", "NO LICENSE STATED");
    /// A licence kept in a file of the mod; `%s` is the file.
    pub const LICENSE_FILE: (&str, &str) = ("OAG_MODS_LICENSE_FILE", "SEE %s");
    /// A mod that added no row.
    pub const NOTHING: (&str, &str) = ("OAG_MODS_NOTHING", "NOTHING");
    /// What a texture pack that is on adds.
    pub const TEXTURE_PACK: (&str, &str) = ("OAG_MODS_TEXTURE_PACK", "TEXTURES");
    /// What a mod with fallback entries for the title adds beside its rows.
    pub const GAME_FILES: (&str, &str) = ("OAG_MODS_GAME_FILES", "GAME FILES");
    /// What a mod whose `[effects]` take over a trigger of this source adds beside its rows.
    pub const EFFECTS: (&str, &str) = ("OAG_MODS_EFFECTS", "EFFECTS");
    /// What a mod with `[weapon-stats]` for the title adds beside its rows.
    pub const WEAPON_TUNING: (&str, &str) = ("OAG_MODS_WEAPON_TUNING", "WEAPON TUNING");
    /// The ADDS line of a mod the player turned off: it adds nothing while off.
    pub const TURNED_OFF: (&str, &str) = ("OAG_MODS_TURNED_OFF", "NOTHING, TURNED OFF");
    /// The footer's Square prompt on a row of the list.
    pub const TOGGLE: (&str, &str) = ("OAG_MODS_TOGGLE", "TURN ON/OFF");
    /// The ENABLED row's two values.
    pub const ON: (&str, &str) = ("OAG_MODS_ON", "ON");
    /// See [`ON`].
    pub const OFF: (&str, &str) = ("OAG_MODS_OFF", "OFF");
    /// The built-in's ENABLED row, one value: it carries OPTIONS, this page's own row and
    /// QUIT, so turning it off would leave no way back here. Not dimmed: a dimmed value's
    /// reason draws in the note slot, over the first detail line on Pulse.
    pub const ALWAYS_ON: (&str, &str) = ("OAG_MODS_ALWAYS_ON", "ALWAYS ON");
    /// Why a candidate that never opened has no switch.
    pub const NOT_LOADED: (&str, &str) = ("OAG_MODS_NOT_LOADED", "DID NOT LOAD: NOTHING TO SWITCH");
    /// Why a mod whose simulation module this build cannot run has no switch.
    pub const NO_EXTENSIONS: (&str, &str) =
        ("OAG_MODS_NO_EXTENSIONS", "THIS BUILD CANNOT RUN MOD CODE");
    /// The detail line of a campaign file that did not compile; the value is the file.
    pub const LEFT_OUT: (&str, &str) = ("OAG_MODS_LEFT_OUT", "LEFT OUT");
    /// The detail line naming a mod a campaign races a track of, which is off or missing.
    pub const NEEDS: (&str, &str) = ("OAG_MODS_NEEDS", "NEEDS");
    /// After the needed mod's name: it is installed and turned off.
    pub const NEEDS_OFF: (&str, &str) = ("OAG_MODS_NEEDS_OFF", "%s, OFF");
    /// After the needed mod's id: no such mod is installed.
    pub const NEEDS_MISSING: (&str, &str) = ("OAG_MODS_NEEDS_MISSING", "%s, MISSING");
    /// After NEEDS: a title's disc the mod draws from, and this machine has none of; `%s` is the title.
    pub const NEEDS_DISC: (&str, &str) = ("OAG_MODS_NEEDS_DISC", "%s DISC");
    /// The detail line naming the event channels a mod sends.
    pub const SENDS: (&str, &str) = ("OAG_MODS_SENDS", "SENDS");
    /// The detail line naming the event channels a mod hears.
    pub const HEARS: (&str, &str) = ("OAG_MODS_HEARS", "HEARS");
    /// The warning line naming a channel a mod hears that no loaded mod or track sends.
    pub const NO_ONE_SENDS: (&str, &str) = ("OAG_MODS_NO_ONE_SENDS", "NO ONE SENDS");
    /// The page RACE CAMPAIGN opens once a mod adds a campaign (ADR-0077).
    pub const CAMPAIGN_PICKER: (&str, &str) = ("OAG_MENU_CAMPAIGN_PICKER", "CAMPAIGNS");
    /// The campaign picker's last row, which opens the campaign editor.
    pub const CAMPAIGN_EDITOR: (&str, &str) = ("OAG_MENU_CAMPAIGN_EDITOR", "NEW CAMPAIGN");
    /// That row's second line.
    pub const CAMPAIGN_EDITOR_SUBTITLE: (&str, &str) = (
        "OAG_MENU_CAMPAIGN_EDITOR_SUBTITLE",
        "Build your own campaign",
    );
    /// The ORDER row's value: this mod's place in the load order, `%s`, of how many, `%s`.
    pub const ORDER_OF: (&str, &str) = ("OAG_MODS_ORDER_OF", "%s OF %s");
    /// The built-in mod's mark after its name.
    pub const BUILT_IN: (&str, &str) = ("OAG_MODS_BUILT_IN", "BUILT IN");
}

/// Longest value the page draws before it cuts with `...`: the front end's wide face leaves
/// about this much between the longest label (`AUTHORS`) and the right margin on a PSP-shaped
/// screen.
const VALUE_CHARS: usize = 22;

fn fit(text: &str) -> String {
    cut(text, VALUE_CHARS)
}

fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let keep: String = text.chars().take(most - 3).collect();
    format!("{keep}...")
}

/// The page the mods are listed on, one row each.
pub const PAGE: &str = "mods";
/// The page a row of the list opens: one mod's switch, settings and detail lines.
pub const DETAIL: &str = "mod_detail";
/// The setting of the list page's template row; each mod's row is `<ITEM>.<mod id>`.
pub const ITEM: &str = "mods.row";
/// The detail page's MOD row. Never persisted: it only says which mod the page is about.
pub const SELECTED: &str = "mods.selected";
/// The detail page's ENABLED row: the switch of the mod [`SELECTED`] is on, stored in
/// `settings::Mods::disabled` rather than under this key.
pub const ENABLED: &str = "mods.enabled";
/// The detail page's ORDER row: the place of the mod [`SELECTED`] is on in the load order,
/// stored in `settings::Mods::order` rather than under this key.
pub const ORDER: &str = "mods.order";

/// Longest name a list row draws before it cuts with `...`, beside a value as long as
/// `ALWAYS ON`.
const NAME_CHARS: usize = 24;

/// How many letters of a mod's name a list row may hold on a front end with this `skin`: `None`
/// where the row's own selected label scrolls when it is too wide (the bare-text rows,
/// `oag_ui_screens::marquee`), [`NAME_CHARS`] where the row is a fixed box (Wipeout HD's list).
#[must_use]
pub fn name_room(skin: &oag_ui::menu::Skin) -> Option<usize> {
    skin.blocks().is_some().then_some(NAME_CHARS)
}

/// The mod a list row's setting is about.
#[must_use]
pub fn item_of(setting: &str) -> Option<&str> {
    setting.strip_prefix(ITEM)?.strip_prefix('.')
}

/// Replaces the list page's template row with one row per mod, in `listing`'s order.
/// A mod that did not load, or is left out, has its error under the rows.
pub fn expand(
    definition: &mut Definition,
    listing: &[Listing],
    strings: &StringTable,
    name_room: Option<usize>,
) {
    let items: Vec<RowItem> = listing
        .iter()
        .map(|mod_| {
            let (mut values, current) = switch_for(mod_, strings);
            if let Some(error) = &mod_.error {
                values = values
                    .into_iter()
                    .map(|choice| choice.unusable(error.clone()))
                    .collect();
            }
            RowItem {
                id: mod_.id.clone(),
                label: name_room.map_or_else(|| mod_.name.clone(), |room| cut(&mod_.name, room)),
                detail: None,
                values,
                current: current.to_string(),
            }
        })
        .collect();
    definition.expand_rows(oag_ui::menu::ValueSource::ModList, &items);
}

/// Opens the detail page for the mod `id`: the MOD row on it, then the page walked into, so
/// BACK returns to the list.
pub fn open_item(
    model: &mut oag_ui::menu::Menu,
    id: &str,
    listing: &[Listing],
    strings: &StringTable,
) {
    reseat(model, id, listing, strings);
    model.push(DETAIL);
}

/// The choices for `ValueSource::ModSwitch`, for the mod the MOD row holds, and the value
/// to seed: `on`/`off`, or the one dimmed value a mod that cannot be switched holds.
#[must_use]
pub fn switch_for(
    listing: &Listing,
    strings: &StringTable,
) -> (Vec<oag_ui::menu::Choice>, &'static str) {
    let say = |(id, english): (&str, &str)| strings.get_or_fallback(id, english).to_string();
    let word = |value, words| {
        oag_ui::menu::value_words::word(strings, value).unwrap_or_else(|| say(words))
    };
    let on = oag_ui::menu::Choice::labelled("on", word("on", words::ON));
    let off = oag_ui::menu::Choice::labelled("off", word("off", words::OFF)).switching_off();
    match listing.enabled {
        _ if listing.builtin => (
            vec![oag_ui::menu::Choice::labelled("on", say(words::ALWAYS_ON))],
            "on",
        ),
        None => (vec![off.unusable(say(words::NOT_LOADED))], "off"),
        Some(enabled) => (vec![on, off], if enabled { "on" } else { "off" }),
    }
}

/// Puts what `installed` left out on its mods' MODS entries: a NEEDS line per mod a
/// campaign races a track of that is off (by its name) or missing (by its id), else a
/// LEFT OUT line naming the campaign file.
pub fn note_left_out(
    listing: &mut [Listing],
    installed: &crate::campaign::custom::Installed,
    strings: &StringTable,
) {
    let say = |(id, english): (&str, &str)| strings.get_or_fallback(id, english).to_string();
    for (mod_id, other, off) in &installed.needs {
        let value = if *off {
            let name = (listing.iter())
                .find(|entry| &entry.id == other)
                .map_or_else(|| other.clone(), |entry| entry.name.clone());
            say(words::NEEDS_OFF).replace("%s", &name)
        } else {
            say(words::NEEDS_MISSING).replace("%s", other)
        };
        if let Some(entry) = listing.iter_mut().find(|entry| &entry.id == mod_id) {
            let line = (say(words::NEEDS), value);
            if !entry.problems.contains(&line) {
                entry.problems.push(line);
            }
        }
    }
    for (mod_id, title) in &installed.needs_discs {
        if let Some(entry) = listing.iter_mut().find(|entry| &entry.id == mod_id) {
            let line = (
                say(words::NEEDS),
                say(words::NEEDS_DISC).replace("%s", &title.to_ascii_uppercase()),
            );
            if !entry.problems.contains(&line) {
                entry.problems.push(line);
            }
        }
    }
    for (mod_id, reason) in &installed.failed {
        let needs = installed.needs.iter().any(|(m, _, _)| m == mod_id);
        let file = reason.split(':').next().unwrap_or(reason);
        if let Some(entry) = listing.iter_mut().find(|entry| &entry.id == mod_id)
            && !needs
        {
            let name = file.rsplit('/').next().unwrap_or(file).to_string();
            entry.problems.push((say(words::LEFT_OUT), name));
        }
    }
}

/// Puts a NO ONE SENDS line on each mod that is on and hears a channel no mod that is on
/// (or track file of one) sends. A warning, never a refusal: the sender may simply be off.
pub fn note_channels(listing: &mut [Listing], strings: &StringTable) {
    let say = |(id, english): (&str, &str)| strings.get_or_fallback(id, english).to_string();
    let on = |entry: &Listing| entry.error.is_none() && entry.enabled != Some(false);
    let sent: BTreeSet<String> = (listing.iter())
        .filter(|entry| on(entry))
        .flat_map(|entry| entry.publishes.iter().cloned())
        .collect();
    for entry in listing.iter_mut().filter(|entry| on(entry)) {
        for channel in entry.listens.clone() {
            if !sent.contains(&channel) {
                let line = (say(words::NO_ONE_SENDS), channel);
                if !entry.problems.contains(&line) {
                    entry.problems.push(line);
                }
            }
        }
    }
}

/// The id of the mod the MODS page's MOD row is on, open or not.
///
/// The row is stored nowhere (a settings key would be the wrong place for a cursor), so a menu
/// model built again starts on the first mod: a rebuild that keeps the player where they stood
/// reads this off the old model and [`reseat`]s the new one.
#[must_use]
pub fn selection(model: &oag_ui::menu::Menu) -> Option<String> {
    let held = model
        .definition()
        .pages
        .iter()
        .flat_map(|page| page.entries.iter())
        .find(|entry| entry.setting() == Some(SELECTED))
        .and_then(oag_ui::menu::Entry::chosen)?;
    let oag_ui::menu::Value::Text(id) = held else {
        return None;
    };
    Some(id)
}

/// The mod the MODS page's MOD row is on, open or not.
#[must_use]
pub fn selected<'a>(model: &oag_ui::menu::Menu, listing: &'a [Listing]) -> Option<&'a Listing> {
    let id = selection(model)?;
    listing.iter().find(|mod_| mod_.id == id)
}

/// Puts the MOD row of a menu model built again on the mod `id` and gives the ENABLED row
/// that mod's switch.
pub fn reseat(
    model: &mut oag_ui::menu::Menu,
    id: &str,
    listing: &[Listing],
    strings: &StringTable,
) {
    model.seed(SELECTED, &oag_ui::menu::Value::Text(id.to_string()));
    resupply_switch(model, listing, strings);
}

/// Stands a model built again where `trail` was, the MOD row on `held`; returns whether every
/// page of the trail exists. The MOD row first: the rows it offers (SETTINGS, ORDER) must be on
/// the page for the cursor to be put back on one.
pub fn restore(
    model: &mut oag_ui::menu::Menu,
    trail: &[oag_ui::menu::Spot],
    held: Option<&str>,
    listing: &[Listing],
    strings: &StringTable,
) -> bool {
    if let Some(id) = held {
        reseat(model, id, listing, strings);
    }
    model.restore_trail(trail)
}

/// Takes MOD SHADERS off its page while no mod that is on declares a shader: there is nothing
/// to switch. The stored setting is not touched. Called once the menu is seeded (a parked row is
/// not seeded).
pub fn offer_shader_row(model: &mut oag_ui::menu::Menu, listing: &[Listing]) {
    let drawn = listing
        .iter()
        .any(|entry| entry.shaders && entry.enabled == Some(true) && entry.error.is_none());
    model.offer_choice("graphics.mod_shaders", drawn);
}

/// Supplies and seeds the ENABLED row for whichever mod the MOD row holds.
pub fn resupply_switch(model: &mut oag_ui::menu::Menu, listing: &[Listing], strings: &StringTable) {
    let Some(mod_) = selected(model, listing) else {
        return;
    };
    let (choices, value) = switch_for(mod_, strings);
    model.supply(oag_ui::menu::ValueSource::ModSwitch, &choices);
    model.seed(ENABLED, &oag_ui::menu::Value::Text(value.to_string()));
    resupply_order(model, listing, strings);
    let has_settings = settings_page(model, listing).is_some();
    model.offer(oag_ui::menu::Action::OpenModSettings, has_settings);
}

/// The mods whose order the player chooses: every installed one, in load order.
fn ordered(listing: &[Listing]) -> impl Iterator<Item = &Listing> {
    listing
        .iter()
        .filter(|entry| !entry.builtin && entry.enabled.is_some())
}

/// Supplies and seeds the ORDER row for the mod the MOD row holds, and takes it off the page
/// where there is nothing to order.
fn resupply_order(model: &mut oag_ui::menu::Menu, listing: &[Listing], strings: &StringTable) {
    let ids: Vec<&str> = ordered(listing).map(|entry| entry.id.as_str()).collect();
    let place = selection(model).and_then(|id| ids.iter().position(|held| *held == id));
    let (id, english) = words::ORDER_OF;
    let said = strings.get_or_fallback(id, english);
    let choices: Vec<oag_ui::menu::Choice> = (1..=ids.len())
        .map(|at| {
            let label =
                said.replacen("%s", &at.to_string(), 1)
                    .replacen("%s", &ids.len().to_string(), 1);
            oag_ui::menu::Choice::labelled(at.to_string(), label)
        })
        .collect();
    model.supply(oag_ui::menu::ValueSource::ModOrder, &choices);
    if let Some(at) = place {
        model.seed(ORDER, &oag_ui::menu::Value::Text((at + 1).to_string()));
    }
    model.offer_choice(ORDER, place.is_some() && ids.len() > 1);
}

/// Moves `id` to the 1-based `place` among the mods `listing` orders, and remembers it. A mod
/// remembered and not listed here (another title's) keeps its place. Returns whether anything
/// moved.
pub fn reorder(
    switches: &mut crate::settings::Mods,
    listing: &[Listing],
    id: &str,
    place: usize,
) -> bool {
    let listed: Vec<String> = ordered(listing).map(|entry| entry.id.clone()).collect();
    let Some(moved) = order::moved(&listed, id, place) else {
        return false;
    };
    // The listed mods take the places listed mods held, in their new order.
    let mut next = moved.into_iter();
    let mut remembered: Vec<String> = switches
        .order
        .iter()
        .filter_map(|held| {
            if listed.contains(held) {
                next.next()
            } else {
                Some(held.clone())
            }
        })
        .collect();
    remembered.extend(next);
    switches.order = remembered;
    true
}

/// The settings page (its tree id) of the mod the MOD row is on, when that mod is on and its
/// `menu.toml` names one: what the SETTINGS row opens. An off mod's pages are not in the tree.
#[must_use]
pub fn settings_page(model: &oag_ui::menu::Menu, listing: &[Listing]) -> Option<String> {
    let mod_ = selected(model, listing)?;
    model.definition().mod_settings.get(&mod_.id).cloned()
}

/// Turns `id` on or off in `disabled`. Returns whether anything changed. The built-in is
/// never turned off ([`words::ALWAYS_ON`]).
///
/// `default_enabled` is the mod's own ([`Listing::default_enabled`]): a mod that starts off is
/// switched through `switches.enabled`, every other through `switches.disabled`.
pub fn switch(
    switches: &mut crate::settings::Mods,
    id: &str,
    on: bool,
    default_enabled: bool,
) -> bool {
    if id == oag_mod::extras::ID {
        return false;
    }
    let (set, other) = if default_enabled {
        (&mut switches.disabled, &mut switches.enabled)
    } else {
        (&mut switches.enabled, &mut switches.disabled)
    };
    other.remove(id);
    if on == default_enabled {
        set.remove(id)
    } else {
        set.insert(id.to_string())
    }
}

/// The choices for `ValueSource::Mods`.
#[must_use]
pub fn choices(
    listing: &[Listing],
    strings: &StringTable,
    name_room: Option<usize>,
) -> Vec<oag_ui::menu::Choice> {
    listing
        .iter()
        .map(|mod_| mod_.choice(strings, name_room))
        .collect()
}

/// The detail lines for the mod the MODS page's row is on; `None` off that page.
#[must_use]
pub fn table_for(
    model: &oag_ui::menu::Menu,
    listing: &[Listing],
    strings: &StringTable,
) -> Option<Vec<(String, String)>> {
    if model.page().id != DETAIL {
        return None;
    }
    let room = model
        .visible_rows()
        .saturating_sub(model.page().entries.len());
    selected(model, listing).map(|mod_| mod_.table_within(strings, room))
}

impl Listing {
    fn loaded(
        module: &oag_mod::Mod,
        rows: Vec<String>,
        builtin: bool,
        enabled: bool,
        error: Option<String>,
    ) -> Self {
        let m = &module.manifest;
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            version: m.version.to_string(),
            authors: m.authors.clone(),
            license: Some(m.license.clone()),
            rows,
            builtin,
            enabled: Some(enabled || builtin),
            default_enabled: m.default_enabled,
            texture_pack: m.texture_pack.is_some(),
            pictures: changes_pictures(module),
            shaders: !m.shaders.is_empty(),
            error,
            problems: Vec::new(),
            publishes: m
                .channels
                .publishes
                .iter()
                .cloned()
                .chain(module.track_channels())
                .collect(),
            listens: m.channels.listens.clone(),
        }
    }

    fn failed(failed: &oag_mod::Failed) -> Self {
        Self {
            id: failed.file_name(),
            name: failed.file_name(),
            version: String::new(),
            authors: Vec::new(),
            license: None,
            rows: Vec::new(),
            builtin: false,
            enabled: None,
            default_enabled: true,
            texture_pack: false,
            pictures: false,
            shaders: false,
            error: Some(failed.cause().to_string()),
            problems: Vec::new(),
            publishes: Vec::new(),
            listens: Vec::new(),
        }
    }

    /// The MODS page's choice for this mod: dimmed, with the error as the reason, when it
    /// is not in the game.
    #[must_use]
    pub fn choice(&self, _strings: &StringTable, name_room: Option<usize>) -> oag_ui::menu::Choice {
        let name = name_room.map_or_else(|| self.name.clone(), |room| cut(&self.name, room));
        let choice = oag_ui::menu::Choice::labelled(self.id.clone(), name);
        match &self.error {
            Some(error) => choice.unusable(error.clone()),
            None => choice,
        }
    }

    /// The detail lines under the MODS page's row: label and value, in reading order.
    #[must_use]
    pub fn table(&self, strings: &StringTable) -> Vec<(String, String)> {
        let say = |(id, english): (&str, &str)| strings.get_or_fallback(id, english).to_string();
        // A mod that is not in the game has no detail lines: its error is in the note slot
        // under the rows, where the same line would land.
        let (Some(license), None) = (&self.license, &self.error) else {
            return Vec::new();
        };
        let license = match license {
            oag_mod::License::Spdx(expression) => expression.clone(),
            oag_mod::License::File(path) => say(words::LICENSE_FILE).replace("%s", path),
            oag_mod::License::None => say(words::NO_LICENSE),
        };
        let version = if self.builtin {
            format!("{} {}", self.version, say(words::BUILT_IN))
        } else {
            self.version.clone()
        };
        let adds = if self.enabled == Some(false) {
            say(words::TURNED_OFF)
        } else if self.texture_pack || (self.pictures && self.rows.is_empty()) {
            say(words::TEXTURE_PACK)
        } else if self.rows.is_empty() {
            say(words::NOTHING)
        } else {
            self.rows.join(", ")
        };
        let mut lines = vec![
            (say(words::ID), fit(&self.id)),
            (say(words::VERSION), fit(&version)),
            (say(words::AUTHORS), fit(&self.authors.join(", "))),
            (say(words::LICENSE), fit(&license)),
            (say(words::ADDS), fit(&adds)),
        ];
        for (word, channels) in [
            (words::SENDS, &self.publishes),
            (words::HEARS, &self.listens),
        ] {
            if self.enabled != Some(false) && !channels.is_empty() {
                lines.push((say(word), fit(&channels.join(", "))));
            }
        }
        lines.extend((self.problems.iter()).map(|(label, value)| (label.clone(), fit(value))));
        lines
    }

    /// [`Self::table`] cut to `room` lines: the ones a player can do least with go
    /// first (AUTHORS, then VERSION, then LICENSE, then SENDS and HEARS, so a warning line
    /// such as NO ONE SENDS outlasts the channels it is about, and ID last of all), the rest keep their order. A
    /// flat-list front end (Pulse) has room for four under the MODS page's rows, HD
    /// for all.
    #[must_use]
    pub fn table_within(&self, strings: &StringTable, room: usize) -> Vec<(String, String)> {
        let say = |(id, english): (&str, &str)| strings.get_or_fallback(id, english).to_string();
        let mut lines = self.table(strings);
        for least in [
            words::AUTHORS,
            words::VERSION,
            words::LICENSE,
            words::SENDS,
            words::HEARS,
            words::ID,
        ] {
            if lines.len() <= room {
                break;
            }
            let label = say(least);
            lines.retain(|(l, _)| *l != label);
        }
        lines
    }
}

fn game_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .unwrap_or_else(|_| semver::Version::new(0, 0, 0))
}

/// [`Mods::for_loads`]'s answer, registered at start and again whenever a mod is switched.
#[derive(Debug)]
pub struct ForLoads {
    /// The mods' fallback entries (ADR-0100).
    pub fallbacks: Vec<oag_source::layers::ModFallback>,
    /// Every mod that is on.
    pub enabled: Vec<oag_source::layers::EnabledMod>,
}

impl ForLoads {
    /// Hands both to every later open of a title's archives
    /// ([`oag_source::layers::register_mods`], [`oag_source::layers::register_enabled`]).
    pub fn register(self) {
        for fallback in &self.fallbacks {
            log::debug!(
                "mod fallback for {}: {} entries from {}",
                fallback.slug,
                fallback.layer.len(),
                fallback.layer.label()
            );
        }
        oag_source::layers::register_mods(self.fallbacks);
        oag_source::layers::register_enabled(self.enabled);
    }
}

fn has_fallback_for(m: &oag_mod::Mod, slug: &str) -> bool {
    let folder = format!("{FALLBACK_DIR}/{slug}/");
    m.is_for(slug) && m.names().iter().any(|name| name.starts_with(&folder))
}

/// Whether `m` plays an effect of its own on a trigger of `target`'s source.
fn takes_effects(m: &oag_mod::Mod, target: For<'_>) -> bool {
    let slug = oag_source::layers::slug(target.title);
    m.is_for(&slug)
        && m.manifest
            .effects
            .values()
            .flat_map(|effect| &effect.takes)
            .any(|take| take.rank(&slug, target.platform).is_some())
}

impl Mods {
    /// The fallback entries of every mod that is on (ADR-0100), each title's in the mods'
    /// search order: what [`Self::for_loads`] hands the archive opens.
    #[must_use]
    pub fn fallbacks(&self) -> Vec<oag_source::layers::ModFallback> {
        self.player().flat_map(fallbacks_of).collect()
    }

    /// What the mods that are on hand every later load: [`Self::fallbacks`], and every one of
    /// them in load order for a recorded race to list ([`oag_source::layers::EnabledMod`]),
    /// the built-in extras left out as the build's own.
    #[must_use]
    pub fn for_loads(&self) -> ForLoads {
        ForLoads {
            fallbacks: self.fallbacks(),
            enabled: self.player().map(enabled_of).collect(),
        }
    }

    /// The extras and whatever lies on the default search path, with the mods the player's
    /// switches (`settings::Mods`) turn off turned off.
    ///
    /// # Errors
    ///
    /// The built-in extras will not open, which is a build defect.
    pub fn load(switches: &crate::settings::Mods) -> Result<Self> {
        static CHECKED: std::sync::Once = std::sync::Once::new();
        CHECKED.call_once(|| {
            for line in stale_submodules(oag_net::SUBMODULE_PINS, |path| {
                path.join(".git")
                    .exists()
                    .then(|| oag_mod::checkout_head(path))
                    .flatten()
            }) {
                log::warn!("{line}");
            }
        });
        Self::load_from(&oag_mod::mods_search_path(), switches)
    }

    /// [`Self::load`] with the switches of the profile's own settings file: for a
    /// headless caller (a capture, a CLI query) that has no `Settings` in hand.
    ///
    /// # Errors
    ///
    /// As [`Self::load`].
    pub fn load_for_profile() -> Result<Self> {
        let settings = crate::settings::load().unwrap_or_default();
        Self::load(&settings.mods)
    }

    /// The extras and whatever lies in `bases`, the mods `switches` turn off turned off.
    ///
    /// # Errors
    ///
    /// As [`Self::load`].
    pub fn load_from(bases: &[PathBuf], switches: &crate::settings::Mods) -> Result<Self> {
        let extras = oag_mod::extras::builtin().context("opening the built-in oag-extras")?;
        let mut found = oag_mod::load(bases, &game_version());
        for module in &mut found.mods {
            oag_mod::texture_pack::assign_titles(&mut module.manifest, &pack_title);
        }
        found.mods.retain(|module| {
            let unsupported = is_pack_for_no_title(&module.manifest);
            if unsupported {
                log::debug!(
                    "{}: a PCSX2 pack for a disc none of our titles ships, not offered",
                    module.label()
                );
            }
            !unsupported
        });
        order::arrange(
            &mut found.mods,
            |module| &module.manifest.id,
            |module| {
                module.manifest.texture_pack.as_ref()?;
                Some(oag_mod::texture_pack::release_date(&module.manifest.name))
            },
            &switches.order,
        );
        let mut disabled = switches.disabled.clone();
        disabled.remove(oag_mod::extras::ID);
        // A mod that starts off is off until the player has turned it on.
        disabled.extend(
            found
                .mods
                .iter()
                .filter(|m| !m.manifest.default_enabled)
                .map(|m| m.manifest.id.clone())
                .filter(|id| !switches.enabled.contains(id)),
        );
        Ok(Self {
            extras,
            player: found.mods,
            disabled,
            limits: BuildLimits::of_this_build(),
            failed: found.failed,
        })
    }

    /// Only the built-in extras: what a test or a tool without a search path asks for.
    ///
    /// # Errors
    ///
    /// As [`Self::load`].
    pub fn extras_only() -> Result<Self> {
        Self::load_from(&[], &crate::settings::Mods::default())
    }

    /// Whether the mod `id` is turned off.
    #[must_use]
    pub fn is_disabled(&self, id: &str) -> bool {
        self.disabled.contains(id)
    }

    /// The ids turned off that a loaded mod has: what a campaign naming one of them is
    /// told, rather than "not installed".
    #[must_use]
    pub fn disabled(&self) -> Vec<&str> {
        self.player
            .iter()
            .map(|m| m.manifest.id.as_str())
            .filter(|id| self.disabled.contains(*id))
            .collect()
    }

    /// The mods the search loaded and the player has on, without the built-in extras.
    pub fn player(&self) -> impl Iterator<Item = &oag_mod::Mod> + Clone {
        self.player
            .iter()
            .filter(|m| !self.disabled.contains(&m.manifest.id))
    }

    /// [`Self::player`] for the mods whose `titles` admit `title`: what a race or a front end
    /// on that title loads. A mod for other titles only is never loaded or offered on it.
    pub fn player_for<'a>(
        &'a self,
        title: &oag_title::Title,
    ) -> impl Iterator<Item = &'a oag_mod::Mod> + Clone + use<'a> {
        let slug = title.slug();
        self.player().filter(move |m| m.is_for(&slug))
    }

    /// [`Self::player_for`] without the mods that are not for `platform` ([`is_for_platform`]):
    /// what a race or a front end on that source loads.
    pub fn player_on<'a>(
        &'a self,
        title: &oag_title::Title,
        platform: oag_assets::Platform,
    ) -> impl Iterator<Item = &'a oag_mod::Mod> + Clone + use<'a> {
        self.player_for(title)
            .filter(move |m| is_for_platform(m, platform))
    }

    /// The ids of the loaded mods that are not for the source `target` builds for, which a
    /// build treats as left out: not in the tree, the strings or the MODS page. A mod is not
    /// for it when its `titles` leave out the title or ([`is_for_platform`]) it is made for
    /// another platform.
    fn left_out_for(&self, target: Option<For<'_>>) -> Vec<String> {
        let Some(target) = target else {
            return Vec::new();
        };
        let slug = target.title.slug();
        self.player
            .iter()
            .filter(|m| {
                if !m.is_for(&slug) {
                    log::debug!("mod {}: for {:?}, not {slug}", m.label(), m.manifest.titles);
                    return true;
                }
                if self.needs_another_disc(m, &slug) {
                    log::debug!(
                        "mod {}: needs {:?} and {:?} titles, and this build reads one disc",
                        m.label(),
                        m.manifest.needs_titles,
                        m.manifest.needs_title_count
                    );
                    return true;
                }
                if !is_for_platform(m, target.platform) {
                    log::debug!(
                        "mod {}: a PPSSPP texture pack is the PSP's, not {:?}'s",
                        m.label(),
                        target.platform
                    );
                    return true;
                }
                false
            })
            .map(|m| m.manifest.id.clone())
            .collect()
    }

    /// The campaigns and tracks the mods that are on carry for `title` on a `platform`
    /// source ([`crate::campaign::custom::Installed::for_source`]), a campaign racing a
    /// mod that is off refused with that reason.
    #[must_use]
    pub fn installed_for(
        &self,
        title: &'static oag_title::Title,
        platform: oag_assets::Platform,
        has_disc: &dyn Fn(&str) -> bool,
    ) -> crate::campaign::custom::Installed {
        crate::campaign::custom::Installed::for_source(
            self.player(),
            &self.disabled(),
            title,
            Some(platform),
            has_disc,
        )
    }

    /// Whether any mod beside the extras is loaded and on.
    #[must_use]
    pub fn has_player_mods(&self) -> bool {
        self.player().next().is_some()
    }

    fn strings(
        &self,
        module: &oag_mod::Mod,
        table: &mut StringTable,
        language: &str,
    ) -> Result<()> {
        if let Some(text) = module
            .strings(language)
            .map_err(|e| anyhow::anyhow!("{e}"))?
        {
            strings::overlay_text(table, &text)
                .map_err(|e| anyhow::anyhow!("{}: strings/{language}.toml: {e}", module.label()))?;
        }
        Ok(())
    }

    /// Builds the tree: `vanilla` trimmed to `target`'s own main menu when given,
    /// then the extras and each player mod. A player mod whose rows do not fit
    /// is left out and named in [`Self::problems`]; the extras failing is an error.
    ///
    /// # Errors
    ///
    /// The vanilla tree or the extras are wrong, which is a build defect.
    pub fn build(
        &self,
        vanilla: &str,
        language: Option<&str>,
        target: Option<For<'_>>,
    ) -> Result<Built> {
        let mut left_out = self.left_out_for(target);
        let mut problems = Vec::new();
        let mut listed = Vec::new();
        self.leave_out_unrunnable(
            &strings::project_table(language),
            &mut left_out,
            &mut problems,
            &mut listed,
        );
        loop {
            match self.try_build(vanilla, language, target, &left_out) {
                Ok(mut built) => {
                    built.report.extend(problems);
                    self.list_all(&mut built.listing, listed);
                    note_channels(&mut built.listing, &built.strings);
                    return Ok(built);
                }
                Err(error) => self.leave_out(&error, &mut left_out, &mut problems, &mut listed)?,
            }
        }
    }

    /// Adds the mods `listed` as left out to `listing`, puts the installed ones in load order
    /// under the built-in, and the candidates that never opened after them.
    fn list_all(&self, listing: &mut Vec<Listing>, listed: Vec<Listing>) {
        listing.extend(listed);
        listing.sort_by_key(|entry| {
            let at = self.player.iter().position(|m| m.manifest.id == entry.id);
            (!entry.builtin, at)
        });
        listing.extend(self.failed.iter().map(Listing::failed));
    }

    fn leave_out(
        &self,
        error: &Error,
        left_out: &mut Vec<String>,
        problems: &mut Vec<String>,
        listed: &mut Vec<Listing>,
    ) -> Result<()> {
        let named = match error {
            Error::Mod { mod_id, .. } => self
                .player
                .iter()
                .find(|module| &module.manifest.id == mod_id),
            _ => None,
        };
        let Some(module) = named else {
            return Err(anyhow::anyhow!("{error}"));
        };
        problems.push(format!(
            "mod problem: {}: left out: {error}",
            module.label()
        ));
        listed.push(Listing::loaded(
            module,
            Vec::new(),
            false,
            true,
            Some(format!("left out: {error}")),
        ));
        left_out.push(module.manifest.id.clone());
        Ok(())
    }

    /// [`Self::build`] against a strings table the caller already has (a capture's,
    /// disc text and all), with each mod's English strings laid over it.
    ///
    /// # Errors
    ///
    /// As [`Self::build`].
    pub fn build_with_strings(
        &self,
        vanilla: &str,
        strings: &StringTable,
        target: Option<For<'_>>,
    ) -> Result<Built> {
        let mut left_out = self.left_out_for(target);
        let mut problems = Vec::new();
        let mut listed = Vec::new();
        self.leave_out_unrunnable(strings, &mut left_out, &mut problems, &mut listed);
        loop {
            let mut table = strings.clone();
            let mut english = strings::project_table(None);
            let tried = self
                .layer_strings(&mut table, "english", &left_out)
                .and_then(|()| self.layer_strings(&mut english, "english", &left_out))
                .and_then(|()| self.assemble(vanilla, &table, &english, target, &left_out));
            match tried {
                Ok(mut built) => {
                    built.report.extend(problems);
                    self.list_all(&mut built.listing, listed);
                    note_channels(&mut built.listing, &built.strings);
                    return Ok(built);
                }
                Err(error) => self.leave_out(&error, &mut left_out, &mut problems, &mut listed)?,
            }
        }
    }

    fn layer_strings(
        &self,
        table: &mut StringTable,
        tongue: &str,
        left_out: &[String],
    ) -> Result<(), Error> {
        // A later layer wins a string, so the mods go on from the last of the load order up.
        let mut layers: Vec<&oag_mod::Mod> = self.active(left_out).collect();
        layers[1..].reverse();
        for module in layers {
            self.strings(module, table, tongue)
                .map_err(|e| Error::Mod {
                    mod_id: module.manifest.id.clone(),
                    key: "strings".to_string(),
                    problem: e.to_string(),
                })?;
        }
        Ok(())
    }

    /// The extras, then every player mod that is on and not `left_out`.
    fn active<'a>(&'a self, left_out: &'a [String]) -> impl Iterator<Item = &'a oag_mod::Mod> {
        std::iter::once(&self.extras)
            .chain(self.player().filter(|m| !left_out.contains(&m.manifest.id)))
    }

    fn try_build(
        &self,
        vanilla: &str,
        language: Option<&str>,
        target: Option<For<'_>>,
        left_out: &[String],
    ) -> Result<Built, Error> {
        let tongue = language.unwrap_or("English");
        let mut table = strings::project_table(language);
        let mut english = strings::project_table(None);
        self.layer_strings(&mut table, tongue, left_out)?;
        self.layer_strings(&mut english, "english", left_out)?;
        self.assemble(vanilla, &table, &english, target, left_out)
    }

    fn assemble(
        &self,
        vanilla: &str,
        table: &StringTable,
        english: &StringTable,
        target: Option<For<'_>>,
        left_out: &[String],
    ) -> Result<Built, Error> {
        let all: Vec<&oag_mod::Mod> = self.active(left_out).collect();
        let mut menus = Vec::new();
        for module in &all {
            let text = module
                .menu()
                .map_err(|e| Error::Mod {
                    mod_id: module.manifest.id.clone(),
                    key: "menu.toml".to_string(),
                    problem: e.to_string(),
                })?
                .unwrap_or_default();
            menus.push((module.manifest.id.clone(), text));
        }
        let mods: Vec<ModMenu<'_>> = menus
            .iter()
            .filter(|(_, text)| !text.is_empty())
            .map(|(id, text)| ModMenu { id, text })
            .collect();
        let (definition, added) = Definition::build(vanilla, table, english, target, &mods)?;
        let report = self.report(&all, &added);
        // In search order, a mod that is off among the rest, so the page can turn it on.
        let listing = std::iter::once(&self.extras)
            .chain(&self.player)
            .filter(|m| !left_out.contains(&m.manifest.id))
            .map(|module| {
                let enabled = !self.disabled.contains(&module.manifest.id);
                let mut rows = added
                    .iter()
                    .find(|a| a.mod_id == module.manifest.id)
                    .filter(|_| enabled)
                    .map_or_else(Vec::new, |a| a.rows.clone());
                // A settings page is reached from this page rather than from a row, and is
                // still something the mod adds.
                if let Some((_, short)) = (definition.mod_settings.get(&module.manifest.id))
                    .and_then(|page| page.split_once('/'))
                {
                    rows.push(short.to_string());
                }
                // So are asset files of this title (`fallback/<title>/`), which add no row.
                if enabled
                    && target.is_some_and(|target| {
                        has_fallback_for(module, &oag_source::layers::slug(target.title))
                    })
                {
                    let (id, english) = words::GAME_FILES;
                    rows.push(table.get_or_fallback(id, english).to_string());
                }
                // So are the effects it plays on this source's triggers.
                if enabled && target.is_some_and(|target| takes_effects(module, target)) {
                    let (id, english) = words::EFFECTS;
                    rows.push(table.get_or_fallback(id, english).to_string());
                }
                // So are the weapon values it sets on this title's tables.
                if enabled
                    && !module.manifest.weapon_stats.is_empty()
                    && target.is_some_and(|target| {
                        module.is_for(&oag_source::layers::slug(target.title))
                    })
                {
                    let (id, english) = words::WEAPON_TUNING;
                    rows.push(table.get_or_fallback(id, english).to_string());
                }
                Listing::loaded(
                    module,
                    rows,
                    module.origin() == oag_mod::Origin::Builtin,
                    enabled,
                    None,
                )
            })
            .collect();
        Ok(Built {
            definition,
            added,
            strings: table.clone(),
            report,
            listing,
        })
    }

    fn report(&self, all: &[&oag_mod::Mod], added: &[Added]) -> Vec<String> {
        let mut lines = Vec::new();
        for module in all {
            let did = added.iter().find(|a| a.mod_id == module.manifest.id);
            let rows = did.map_or_else(String::new, |a| {
                let mut text = format!(
                    "rows: {}",
                    if a.rows.is_empty() {
                        "none".to_string()
                    } else {
                        a.rows.join(", ")
                    }
                );
                if !a.skipped.is_empty() {
                    text.push_str(&format!(
                        "; skipped (already there): {}",
                        a.skipped.join(", ")
                    ));
                }
                if !a.moved_to_top.is_empty() {
                    text.push_str(&format!(
                        "; parent not on this menu, placed at the top: {}",
                        a.moved_to_top.join(", ")
                    ));
                }
                text
            });
            lines.push(format!("mod {} - {rows}", module.describe()));
            // A mod that stays in while its module does not run: said at boot, or the
            // race looks vanilla with the mod listed as loaded.
            if !self.limits.extensions
                && module
                    .manifest
                    .extension
                    .as_ref()
                    .is_some_and(|e| e.rules.is_some() || e.track.is_some())
            {
                lines.push(build_limits::unrunnable_line(&module.manifest.id));
            }
        }
        for module in self
            .player
            .iter()
            .filter(|m| self.disabled.contains(&m.manifest.id))
        {
            lines.push(format!(
                "mod {} - {}",
                module.describe(),
                if module.manifest.default_enabled {
                    "turned off on the MODS page"
                } else {
                    "off until turned on on the MODS page (its manifest's default-enabled is false)"
                }
            ));
        }
        lines.extend(self.failed.iter().map(|p| format!("mod problem: {p}")));
        lines
    }
}

/// A line for each submodule of `pins` (`oag_net::SUBMODULE_PINS`, paths relative to the working
/// directory) that is checked out at another commit than the build's own pins: `git pull` moves
/// no submodule, and the game then loads the old mod files with nothing else to say so.
#[must_use]
pub fn stale_submodules(
    pins: &str,
    head: impl Fn(&std::path::Path) -> Option<String>,
) -> Vec<String> {
    (pins.split(';'))
        .filter_map(|pin| pin.split_once('='))
        .filter_map(|(path, pinned)| {
            let at = head(std::path::Path::new(path))?;
            (at != pinned).then(|| {
                format!(
                    "{path} is at {at}, this build's commit pins {pinned}: its mods are the old files \
                     until `git submodule update`"
                )
            })
        })
        .collect()
}

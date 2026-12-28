//! `oag-mod.toml`: who a mod is, and under what licence it travels.

use oag_tables::pickup_look::{Colour, Icon, OddsRow, PickupLook};
use oag_tables::weapons::patch::Patch as WeaponPatch;
use serde::Deserialize;

mod ai_aim;
mod effects;
mod weapon_stats;

pub use effects::ModEffect;

/// The manifest's name at a mod's root.
pub const MANIFEST: &str = "oag-mod.toml";
/// The schema kind the header names.
pub const SCHEMA_KIND: &str = "mod";
/// The one schema major this build reads.
pub const SCHEMA_MAJOR: u32 = 1;

/// What is wrong with a manifest.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Not TOML, or not shaped like a manifest.
    #[error("{0}")]
    Toml(#[from] toml::de::Error),
    /// No `[toml-schema]` header, or one naming another kind or major.
    #[error("{0}")]
    Schema(#[from] oag_schema::Error),
    /// A key with a value that cannot be right.
    #[error("[mod] {key}: {problem}")]
    Bad {
        /// The key.
        key: &'static str,
        /// What is wrong.
        problem: String,
    },
}

/// A mod's licence, as stated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum License {
    /// `license = "<SPDX expression>"`.
    Spdx(String),
    /// `license-file = "<path in the mod>"`.
    File(String),
    /// Neither: the mod loads, and says so wherever it is listed.
    None,
}

impl License {
    /// The words a mods list and the load report use.
    #[must_use]
    pub fn report(&self) -> String {
        match self {
            Self::Spdx(expression) => expression.clone(),
            Self::File(path) => format!("see {path}"),
            Self::None => "no license stated".to_string(),
        }
    }
}

/// A checked manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// Unique and stable: `topaxi.example`.
    pub id: String,
    /// The name a player reads.
    pub name: String,
    /// The mod's own semver release.
    pub version: semver::Version,
    /// Who made it.
    pub authors: Vec<String>,
    /// The licence.
    pub license: License,
    /// One or two sentences.
    pub description: String,
    /// Where the source lives.
    pub repository: Option<String>,
    /// A page about it.
    pub homepage: Option<String>,
    /// Search words.
    pub keywords: Vec<String>,
    /// The titles it is for (their lowercased hyphenated names); empty means any.
    pub titles: Vec<String>,
    /// `needs-titles`: titles (lowercased hyphenated names) whose disc the mod needs for what
    /// it draws; the mod loads without one, and the mods page says what is missing.
    pub needs_titles: Vec<String>,
    /// `needs-title-count`: how many titles' discs the mod needs to be of any use, 2 or
    /// more. A build that can only ever read fewer does not offer it.
    pub needs_title_count: Option<u32>,
    /// The game versions it works with.
    pub oag: Option<semver::VersionReq>,
    /// `[campaign-medals]`: the art the campaign screens draw a medal with, in place of the
    /// title's own colour swatch.
    pub campaign_medals: Option<CampaignMedals>,
    /// `[extension]`: the WebAssembly modules the mod runs, if any.
    pub extension: Option<Extension>,
    /// `[icons]`: the mod's own PNGs or SVGs by name, as paths in the mod. A module's `hud-icon`
    /// may name one.
    pub icons: std::collections::BTreeMap<String, String>,
    /// `[effects]`: the mod's own particle effects by name: the `.toml` in the mod
    /// (`schemas/v1/effect.tosd`) and the disc triggers it takes over. A module's
    /// `fire-mod-effect` names one by its index in this map's name order.
    pub effects: std::collections::BTreeMap<String, ModEffect>,
    /// `[shaders]`: the mod's own fragment shaders by name, as `.wgsl` or `.wesl` paths in
    /// the mod (`docs/architecture/wasm-extensions/mod-shaders.md`). A module's draws and an
    /// effect's `shader` key name one, the module by its index in this map's name order.
    pub shaders: std::collections::BTreeMap<String, String>,
    /// `[sounds]`: the mod's own sounds by name, as `.wav` paths in the mod
    /// (`docs/formats/mod-sound.md`). A module's `play-mod-sound` names one by its index
    /// in this map's name order.
    pub sounds: std::collections::BTreeMap<String, String>,
    /// `[pickup]`: the look of the mod's own pickup, required of a simulation mod that
    /// hands one out.
    pub pickup: Option<PickupLook>,
    /// `[pickup.titles.<title>]`: the look on one title (its lowercased hyphenated name),
    /// each over `[pickup]` for what it leaves out: a mod's own art per title.
    pub pickup_titles: Vec<(String, PickupLook)>,
    /// `[[pickup.odds]]`: the weights the weapon pads hand the mod's own pickup out with,
    /// per title and class (`oag_tables::pickup_look::odds_for`). Empty: the pads never
    /// do, and only a module's `give-pickup` or `pickup-roll` hands it out.
    pub pickup_odds: Vec<OddsRow>,
    /// `[channels]`: the event channels the mod's modules publish and listen to.
    pub channels: Channels,
    /// `[texture-pack]`: the mod is a PPSSPP texture pack drawn in place of the disc's
    /// textures, written or recognised ([`crate::texture_pack`]).
    pub texture_pack: Option<TexturePack>,
    /// Whether the mod is on until the player turns it off. `true` for every mod but a
    /// texture pack, which changes what a race looks like and starts off.
    pub default_enabled: bool,
    /// `[mod] network-races`: whether the mod's fallback entries (`fallback/<title>/`) and
    /// weapon-table patches apply in a LAN or online race and count in the network
    /// fingerprint. `true` when absent; `false` for a mod that serves only single-player
    /// races (ADR-0100).
    pub network_races: bool,
    /// `[weapon-stats]`: attributes the mod sets on the weapon tables of its `titles`, in
    /// table, weapon and attribute order.
    pub weapon_stats: Vec<WeaponPatch>,
    /// `[ai-aim]`: how this engine's own driver lines up each unguided weapon in a race
    /// of the mod's `titles`, in weapon and value order. The base each difficulty degrades
    /// from; the original's driver never reads it.
    pub ai_aim: Vec<oag_tables::weapons::aim::AimPatch>,
    /// `[tournament] grid`: the mod's own setting (`mod.<id>.<key>`) whose pick orders a
    /// Tournament's later-leg grids (`docs/tools/mods.md`, "Tournament grid").
    pub tournament_grid: Option<String>,
}

/// Where `[campaign-medals]` takes its atlas from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MedalSource {
    /// `{ title = "hd" }`: the medal atlas a title's own disc ships (a lowercased hyphenated
    /// title name). The art exists only where that disc is present.
    Title(String),
    /// `{ mod = "<key of [icons]>" }`: the mod's own atlas image.
    Mod(String),
}

/// `[campaign-medals]` (`docs/tools/mods.md`, "Campaign medals").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignMedals {
    /// The atlas.
    pub source: MedalSource,
    /// The atlas holds one block of tiers per difficulty (easy, medium, hard from the top),
    /// and a cell draws the block of the difficulty its medal was earned on.
    pub per_difficulty: bool,
    /// The tier of each atlas row, top to bottom, by the names a campaign's tiers carry
    /// (`gold`, `silver`, `bronze`, or a `[[medal-tier]]` of its own). Absent: gold, silver,
    /// bronze. A title source ignores it: the title's own row order is used. A campaign tier
    /// no row names draws its colour as a swatch.
    pub tiers: Vec<String>,
}

/// What a texture pack is keyed by, which is what decides the source it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackFormat {
    /// PPSSPP's: a `textures.ini` over the PSP's guest memory, so a PSP source's.
    Ppsspp,
    /// PCSX2's: `textures/<serial>/replacements/<hashes>.png` over the GS's memory, so a
    /// PS2 source's.
    Pcsx2,
}

impl PackFormat {
    /// The `format` a manifest spells it as.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Ppsspp => "ppsspp",
            Self::Pcsx2 => "pcsx2",
        }
    }

    /// The emulator a pack of this format is made for, for a message.
    #[must_use]
    pub fn emulator(self) -> &'static str {
        match self {
            Self::Ppsspp => "PPSSPP",
            Self::Pcsx2 => "PCSX2",
        }
    }
}

/// `[texture-pack]` (`docs/tools/mods.md`, "Texture packs"): a PPSSPP or PCSX2 pack read in
/// place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexturePack {
    /// What the pack is keyed by.
    pub format: PackFormat,
    /// Where the pack's index is in the mod: a PPSSPP pack's `textures.ini`, naming the PNGs
    /// it replaces textures with, or a PCSX2 pack's `replacements` folder, whose PNGs name
    /// themselves.
    pub root: String,
    /// The disc serials the pack names: a PPSSPP ini's `[games]` table, as written there, or
    /// the PCSX2 folder's own name. Empty when the manifest names none and the pack could not
    /// be read.
    pub serials: Vec<String>,
}

/// `[channels]` (`docs/architecture/wasm-extensions/hooks.md`, "Events between mods"):
/// namespaced names, `<mod id>/<name>`. A module may `emit` only on a channel in
/// `publishes`, which lies in the mod's own namespace; `listens` is what the mod hears,
/// from any mod or track. Listening to a channel no loaded mod or track publishes is
/// warned about on the mods page, never refused: the publisher may simply be off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Channels {
    /// Channels the mod sends on.
    pub publishes: Vec<String>,
    /// Channels the mod hears.
    pub listens: Vec<String>,
}

/// Most channels one mod publishes, or one listens to. Chosen.
pub const MAX_CHANNELS: usize = 32;

/// `[extension]` (`docs/architecture/wasm-extensions/README.md`, section 1.1). Read
/// here; the `.wasm` it names is opened only by the race that runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extension {
    /// `simulation = true`: the mod changes the race, so the session is MODDED. `false`,
    /// a track module's alone: the host holds it to picture commands.
    pub simulation: bool,
    /// The ABI major the modules were built against.
    pub api: u32,
    /// The guest's maximum linear memory, 64 KiB pages.
    pub memory_pages: u32,
    /// The host-owned state blob's length, bytes.
    pub state_bytes: u32,
    /// `drives_ai_pickup`: the module decides when an AI craft uses the mod's pickup, so
    /// the engine never raises `pickup-fire` for one (default `false`: it does, wherever
    /// the AI would fire a Turbo).
    pub drives_ai_pickup: bool,
    /// `[extension.rules]`: a rules module, which may act on every craft of a race.
    pub rules: Option<Rules>,
    /// `[extension.track]`: a module that runs only on one track file the mod ships.
    pub track: Option<Track>,
}

/// `[extension.track]`: one module bound to one track file of the mod. It runs only in
/// a race of that file, never on a disc circuit, and may send the same commands as a
/// rules module (the race-wide outputs are what it is for).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// The module's path in the mod.
    pub module: String,
    /// The `.track.toml` it runs on, as a path in the mod.
    pub track: String,
}

/// `[extension.rules]`: one module that runs in every race the mod is on for, on any
/// grid slot. The README binds a rules module to a mode file (`modes/*.toml`), which
/// does not exist yet; until it does, a mod's rules module applies to every race but
/// the original campaigns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    /// The module's path in the mod.
    pub module: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(rename = "toml-schema")]
    header: Option<oag_schema::Header>,
    #[serde(rename = "mod")]
    module: Table,
    extension: Option<ExtensionTable>,
    channels: Option<ChannelsTable>,
    #[serde(rename = "texture-pack")]
    texture_pack: Option<TexturePackTable>,
    #[serde(default)]
    icons: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    effects: std::collections::BTreeMap<String, toml::Value>,
    #[serde(default)]
    shaders: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    sounds: std::collections::BTreeMap<String, String>,
    pickup: Option<PickupTable>,
    #[serde(rename = "campaign-medals")]
    campaign_medals: Option<CampaignMedalsTable>,
    #[serde(default, rename = "weapon-stats")]
    weapon_stats: weapon_stats::Raw,
    #[serde(default, rename = "ai-aim")]
    ai_aim: ai_aim::Raw,
    tournament: Option<TournamentTable>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TournamentTable {
    grid: String,
}

/// `[tournament] grid` names a setting of the mod's own.
fn tournament_grid(table: TournamentTable, id: &str) -> Result<String, Error> {
    let own = format!("mod.{id}.");
    match table.grid.strip_prefix(&own) {
        Some(key) if !key.is_empty() && !key.contains('.') => Ok(table.grid),
        _ => Err(bad(
            "tournament.grid",
            format!("{:?} is not a setting of this mod: {own}<key>", table.grid),
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampaignMedalsTable {
    source: MedalSourceTable,
    #[serde(default, rename = "per-difficulty")]
    per_difficulty: bool,
    #[serde(default)]
    tiers: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MedalSourceTable {
    title: Option<String>,
    #[serde(rename = "mod")]
    module: Option<String>,
}

fn campaign_medals(
    table: CampaignMedalsTable,
    icons: &std::collections::BTreeMap<String, String>,
) -> Result<CampaignMedals, Error> {
    let source = match (table.source.title, table.source.module) {
        (Some(title), None) => MedalSource::Title(title.to_ascii_lowercase()),
        (None, Some(name)) if icons.contains_key(&name) => MedalSource::Mod(name),
        (None, Some(name)) => {
            return Err(bad(
                "campaign-medals.source",
                format!("mod = {name:?} is not a key of [icons]"),
            ));
        }
        _ => {
            return Err(bad(
                "campaign-medals.source",
                "exactly one of `title = \"<title>\"` and `mod = \"<icon>\"`",
            ));
        }
    };
    let mut seen = Vec::new();
    for tier in &table.tiers {
        if !valid_key(tier) || tier.chars().any(|c| c.is_ascii_uppercase()) {
            return Err(bad(
                "campaign-medals.tiers",
                format!("{tier:?} is not a tier name: lowercase letters, digits, '-' and '_'"),
            ));
        }
        if seen.contains(tier) {
            return Err(bad(
                "campaign-medals.tiers",
                format!("{tier:?} is named twice"),
            ));
        }
        seen.push(tier.clone());
    }
    Ok(CampaignMedals {
        source,
        per_difficulty: table.per_difficulty,
        tiers: table.tiers,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TexturePackTable {
    format: String,
    ini: Option<String>,
    folder: Option<String>,
    #[serde(default)]
    serials: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PickupTable {
    icon: IconTable,
    colour: ColourTable,
    #[serde(default)]
    odds: Vec<OddsTable>,
    #[serde(default)]
    titles: std::collections::BTreeMap<String, TitleLookTable>,
}

/// `[pickup.titles.<title>]`: what differs on one title, over `[pickup]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleLookTable {
    icon: Option<IconTable>,
    colour: Option<ColourTable>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OddsTable {
    title: Option<String>,
    class: Option<String>,
    ai: f32,
    human: f32,
    front: f32,
    back: f32,
}

/// `[[pickup.odds]]` checked: every weight finite and not negative.
fn odds(rows: Vec<OddsTable>) -> Result<Vec<OddsRow>, Error> {
    rows.into_iter()
        .map(|row| {
            let weights = [row.ai, row.human, row.front, row.back];
            if weights.iter().any(|w| !w.is_finite() || *w < 0.0) {
                return Err(bad(
                    "pickup.odds",
                    format!("weights {weights:?}: each finite and not below 0"),
                ));
            }
            Ok(OddsRow {
                title: row.title,
                class: row.class,
                odds: oag_tables::weapons::PickupOdds {
                    ai: row.ai,
                    human: row.human,
                    front: row.front,
                    back: row.back,
                },
            })
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IconTable {
    title: Option<String>,
    #[serde(rename = "mod")]
    module: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ColourTable {
    title: Option<String>,
    rgba: Option<String>,
}

/// The weapon a lowercase `title =` names, in the spelling of
/// `Weapon::as_type` lowercased (`leachbeam`, `repulser`).
fn weapon(key: &'static str, name: &str) -> Result<oag_tables::weapons::Weapon, Error> {
    oag_tables::weapons::Weapon::ALL
        .into_iter()
        .find(|weapon| weapon.as_type().eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            let known: Vec<String> = oag_tables::weapons::Weapon::ALL
                .iter()
                .map(|weapon| weapon.as_type().to_ascii_lowercase())
                .collect();
            bad(
                key,
                format!("{name:?} is not a weapon: {}", known.join(", ")),
            )
        })
}

fn pickup(
    table: PickupTable,
    icons: &std::collections::BTreeMap<String, String>,
) -> Result<(PickupLook, Vec<(String, PickupLook)>), Error> {
    let base = look(table.icon, table.colour, icons)?;
    let mut titles = Vec::new();
    for (title, over) in table.titles {
        let icon = match over.icon {
            Some(icon) => look_icon(icon, icons)?,
            None => base.icon.clone(),
        };
        let colour = match over.colour {
            Some(colour) => look_colour(colour)?,
            None => base.colour,
        };
        titles.push((title, PickupLook { icon, colour }));
    }
    Ok((base, titles))
}

fn look(
    icon: IconTable,
    colour: ColourTable,
    icons: &std::collections::BTreeMap<String, String>,
) -> Result<PickupLook, Error> {
    Ok(PickupLook {
        icon: look_icon(icon, icons)?,
        colour: look_colour(colour)?,
    })
}

fn look_icon(
    icon: IconTable,
    icons: &std::collections::BTreeMap<String, String>,
) -> Result<Icon, Error> {
    Ok(match (icon.title, icon.module) {
        (Some(title), None) => Icon::Title(weapon("pickup.icon", &title)?),
        (None, Some(name)) if icons.contains_key(&name) => Icon::Mod(name),
        (None, Some(name)) => {
            return Err(bad(
                "pickup.icon",
                format!("mod = {name:?} is not a key of [icons]"),
            ));
        }
        _ => {
            return Err(bad(
                "pickup.icon",
                "exactly one of `title = \"<weapon>\"` and `mod = \"<icon>\"`",
            ));
        }
    })
}

fn look_colour(colour: ColourTable) -> Result<Colour, Error> {
    Ok(match (colour.title, colour.rgba) {
        (Some(title), None) => Colour::Title(weapon("pickup.colour", &title)?),
        (None, Some(hex)) => {
            let digits = hex.len() == 8 && hex.bytes().all(|b| b.is_ascii_hexdigit());
            let word = digits
                .then(|| u32::from_str_radix(&hex, 16).ok())
                .flatten()
                .ok_or_else(|| {
                    bad(
                        "pickup.colour",
                        format!("rgba = {hex:?} is not eight hex digits, RRGGBBAA"),
                    )
                })?;
            Colour::Rgba(word.to_be_bytes())
        }
        _ => {
            return Err(bad(
                "pickup.colour",
                "exactly one of `title = \"<weapon>\"` and `rgba = \"RRGGBBAA\"`",
            ));
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChannelsTable {
    #[serde(default)]
    publishes: Vec<String>,
    #[serde(default)]
    listens: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExtensionTable {
    simulation: Option<bool>,
    api: u32,
    #[serde(default = "default_memory_pages")]
    memory_pages: u32,
    #[serde(default)]
    state_bytes: u32,
    #[serde(default)]
    drives_ai_pickup: bool,
    rules: Option<RulesTable>,
    track: Option<TrackTable>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackTable {
    module: String,
    track: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesTable {
    module: String,
}

/// 1 MiB. Chosen.
fn default_memory_pages() -> u32 {
    16
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    id: String,
    name: String,
    version: String,
    authors: Vec<String>,
    license: Option<String>,
    #[serde(rename = "license-file")]
    license_file: Option<String>,
    description: String,
    repository: Option<String>,
    homepage: Option<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    titles: Vec<String>,
    #[serde(default, rename = "needs-titles")]
    needs_titles: Vec<String>,
    #[serde(rename = "needs-title-count")]
    needs_title_count: Option<u32>,
    oag: Option<String>,
    #[serde(rename = "default-enabled")]
    default_enabled: Option<bool>,
    #[serde(rename = "network-races")]
    network_races: Option<bool>,
}

fn bad(key: &'static str, problem: impl Into<String>) -> Error {
    Error::Bad {
        key,
        problem: problem.into(),
    }
}

impl Manifest {
    /// The look of the mod's own pickup on `title` (a lowercased hyphenated title name):
    /// its `[pickup.titles.<title>]` row, else `[pickup]`.
    #[must_use]
    pub fn pickup_for(&self, title: &str) -> Option<&PickupLook> {
        self.pickup_titles
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(title))
            .map(|(_, look)| look)
            .or(self.pickup.as_ref())
    }

    /// Reads and checks a manifest. `has` says whether the mod holds a path,
    /// for `license-file`.
    ///
    /// # Errors
    ///
    /// Anything in [`Error`].
    pub fn parse(text: &str, has: &dyn Fn(&str) -> bool) -> Result<Self, Error> {
        let file: File = toml::from_str(text)?;
        oag_schema::check(file.header.as_ref(), SCHEMA_KIND, SCHEMA_MAJOR)?;
        let extension = file.extension.map(|e| extension(e, has)).transpose()?;
        let (pickup, pickup_titles, pickup_odds) = match file.pickup {
            Some(mut table) => {
                let rows = odds(std::mem::take(&mut table.odds))?;
                let (base, titles) = pickup(table, &file.icons)?;
                (Some(base), titles, rows)
            }
            None => (None, Vec::new(), Vec::new()),
        };
        if pickup.is_some() && extension.as_ref().is_some_and(|e| !e.simulation) {
            return Err(bad(
                "pickup",
                "a picture-only module (`simulation = false`) hands out no pickup".to_string(),
            ));
        }
        let campaign_medals = file
            .campaign_medals
            .map(|table| campaign_medals(table, &file.icons))
            .transpose()?;
        let t = file.module;
        for (name, path) in &file.icons {
            if name.len() > oag_ext_abi::MAX_HUD_TEXT {
                return Err(bad(
                    "icons",
                    format!(
                        "{name:?} is over {} bytes, the longest name hud-icon can send",
                        oag_ext_abi::MAX_HUD_TEXT
                    ),
                ));
            }
            if !valid_key(name) {
                return Err(bad(
                    "icons",
                    format!("{name:?} is not a name: letters, digits, '-', '_'"),
                ));
            }
            let lower = path.to_ascii_lowercase();
            if !(lower.ends_with(".png") || lower.ends_with(".svg")) || !has(path) {
                return Err(bad(
                    "icons",
                    format!("{name}: {path:?} is not a .png or .svg in the mod"),
                ));
            }
        }

        if file.effects.len() > MAX_EFFECTS {
            return Err(bad(
                "effects",
                format!("{} effects, at most {MAX_EFFECTS}", file.effects.len()),
            ));
        }
        let effects = effects::read(&file.effects, &t.titles, has)?;

        for (name, path) in &file.shaders {
            if !valid_key(name) {
                return Err(bad(
                    "shaders",
                    format!("{name:?} is not a name: letters, digits, '-', '_'"),
                ));
            }
            let lower = path.to_ascii_lowercase();
            if !(lower.ends_with(".wgsl") || lower.ends_with(".wesl")) || !has(path) {
                return Err(bad(
                    "shaders",
                    format!("{name}: {path:?} is not a .wgsl or .wesl in the mod"),
                ));
            }
        }
        if file.shaders.len() > MAX_SHADERS {
            return Err(bad(
                "shaders",
                format!("{} shaders, at most {MAX_SHADERS}", file.shaders.len()),
            ));
        }

        for (name, path) in &file.sounds {
            if !valid_key(name) {
                return Err(bad(
                    "sounds",
                    format!("{name:?} is not a name: letters, digits, '-', '_'"),
                ));
            }
            if !path.to_ascii_lowercase().ends_with(".wav") || !has(path) {
                return Err(bad(
                    "sounds",
                    format!("{name}: {path:?} is not a .wav in the mod"),
                ));
            }
        }
        if file.sounds.len() > MAX_SOUNDS {
            return Err(bad(
                "sounds",
                format!("{} sounds, at most {MAX_SOUNDS}", file.sounds.len()),
            ));
        }

        if !valid_id(&t.id) {
            return Err(bad(
                "id",
                format!(
                    "{:?} is not an id: lowercase letters, digits, '.', '-' and '_', starting with a letter",
                    t.id
                ),
            ));
        }
        if oag_ext_abi::channel_key(&t.id) == oag_ext_abi::TRACK_SENDER {
            return Err(bad(
                "id",
                format!(
                    "{:?} hashes to the track's sender key; rename the mod",
                    t.id
                ),
            ));
        }
        if t.name.trim().is_empty() {
            return Err(bad("name", "empty"));
        }
        let version = semver::Version::parse(&t.version).map_err(|e| {
            bad(
                "version",
                format!("{:?} is not a semver release: {e}", t.version),
            )
        })?;
        if t.authors.is_empty() || t.authors.iter().any(|a| a.trim().is_empty()) {
            return Err(bad("authors", "at least one non-empty author"));
        }
        if t.description.trim().is_empty() {
            return Err(bad("description", "empty"));
        }
        let license = match (t.license, t.license_file) {
            (Some(_), Some(_)) => {
                return Err(bad("license", "name `license` or `license-file`, not both"));
            }
            (Some(expression), None) => {
                spdx_shape(&expression).map_err(|p| bad("license", p))?;
                License::Spdx(expression)
            }
            (None, Some(path)) => {
                if !has(&path) {
                    return Err(bad("license-file", format!("{path:?} is not in the mod")));
                }
                License::File(path)
            }
            (None, None) => License::None,
        };
        let oag = t
            .oag
            .map(|req| {
                semver::VersionReq::parse(&req)
                    .map_err(|e| bad("oag", format!("{req:?} is not a version requirement: {e}")))
            })
            .transpose()?;
        if let Some(count) = t.needs_title_count.filter(|count| *count < 2) {
            return Err(bad(
                "needs-title-count",
                format!("{count} asks for nothing; leave the key out, or name 2 or more"),
            ));
        }
        let channels = channels(file.channels, &t.id)?;
        let texture_pack = file
            .texture_pack
            .map(|table| texture_pack(table, has))
            .transpose()?;
        let default_enabled = t.default_enabled.unwrap_or(texture_pack.is_none());
        let tournament_grid = file
            .tournament
            .map(|table| tournament_grid(table, &t.id))
            .transpose()?;
        Ok(Self {
            id: t.id,
            name: t.name,
            version,
            authors: t.authors,
            license,
            description: t.description,
            repository: t.repository,
            homepage: t.homepage,
            keywords: t.keywords,
            titles: t.titles,
            needs_titles: t.needs_titles,
            needs_title_count: t.needs_title_count,
            oag,
            campaign_medals,
            extension,
            icons: file.icons,
            effects,
            shaders: file.shaders,
            sounds: file.sounds,
            pickup,
            pickup_titles,
            pickup_odds,
            channels,
            texture_pack,
            default_enabled,
            network_races: t.network_races.unwrap_or(true),
            weapon_stats: weapon_stats::read(file.weapon_stats)?,
            ai_aim: ai_aim::read(file.ai_aim)?,
            tournament_grid,
        })
    }

    /// Whether this build of the game is one the mod says it works with.
    #[must_use]
    pub fn works_with(&self, game: &semver::Version) -> bool {
        self.oag.as_ref().is_none_or(|req| req.matches(game))
    }
}

fn texture_pack(table: TexturePackTable, has: &dyn Fn(&str) -> bool) -> Result<TexturePack, Error> {
    let (format, root) = match table.format.as_str() {
        "ppsspp" => {
            let ini = table.ini.unwrap_or_else(|| "textures.ini".to_string());
            if !has(&ini) {
                return Err(bad(
                    "texture-pack.ini",
                    format!("{ini:?} is not in the mod"),
                ));
            }
            (PackFormat::Ppsspp, ini)
        }
        "pcsx2" => {
            let folder = table.folder.ok_or_else(|| {
                bad(
                    "texture-pack.folder",
                    "a pcsx2 pack names its `replacements` folder".to_string(),
                )
            })?;
            (PackFormat::Pcsx2, folder.trim_end_matches('/').to_string())
        }
        other => {
            return Err(bad(
                "texture-pack.format",
                format!("{other:?} is not a pack format this build reads: \"ppsspp\", \"pcsx2\""),
            ));
        }
    };
    Ok(TexturePack {
        format,
        root,
        serials: table.serials,
    })
}

/// The `[channels]` table, each name checked by `oag_ext_abi::check_channel`; a published
/// one must lie in the mod's own namespace, and none may repeat or hash like another.
fn channels(table: Option<ChannelsTable>, id: &str) -> Result<Channels, Error> {
    let Some(table) = table else {
        return Ok(Channels::default());
    };
    for (key, list) in [
        ("channels.publishes", &table.publishes),
        ("channels.listens", &table.listens),
    ] {
        if list.len() > MAX_CHANNELS {
            return Err(bad(
                key,
                format!("{} channels, at most {MAX_CHANNELS}", list.len()),
            ));
        }
        for (i, name) in list.iter().enumerate() {
            oag_ext_abi::check_channel(name).map_err(|why| {
                bad(
                    key,
                    format!("{name:?} is not a channel name ({why}); write `<mod id>/<name>`"),
                )
            })?;
            if list[..i].iter().any(|seen| seen == name) {
                return Err(bad(key, format!("{name:?} is listed twice")));
            }
            let hash = oag_ext_abi::channel_key(name);
            if let Some(other) = list[..i]
                .iter()
                .find(|seen| oag_ext_abi::channel_key(seen) == hash)
            {
                return Err(bad(
                    key,
                    format!("{name:?} and {other:?} hash alike; rename one"),
                ));
            }
        }
    }
    if let Some(name) = table
        .publishes
        .iter()
        .find(|name| oag_ext_abi::namespace(name) != id)
    {
        return Err(bad(
            "channels.publishes",
            format!(
                "{name:?} is not in this mod's namespace; a channel it publishes starts `{id}/`"
            ),
        ));
    }
    Ok(Channels {
        publishes: table.publishes,
        listens: table.listens,
    })
}

fn extension(e: ExtensionTable, has: &dyn Fn(&str) -> bool) -> Result<Extension, Error> {
    let bad_extension = |key: &'static str, problem: String| Error::Bad { key, problem };
    if e.api != oag_ext_abi::ABI {
        return Err(bad_extension(
            "extension.api",
            format!(
                "{} is not an API this build runs ({})",
                e.api,
                oag_ext_abi::ABI
            ),
        ));
    }
    if e.memory_pages == 0 || e.memory_pages > oag_ext_abi::MAX_MEMORY_PAGES {
        return Err(bad_extension(
            "extension.memory_pages",
            format!(
                "{} is not in 1..={} (64 KiB pages)",
                e.memory_pages,
                oag_ext_abi::MAX_MEMORY_PAGES
            ),
        ));
    }
    if e.state_bytes as usize > oag_ext_abi::MAX_STATE_BYTES {
        return Err(bad_extension(
            "extension.state_bytes",
            format!("{} is over {}", e.state_bytes, oag_ext_abi::MAX_STATE_BYTES),
        ));
    }
    if e.rules.is_none() && e.track.is_none() {
        return Err(bad_extension(
            "extension",
            "names no module: add [extension.rules] or [extension.track]".to_string(),
        ));
    }
    let rules = e.rules.map(|r| Rules { module: r.module });
    if let Some(rules) = &rules {
        if e.simulation != Some(true) {
            return Err(bad_extension(
                "extension.simulation",
                format!(
                    "{} is a simulation module; say `simulation = true`",
                    rules.module
                ),
            ));
        }
        if !has(&rules.module) {
            return Err(bad_extension(
                "extension.rules.module",
                format!("{:?} is not in the mod", rules.module),
            ));
        }
    }
    let track = e.track.map(|t| Track {
        module: t.module,
        track: t.track,
    });
    if let Some(track) = &track {
        if e.simulation.is_none() {
            return Err(bad_extension(
                "extension.simulation",
                format!(
                    "say `simulation = true` if {} changes the race, `false` if it only changes the picture",
                    track.module
                ),
            ));
        }
        if e.simulation == Some(false) && e.drives_ai_pickup {
            return Err(bad_extension(
                "extension.drives_ai_pickup",
                "a picture-only module (`simulation = false`) has no pickup".to_string(),
            ));
        }
        for (key, name) in [
            ("extension.track.module", &track.module),
            ("extension.track.track", &track.track),
        ] {
            if !has(name) {
                return Err(bad_extension(key, format!("{name:?} is not in the mod")));
            }
        }
    }
    Ok(Extension {
        simulation: e.simulation == Some(true),
        api: e.api,
        memory_pages: e.memory_pages,
        state_bytes: e.state_bytes,
        drives_ai_pickup: e.drives_ai_pickup,
        rules,
        track,
    })
}

/// What `fire-mod-effect`'s index (15 bits of an argument) can name, kept well inside it.
const MAX_EFFECTS: usize = 256;
/// The most shaders a mod may declare. Chosen.
const MAX_SHADERS: usize = 255;

/// What `play-mod-sound`'s index can name.
const MAX_SOUNDS: usize = 64;

/// A string key or icon name: letters, digits, '-', '_'.
fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub(crate) fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

/// The shape of an SPDX licence expression: identifiers joined by `AND`, `OR`
/// and `WITH`, with parentheses. The identifier list is not checked.
fn spdx_shape(expression: &str) -> Result<(), String> {
    let spaced = expression.replace('(', " ( ").replace(')', " ) ");
    let mut depth = 0_i32;
    let mut want_operand = true;
    let mut seen = false;
    for token in spaced.split_whitespace() {
        match token {
            "(" if want_operand => depth += 1,
            ")" if !want_operand => {
                depth -= 1;
                if depth < 0 {
                    return Err(format!("{expression:?}: unbalanced ')'"));
                }
            }
            "AND" | "OR" | "WITH" if !want_operand => want_operand = true,
            id if want_operand
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
                && !matches!(id, "AND" | "OR" | "WITH" | "(" | ")") =>
            {
                want_operand = false;
                seen = true;
            }
            other => {
                return Err(format!(
                    "{expression:?}: unexpected {other:?} (an SPDX expression such as \"MIT OR Apache-2.0\")"
                ));
            }
        }
    }
    if !seen || want_operand || depth != 0 {
        return Err(format!("{expression:?} is not a complete SPDX expression"));
    }
    Ok(())
}

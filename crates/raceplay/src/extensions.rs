//! Simulation mods in a race: the one call per tick, the event buffer, the command
//! sinks and each module's state blob (`docs/architecture/wasm-extensions/hooks.md`).
//!
//! - **Event**: `wall-contact{slot}`, recorded by [`RaceSim::count_wall_contact`](crate::RaceSim::count_wall_contact) for every
//!   racing craft, a person's or the AI's, on each tick it touches a wall (the same test
//!   [`RaceSim::wall_contact_ticks`] counts). Raised after the call, so it reaches the
//!   guest in the next tick's observation: a one-tick latency, identical everywhere.
//! - **Event**: `hit{slot, amount, weapon}`, folded in by [`Extensions::weapon_hits`] from the
//!   `WeaponHit` each weapon site fills, a hit a Shield absorbed included; one per craft
//!   per tick, delivered at the next call. Every hit source runs after the call.
//! - **Commands**: `give-shield` (the title's Shield for its authored time, never
//!   refreshing a running one), `hold-shield` (floors the timer at two ticks) and
//!   `clear-shield` (zeroes it), all landing at the call, before the step.
//! - **The call**: [`Race::tick_extensions`], between `advance_cannons` and the people's
//!   steps (phase C of `hooks.md`). Modules run in id order; each sees the same events.
//! - **Command**: `scale-thrust{slot, factor}`, `factor` in `[0, 2]` (`MAX_THRUST_FACTOR`; below 1 slows, above 1 is the mod's own engine scale), **multiplied** into
//!   `Ship::pending_thrust_scale`, which this tick's step consumes for a person's craft
//!   (`player_step.rs`) and an AI craft (`field.rs`) alike. Multiplied, not assigned, so a
//!   Leach Beam drain armed at the end of the last tick is kept.
//! - **Track**: the region [`prepare`] lays out at load for a guest's `oag_track` buffer
//!   (pads, triggers, author-defined properties; `track`). Pad entries and trigger
//!   enters and exits are events; `scale-pad` is read by `Race::test_speedup_pads`.
//! - **State**: each module's blob and fault tick live in [`RaceSim`], cloned with a
//!   snapshot and hashed by [`Extensions::hash_into`]. A race with no module hashes
//!   nothing here, so every vanilla hash is unchanged.
//!
//! Behind the `extensions` cargo feature: off, [`prepare`] refuses every source by name
//! and nothing of wasmtime is built or linked.

use std::sync::Arc;

mod admit;
pub use admit::{admit, sources_for_race};
mod channel;
mod identity;
#[cfg(feature = "extensions")]
mod names;
#[cfg(feature = "extensions")]
mod on;
#[cfg(feature = "extensions")]
mod rng;
mod route;
#[cfg(feature = "extensions")]
mod shield;
#[cfg(feature = "extensions")]
mod sound;
mod track;
#[cfg(feature = "extensions")]
mod view_pass;

pub use channel::Declared;
pub use identity::{check_recorded, preflight_recorded, restrict_to};
pub use track::{Track, TrackProps};

/// The most simulation modules one race runs. Chosen.
pub const MAX_SIM_MODS: usize = 4;

/// Reads a module's bytes, on the load thread.
/// One of a mod's `[icons]`: its name, its path in the mod (a report names the file) and a
/// reader for its bytes, a PNG or an SVG by the path's extension.
#[derive(Clone)]
pub struct IconSource {
    /// The key in `[icons]`.
    pub name: String,
    /// The file's path inside the mod.
    pub path: String,
    /// Reads the file.
    pub read: Reader,
}

impl std::fmt::Debug for IconSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IconSource")
            .field("name", &self.name)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl IconSource {
    /// Whether the file is a vector drawing.
    #[must_use]
    pub fn is_svg(&self) -> bool {
        self.path.to_ascii_lowercase().ends_with(".svg")
    }
}

pub type Reader = Arc<dyn Fn() -> Result<Vec<u8>, String> + Send + Sync>;

/// Where a [`Source`] runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Scope {
    /// Every race of the mod's titles: a rules module.
    #[default]
    Rules,
    /// Only a race of this track file (`[extension.track]`); `None` is a track the
    /// composition root could not place on disk (a mod that is not a folder), which no
    /// race matches.
    Track(Option<std::path::PathBuf>),
}

impl Scope {
    /// Whether a race of `foreign_track` (the track file it was asked to race, if any)
    /// runs it.
    fn runs_on(&self, foreign_track: Option<&std::path::Path>) -> bool {
        let Self::Track(track) = self else {
            return true;
        };
        let (Some(track), Some(raced)) = (track, foreign_track) else {
            return false;
        };
        let same = |path: &std::path::Path| path.canonicalize().unwrap_or_else(|_| path.into());
        same(track) == same(raced)
    }
}

/// A simulation module a mod that is on offers this race: what the composition root
/// found in `oag-mod.toml`, with a reader for the `.wasm` so nothing is opened until
/// the race loads it.
#[derive(Clone)]
pub struct Source {
    /// The mod's id; modules run in the order these sort.
    pub mod_id: String,
    /// The mod's `[mod] version`, which a replay records beside the module's hash.
    pub version: String,
    /// The module's path in the mod, for the load report.
    pub module: String,
    /// `[mod] titles`, lowercased and hyphenated: the module runs only on these; empty
    /// is every title.
    pub titles: Vec<String>,
    /// `[extension] api`: the ABI major the module was built against.
    pub api: u32,
    /// `[extension] memory_pages`.
    pub memory_pages: u32,
    /// `[extension] state_bytes`: 0 when the manifest declares none and the module's own
    /// `oag_state_len` says.
    pub state_bytes: u32,
    /// `[extension] drives_ai_pickup`: the engine raises no `pickup-fire` for an AI craft
    /// holding the mod pickup; the module decides and clears it itself.
    pub drives_ai_pickup: bool,
    /// Where it runs.
    pub scope: Scope,
    /// Reads the module.
    pub read: Reader,
    /// The mod's own text for a language: its `strings/<language>.toml` over its
    /// `strings/english.toml`, by string id (the same files its menu rows use).
    pub strings: StringsReader,
    /// The mod's `[icons]`.
    pub icons: Vec<IconSource>,
    /// The mod's `[effects]`, in name order: name and the TOML's path in the mod. A
    /// module's `fire-mod-effect` names one by its key; the load reads them in this order.
    pub effects: Vec<(String, String)>,
    /// The mod's `[shaders]`, in name order: name and the file's path in the mod. A
    /// module's draws and an effect file name one by its key.
    pub shaders: Vec<(String, String)>,
    /// The mod's `[sounds]`, in name order: name and the WAV's path in the mod. A
    /// module's `play-mod-sound` names one by its key.
    pub sounds: Vec<(String, String)>,
    /// Reads any file of the mod by its path (an effect's TOML and PNGs).
    pub files: Files,
    /// The mod's `[pickup]`: the look of the pickup it hands out. A mod without one that
    /// sends `give-pickup` or `pickup-roll` is faulted for the race, naming the table.
    pub pickup: Option<oag_tables::pickup_look::PickupLook>,
    /// The mod's `[pickup.titles.<title>]` looks, each over [`Self::pickup`].
    pub pickup_titles: Vec<(String, oag_tables::pickup_look::PickupLook)>,
    /// The mod's `[[pickup.odds]]`: the weapon pads draw its pickup with these.
    pub pickup_odds: Vec<oag_tables::pickup_look::OddsRow>,
    /// The player's picks on the mod's own choice rows, as indices
    /// (`oag_ext_abi::OPTIONS_AT`), read by `Observation::option`.
    pub options: Picks,
    /// The mod's `[channels]`.
    pub channels: Declared,
}

/// How many choice rows' picks a module is given ([`Source::options`]).
pub const OPTIONS: usize = oag_ext_abi::OPTIONS_LEN;

/// A module's picks on its choice rows, split by the row's `scope`
/// (`docs/architecture/wasm-extensions/hooks.md`, "Picks: sim and view"). A `sim` row's pick
/// reaches the simulation tick and is part of the race's identity; a `view` row's pick reaches
/// only the call whose outputs are drawn, and stays on this device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Picks {
    /// What the simulation tick reads: a `sim` row's pick, and a `view` row's own default.
    pub sim: [u8; OPTIONS],
    /// What the view call reads: every row's pick, `view` rows included.
    pub view: [u8; OPTIONS],
    /// Bit `n` set: row `n` is a `view` row.
    pub view_rows: u8,
}

impl Picks {
    /// These picks with every `sim` row set to the recorded one in `sim` (a row past its end
    /// keeps its own): what a rebuild hands a module in place of this machine's settings. A
    /// `view` row stays this machine's.
    #[must_use]
    pub fn with_sim_picks(mut self, sim: &[u8]) -> Self {
        for (row, &pick) in sim.iter().enumerate().take(OPTIONS) {
            if self.view_rows >> row & 1 == 0 {
                self.sim[row] = pick;
                self.view[row] = pick;
            }
        }
        self
    }

    /// Every row a `sim` row, read the same by both calls.
    #[must_use]
    pub fn all_sim(picks: [u8; OPTIONS]) -> Self {
        Self {
            sim: picks,
            view: picks,
            view_rows: 0,
        }
    }

    /// Whether a view call would read anything the simulation call does not.
    #[must_use]
    pub fn differs(&self) -> bool {
        self.sim != self.view
    }

    /// The `(row, pick)` pairs that belong to the race's identity: a `sim` row off index 0.
    pub fn identity(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        self.sim
            .iter()
            .copied()
            .enumerate()
            .filter(|&(row, pick)| pick != 0 && self.view_rows >> row & 1 == 0)
    }
}

/// A `draw-beam` of this tick: an output, never hashed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    /// The craft it starts at.
    pub from: usize,
    /// The craft it ends at.
    pub to: usize,
    /// Straight-alpha `RGBA` in `0..=1`.
    pub rgba: [f32; 4],
    /// Half its width in world units.
    pub half_width: f32,
    /// The shader, by its place in the sending mod's `[shaders]`.
    pub shader: Option<u16>,
}

/// A `portal-view` of this tick: an output, never hashed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortalRequest {
    /// The entrance's progress on the lap, in track units.
    pub entrance: f32,
    /// Where the exit is: a ring point from a progress, or a trigger's, on a fork's route
    /// when the trigger stands on one. `None` for a progress off the lap or a trigger the
    /// track lacks or that is off the course: the request asks for nothing.
    pub exit: Option<crate::transit::Exit>,
    /// How far the surface reaches from the entrance's centre, in world units.
    pub radius: f32,
    /// When the texture is drawn.
    pub update: oag_ext_abi::ViewUpdate,
    /// A new value draws a snapshot again.
    pub generation: u8,
}

/// A wire colour as straight-alpha `RGBA` in `0..=1`.
#[cfg(feature = "extensions")]
fn unit(rgba: oag_ext_abi::Rgba) -> [f32; 4] {
    [rgba.r, rgba.g, rgba.b, rgba.a].map(|c| f32::from(c) / 255.0)
}

/// Reads a file of a mod by its path in the mod, on the load thread.
pub type Files = Arc<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

/// A mod's own text by string id.
pub type Strings = std::collections::BTreeMap<String, String>;

/// Reads a mod's [`Strings`] for the game's language (`None`: English alone), on the
/// load thread. A language the mod ships no file for gives English's.
pub type StringsReader = Arc<dyn Fn(Option<&str>) -> Strings + Send + Sync>;

impl Source {
    #[cfg(feature = "extensions")]
    /// The look of the mod's pickup on `title`: its row for the title, else `[pickup]`.
    fn look_for(&self, title: &str) -> Option<oag_tables::pickup_look::PickupLook> {
        self.pickup_titles
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(title))
            .map(|(_, look)| look.clone())
            .or_else(|| self.pickup.clone())
    }
}

impl std::fmt::Debug for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Source")
            .field("mod_id", &self.mod_id)
            .field("module", &self.module)
            .field("api", &self.api)
            .field("memory_pages", &self.memory_pages)
            .field("state_bytes", &self.state_bytes)
            .finish_non_exhaustive()
    }
}

/// Finds the [`Source`]s at race load, on the load thread: the composition root's
/// search of the mods that are on, so not even a manifest is read on the thread that
/// draws (`Session::launch_race` runs on it).
#[derive(Clone)]
pub struct Finder(pub Arc<dyn Fn() -> Result<Vec<Source>, String> + Send + Sync>);

impl std::fmt::Debug for Finder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Finder")
    }
}

/// [`Options::extensions`](crate::Options::extensions) plus what
/// [`Options::find_extensions`](crate::Options::find_extensions) finds, its failure
/// in `report`.
#[must_use]
pub fn gather(
    sources: &[Source],
    finder: Option<&Finder>,
    report: &mut Vec<String>,
) -> Vec<Source> {
    let mut all = sources.to_vec();
    if let Some(finder) = finder {
        match (finder.0)() {
            Ok(found) => all.extend(found),
            Err(e) => push(
                report,
                format!("mods: {e}; the race runs no simulation mod"),
            ),
        }
    }
    all
}

/// The modules the load compiled, for [`Race::start`](crate::Race::start).
#[derive(Debug, Clone, Default)]
pub struct Prepared {
    #[cfg(feature = "extensions")]
    modules: Vec<(String, oag_modhost::Module)>,
    /// Whether a track module is among them: the load then builds the host title's
    /// rain for it ([`Self::has_track_module`]).
    track_module: bool,
    /// Each module as a replay names it, in module order.
    uses: Vec<oag_replay::header::ModUse>,
    /// The track as the modules read it.
    #[cfg(feature = "extensions")]
    region: track::Region,
    /// Each module's mod's own text for the race's language, in module order.
    #[cfg(feature = "extensions")]
    strings: Vec<Strings>,
    /// Each module's mod's `[pickup]`, in module order.
    #[cfg(feature = "extensions")]
    pickups: Vec<Option<oag_tables::pickup_look::PickupLook>>,
    /// Each module's `[extension] drives_ai_pickup`, in module order.
    #[cfg(feature = "extensions")]
    drives_ai: Vec<bool>,
    /// Each module's mod's `[channels]` publishes, in module order.
    #[cfg(feature = "extensions")]
    publishes: Vec<Vec<(u32, String)>>,
    /// Each module's [`Source::options`], in module order.
    #[cfg(feature = "extensions")]
    options: Vec<Picks>,
    /// The keys of each module's mod's `[icons]`, `[shaders]`, `[effects]` and `[sounds]`,
    /// in module order.
    #[cfg(feature = "extensions")]
    names: Vec<names::Names>,
    /// Each module whose mod declares `[[pickup.odds]]` (the weapon pads draw its pickup
    /// with them), in module order, with its rows and the race's title.
    #[cfg(feature = "extensions")]
    odds: Vec<(usize, Vec<oag_tables::pickup_look::OddsRow>, String)>,
    /// The race's title as the observation's key (`oag_ext_abi::channel_key` of its slug).
    #[cfg(feature = "extensions")]
    title: u32,
    /// The track's triggers that send a channel: with no module too.
    beacons: channel::Beacons,
}

impl Prepared {
    /// The ids of the mods whose modules loaded, which a recording lists
    /// ([`crate::race_mods`]).
    pub(crate) fn mod_ids(&self) -> Vec<String> {
        self.uses.iter().map(|used| used.id.clone()).collect()
    }

    /// Whether a module bound to this race's track file loaded.
    #[must_use]
    pub fn has_track_module(&self) -> bool {
        self.track_module
    }
}

/// Reads and compiles the `sources` that are for `title` (its slug) and, for a track
/// module, for `foreign_track` (the track file raced), at race load, and lays out
/// `track` for them. A module that fails leaves its mod out and says why in `report`;
/// the race runs without it. A track past the ABI's caps leaves every module out, by
/// name.
#[must_use]
pub fn prepare(
    sources: &[Source],
    title: &str,
    foreign_track: Option<&std::path::Path>,
    track: Track<'_>,
    language: Option<&str>,
    report: &mut Vec<String>,
) -> Prepared {
    let beacons = channel::Beacons::new(&track.props.triggers);
    let sources: Vec<&Source> = sources
        .iter()
        .filter(|s| s.titles.is_empty() || s.titles.iter().any(|t| t.eq_ignore_ascii_case(title)))
        .filter(|s| s.scope.runs_on(foreign_track))
        .collect();
    #[cfg(not(feature = "extensions"))]
    {
        let _ = (track, language);
        for source in sources {
            push(
                report,
                format!(
                    "mod {}: {} left out: this build has no `extensions` feature",
                    source.mod_id, source.module
                ),
            );
        }
        Prepared {
            beacons,
            ..crate::extensions::Prepared::default()
        }
    }

    #[cfg(feature = "extensions")]
    {
        if sources.is_empty() {
            return Prepared {
                beacons,
                ..crate::extensions::Prepared::default()
            };
        }
        let region = match track::encode(track) {
            Ok(region) => region,
            Err(e) => {
                push(
                    report,
                    format!(
                        "mods: track {} carries {e}; the race runs no simulation mod",
                        track.name
                    ),
                );
                return Prepared {
                    beacons,
                    ..crate::extensions::Prepared::default()
                };
            }
        };
        let mut sorted = sources;
        sorted.sort_by(|a, b| a.mod_id.cmp(&b.mod_id));
        let mut modules = Vec::new();
        let mut strings = Vec::new();
        let mut pickups = Vec::new();
        let mut drives_ai = Vec::new();
        let mut publishes = Vec::new();
        let mut options = Vec::new();
        let mut names = Vec::new();
        let mut odds = Vec::new();
        let mut pickup_mods = 0;
        let mut track_module = false;
        let mut uses = Vec::new();
        for source in sorted {
            let label = format!("mod {}: {}", source.mod_id, source.module);
            if modules.len() == MAX_SIM_MODS {
                push(
                    report,
                    format!(
                        "{label} left out: a race runs at most {MAX_SIM_MODS} simulation modules"
                    ),
                );
                continue;
            }
            if source.look_for(title).is_some()
                && let Err(why) = on::pickup_kind(pickup_mods)
            {
                push(report, format!("{label} left out: {why}"));
                continue;
            }
            if source.api != oag_ext_abi::ABI {
                push(
                    report,
                    format!(
                        "{label} left out: built for API {}, this host is API {}",
                        source.api,
                        oag_ext_abi::ABI
                    ),
                );
                continue;
            }
            let limits = oag_modhost::Limits {
                memory_pages: source.memory_pages,
                state_bytes: source.state_bytes,
                fuel: oag_modhost::FUEL_PER_TICK,
            };
            match (source.read)()
                .map_err(|e| format!("cannot be read: {e}"))
                .and_then(|wasm| {
                    let sha256 = identity::sha256_hex(&wasm);
                    oag_modhost::Module::compile(&wasm, limits)
                        .map(|module| (module, sha256))
                        .map_err(|e| e.to_string())
                }) {
                Ok((module, sha256)) => {
                    log::debug!(
                        "{label}: runs on the {} engine",
                        oag_modhost::engine_name().unwrap_or("unbuilt")
                    );
                    push(
                        report,
                        format!(
                            "{label}: {} loaded, {} state bytes, {} fuel a tick; the race is MODDED and its replay names the module",
                            match source.scope {
                                Scope::Rules => "simulation module",
                                Scope::Track(_) => "track module",
                            },
                            module.limits().state_bytes,
                            oag_modhost::FUEL_PER_TICK
                        ),
                    );
                    track_module |= matches!(source.scope, Scope::Track(_));
                    if !source.pickup_odds.is_empty() {
                        odds.push((modules.len(), source.pickup_odds.clone(), title.to_string()));
                    }
                    pickup_mods += usize::from(source.look_for(title).is_some());
                    uses.push(identity::used(source, sha256, module.limits().state_bytes));
                    modules.push((source.mod_id.clone(), module));
                    strings.push((source.strings)(language));
                    pickups.push(source.look_for(title));
                    drives_ai.push(source.drives_ai_pickup);
                    publishes.push(channel::publishes(&source.channels));
                    options.push(source.options);
                    names.push(names::Names::of(source));
                }
                Err(e) => push(report, format!("{label} left out: {e}")),
            }
        }
        Prepared {
            modules,
            track_module,
            uses,
            region,
            strings,
            pickups,
            drives_ai,
            publishes,
            options,
            names,
            odds,
            title: oag_ext_abi::channel_key(&title.to_ascii_lowercase()),
            beacons,
        }
    }
}

/// The icons of the mods that are on for a race.
#[cfg(feature = "view")]
#[derive(Debug, Default, Clone)]
pub struct ModIcons {
    /// The PNGs, decoded.
    pub raster: Vec<oag_hud::sprite::DecodedImage>,
    /// The SVGs, parsed; rasterised once the HUD knows the size of the slot they draw in
    /// ([`oag_hud::Assets::rasterise_vector_icons`]).
    pub vector: Vec<oag_hud::svg::VectorIcon>,
}

/// The `[icons]` of every mod that is on for this race (`title`, and `foreign_track` for
/// a track module), under the keys [`mod_icon_src`] gives: a PNG decoded for the HUD's
/// sheet, an SVG parsed. Read on the load thread with the rest of the load. One that is
/// missing or does not decode or parse draws nothing, and `report` names the file and
/// the reader's error.
#[cfg(feature = "view")]
#[must_use]
pub fn mod_icons(
    sources: &[Source],
    title: &str,
    foreign_track: Option<&std::path::Path>,
    report: &mut Vec<String>,
) -> ModIcons {
    #[cfg(not(feature = "extensions"))]
    {
        let _ = (sources, title, foreign_track, report);
        ModIcons::default()
    }

    #[cfg(feature = "extensions")]
    {
        let mut seen = std::collections::BTreeSet::new();
        let mut out = ModIcons::default();
        for source in for_race(sources, title, foreign_track) {
            if !seen.insert(source.mod_id.clone()) {
                continue;
            }
            for icon in &source.icons {
                let (name, path) = (&icon.name, &icon.path);
                let label = format!("mod {}: icon {name} ({path})", source.mod_id);
                let src = mod_icon_src(&source.mod_id, name);
                let bytes = match (icon.read)() {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        push(report, format!("{label} left out: {e}; draws nothing"));
                        continue;
                    }
                };
                if icon.is_svg() {
                    match oag_hud::svg::VectorIcon::parse(src, &bytes) {
                        Ok(vector) => out.vector.push(vector),
                        Err(e) => push(report, format!("{label} left out: {e}; draws nothing")),
                    }
                    continue;
                }
                match decode_png(&bytes) {
                    Ok((width, height, rgba)) => {
                        // Where the art is on the canvas, for the pickup's slot
                        // (`oag_hud::pickup::mod_icon_draw`); `hud-icon` ignores it.
                        let art = art_box(width, height, &rgba);
                        out.raster.push(oag_hud::sprite::DecodedImage {
                            src,
                            width,
                            height,
                            rgba,
                            quad_extent: art.map(|(extent, _)| extent),
                            quad_centre: art.map(|(_, centre)| centre),
                            blend: None,
                        });
                    }
                    Err(e) => push(report, format!("{label} left out: {e}; draws nothing")),
                }
            }
        }
        out
    }
}

/// The sources of the mods that are on for a race of `title` (and `foreign_track`, for a
/// track module).
#[cfg(all(feature = "view", feature = "extensions"))]
pub(crate) fn for_race<'a>(
    sources: &'a [Source],
    title: &'a str,
    foreign_track: Option<&'a std::path::Path>,
) -> impl Iterator<Item = &'a Source> {
    sources
        .iter()
        .filter(move |s| {
            s.titles.is_empty() || s.titles.iter().any(|t| t.eq_ignore_ascii_case(title))
        })
        .filter(move |s| s.scope.runs_on(foreign_track))
}

/// The box of the pixels a PNG draws (alpha above 16): its size and where its middle is
/// from the canvas's, in pixels, y down. `None` for an image with nothing drawn.
#[cfg(all(feature = "view", feature = "extensions"))]
pub(crate) fn art_box(width: u32, height: u32, rgba: &[u8]) -> Option<([f32; 2], [f32; 2])> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (u32::MAX, u32::MAX, 0, 0);
    for (i, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] <= 16 {
            continue;
        }
        let (x, y) = (i as u32 % width, i as u32 / width);
        (min_x, min_y) = (min_x.min(x), min_y.min(y));
        (max_x, max_y) = (max_x.max(x), max_y.max(y));
    }
    if min_x > max_x || min_y > max_y || width == 0 || height == 0 {
        return None;
    }
    let extent = [(max_x - min_x + 1) as f32, (max_y - min_y + 1) as f32];
    let centre = [
        (min_x + max_x + 1) as f32 * 0.5 - width as f32 * 0.5,
        (min_y + max_y + 1) as f32 * 0.5 - height as f32 * 0.5,
    ];
    Some((extent, centre))
}

/// A PNG as RGBA8: `(width, height, pixels)`.
#[cfg(feature = "view")]
pub(crate) fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let pixels = &buf[..frame.buffer_size()];
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 0xff])
            .collect(),
        png::ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|&g| [g, g, g, 0xff]).collect(),
        png::ColorType::Indexed => return Err("an indexed PNG survived expansion".into()),
    };
    Ok((frame.width, frame.height, rgba))
}

/// The sheet key of a mod's own icon.
#[must_use]
pub fn mod_icon_src(mod_id: &str, name: &str) -> String {
    format!("mod:{mod_id}/{name}")
}

/// The text the string id `key` names in a mod's `strings`; `None` when it has none,
/// and the item draws nothing.
#[must_use]
pub fn resolve_string(strings: Option<&Strings>, key: &str) -> Option<String> {
    strings?.get(key).cloned()
}

/// A load report line, also logged at `info`: a modded race says so at the default
/// filter, where the rest of the report is `debug`.
fn push(report: &mut Vec<String>, line: String) {
    log::info!("{line}");
    report.push(line);
}

/// The kind the `held`-th pickup-declaring mod gets: for the test of the cap.
#[cfg(all(test, feature = "extensions"))]
pub(crate) fn pickup_kind_for_tests(held: usize) -> Result<oag_tables::weapons::ModKind, String> {
    on::pickup_kind(held)
}

/// Faults module `index` as a refused reply does: for tests.
#[cfg(all(test, feature = "extensions"))]
pub(crate) fn fault_for_tests(race: &mut crate::Race, index: usize) {
    on::fault(&mut race.core.sim, index, "a test faulted it".into());
}

/// The race-wide outputs of `set-weather`, `set-sun` and `grade-sky` this tick. Each is
/// its own identity when unsent, so a race without a module draws the vanilla frame.
/// Two modules sending the same command: the later module in id order wins (chosen).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sky {
    /// `set-weather`'s rain strength, `None` when not sent.
    pub rain: Option<f32>,
    /// `set-sun`'s intensity; `1.0` when not sent.
    pub sun: f32,
    /// `grade-sky`'s grey; `0.0` when not sent.
    pub grey: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            rain: None,
            sun: 1.0,
            grey: 0.0,
        }
    }
}

/// One module's numbers for the dev overlay, after the last tick. An output, never
/// state, never hashed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// The mod's id.
    pub mod_id: String,
    /// Fuel the last call used.
    pub fuel_used: u64,
    /// The most any call this race used.
    pub fuel_peak: u64,
    /// Fuel a call may use.
    pub fuel_budget: u64,
    /// The guest's linear memory in bytes after the last call that ran.
    pub memory_bytes: u64,
    /// The most linear memory any call this race ended with.
    pub memory_peak: u64,
    /// The memory the manifest allows: `memory_pages` in bytes. Not a reservation.
    pub memory_cap: u64,
    /// The state blob's length in bytes: the manifest's `state_bytes`.
    pub state_bytes: u64,
    /// The last call's wall time, microseconds.
    pub call_us: f32,
    /// The tick the module faulted on, and why; it has not run since.
    pub faulted: Option<(u64, String)>,
}

/// Events a cap dropped over the race, per kind. A report, never hashed: it is a count of
/// what was dropped, and the drop itself is deterministic (sorted order, fixed caps), so
/// every machine drops the same events at the same tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drops {
    /// Modules' `mod` events past `MAX_MOD_EVENTS` in a tick.
    pub mod_events: u64,
    /// The track's `mod` events past `MAX_TRACK_EVENTS` in a tick.
    pub track_events: u64,
    /// Engine events past `MAX_EVENTS` (after the `mod` events) in a tick.
    pub engine_events: u64,
}

#[cfg(feature = "extensions")]
impl Drops {
    /// Adds one tick's drops, saying so in the log the first time each kind drops.
    pub(super) fn note(&mut self, tick: u64, mods: usize, track: usize, engine: usize) {
        let kinds = [
            (
                &mut self.mod_events,
                mods,
                "module",
                oag_ext_abi::MAX_MOD_EVENTS,
            ),
            (
                &mut self.track_events,
                track,
                "track",
                oag_ext_abi::MAX_TRACK_EVENTS,
            ),
            (
                &mut self.engine_events,
                engine,
                "engine",
                oag_ext_abi::MAX_EVENTS,
            ),
        ];
        for (total, dropped, kind, cap) in kinds {
            if dropped > 0 && *total == 0 {
                log::warn!(
                    "mods: {dropped} {kind} events past the cap of {cap} a tick dropped at tick {tick} (counted in Extensions::drops; later drops are not logged)"
                );
            }
            *total += dropped as u64;
        }
    }
}

/// The race's simulation modules: their state (hashed) and their reports (not).
#[derive(Debug, Clone, Default)]
pub struct Extensions {
    #[cfg(feature = "extensions")]
    on: on::On,
    /// Each module as a replay names it, in module order.
    uses: Vec<oag_replay::header::ModUse>,
    /// The track's triggers that send a channel.
    beacons: channel::Beacons,
    /// When each channel last fired (`channel`).
    fired: Vec<(u32, f32, u64)>,
}

impl Extensions {
    /// This tick's `portal-view` of `slot`, as a guest changing what it asks would leave it.
    #[cfg(all(test, feature = "extensions"))]
    pub(crate) fn set_portal_view(&mut self, slot: usize, request: PortalRequest) {
        self.on.portal_views[slot] = Some(request);
    }

    /// The state for the modules `prepared` holds, blobs zeroed.
    #[must_use]
    pub fn new(prepared: Prepared) -> Self {
        #[cfg(not(feature = "extensions"))]
        {
            Self {
                uses: prepared.uses,
                beacons: prepared.beacons,
                fired: Vec::new(),
            }
        }
        #[cfg(feature = "extensions")]
        {
            Self {
                on: on::On::new(
                    prepared.modules,
                    prepared.region,
                    prepared.strings,
                    prepared.pickups,
                    prepared.drives_ai,
                    prepared.publishes,
                    prepared.odds,
                )
                .with_title(prepared.title)
                .with_options(&prepared.options)
                .with_names(prepared.names),
                uses: prepared.uses,
                beacons: prepared.beacons,
                fired: Vec::new(),
            }
        }
    }

    /// Seeds each module's random stream from the race's `seed` and the module's id.
    #[must_use]
    pub fn seeded(self, seed: u64) -> Self {
        #[cfg(feature = "extensions")]
        {
            Self {
                on: self.on.with_seed(seed),
                ..self
            }
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = seed;
            self
        }
    }

    /// The stream a module of `mod_id` draws from in a race seeded `seed`.
    #[cfg(all(test, feature = "extensions"))]
    pub(crate) fn rng_stream_for_tests(seed: u64, mod_id: &str) -> oag_core::Rng {
        rng::stream(seed, mod_id)
    }

    /// The modules as a replay names them, in module order.
    #[must_use]
    pub fn uses(&self) -> &[oag_replay::header::ModUse] {
        &self.uses
    }

    /// Whether any module runs in this race: the race is MODDED.
    #[must_use]
    pub fn any(&self) -> bool {
        #[cfg(feature = "extensions")]
        {
            !self.on.slots.is_empty()
        }
        #[cfg(not(feature = "extensions"))]
        {
            false
        }
    }

    /// The weights a weapon pad draws each mod's own pickup with in `class`, one row per
    /// mod that declares them, in kind order: none in every race without one, and none
    /// for a module that has faulted.
    pub(super) fn pickup_odds(
        &self,
        class: &str,
    ) -> Vec<(oag_tables::weapons::Weapon, oag_tables::weapons::PickupOdds)> {
        #[cfg(feature = "extensions")]
        {
            self.on.pickup_odds(class)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = class;
            Vec::new()
        }
    }

    /// The centre of the track file's trigger volume `index`, for a move to it: `None`
    /// where the track has none (or this build has no `extensions` feature).
    pub(super) fn trigger_centre(&self, index: usize) -> Option<oag_core::math::Vec3> {
        #[cfg(feature = "extensions")]
        {
            let trigger = self.on.region.triggers.get(index)?;
            Some(oag_core::math::Vec3::from_array(trigger.centre()))
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = index;
            None
        }
    }

    /// A weapon pad just drew `weapon`: the mod whose `pickup-roll` turns this grant into
    /// its own pickup, if any. Counts the grant. `None` in every race without one.
    pub(super) fn rolls(
        &mut self,
        slot: usize,
        weapon: oag_tables::weapons::Weapon,
    ) -> Option<oag_tables::weapons::ModKind> {
        #[cfg(feature = "extensions")]
        {
            self.on.rolls(slot, weapon)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = (slot, weapon);
            None
        }
    }

    /// `slot`'s `hud-*` outputs this tick, for the HUD: recolours, shakes, a bar's added
    /// share, text and icons. Quiet without a module. Never hashed.
    #[cfg(feature = "view")]
    #[must_use]
    pub fn hud(&self, slot: usize, tick: u64) -> oag_hud::ext_draws::Outputs {
        #[cfg(feature = "extensions")]
        {
            self.on.hud_outputs(slot, tick)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = (slot, tick);
            oag_hud::ext_draws::Outputs::default()
        }
    }

    /// The look of `slot`'s held mod pickup of `kind` this tick, for the HUD to keep while
    /// the pickup fades out after its use. Never hashed.
    #[must_use]
    pub fn pickup_look(
        &self,
        slot: usize,
        kind: oag_tables::weapons::ModKind,
    ) -> Option<oag_tables::pickup_look::PickupLook> {
        #[cfg(feature = "extensions")]
        {
            self.on.pickup_look(slot, kind)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = (slot, kind);
            None
        }
    }

    /// What a module's race-wide outputs ask this tick: `None` strength is no rain.
    /// Held for the view half, never hashed, `Sky::default()` in every race without one.
    #[must_use]
    pub fn sky(&self) -> Sky {
        #[cfg(feature = "extensions")]
        {
            self.on.sky
        }
        #[cfg(not(feature = "extensions"))]
        {
            Sky::default()
        }
    }

    /// The `fire-effect`s queued since the view last drew them.
    #[cfg(feature = "view")]
    pub(super) fn take_effects(&mut self) -> Vec<(usize, crate::extension_effects::Fired)> {
        #[cfg(feature = "extensions")]
        {
            std::mem::take(&mut self.on.effects)
        }
        #[cfg(not(feature = "extensions"))]
        {
            Vec::new()
        }
    }

    /// What speed pad `pad` pushes `slot` by this tick: the pad's race-wide
    /// `scale-pad` times the slot's. Exactly `1.0` in every race without a module.
    pub(super) fn pad_factor(&self, slot: usize, pad: usize) -> f32 {
        #[cfg(feature = "extensions")]
        {
            self.on.pad_factor(slot, pad)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = (slot, pad);
            1.0
        }
    }

    /// `slot` entered speed pad `pad` (`speed-pad`), or, `weapon`, weapon pad `pad`.
    pub(super) fn pad_entered(&mut self, slot: usize, pad: usize, weapon: bool) {
        #[cfg(feature = "extensions")]
        self.on.pad_entered(slot, pad, weapon);
        #[cfg(not(feature = "extensions"))]
        let _ = (slot, pad, weapon);
    }

    /// Which of the track's triggers `slot` is inside this tick: any point of its
    /// sweep (`Race::pad_sweep`) in the box. The modules' events are tested only while a
    /// module runs; a trigger that sends a channel is tested always, and raises it for the
    /// modules (next tick) and for `oag_on` animations (`tick` is when it fired).
    pub(super) fn test_triggers(&mut self, slot: usize, sweep: &[oag_core::math::Vec3], tick: u64) {
        for channel in self.beacons.entered(slot, sweep) {
            self.note_fired(channel, 1.0, tick);
            #[cfg(feature = "extensions")]
            self.on.mail_from_track(slot, channel);
        }
        #[cfg(feature = "extensions")]
        self.on.test_triggers(slot, sweep);
    }

    /// The module owning the mod pickup of `kind` decides when an AI craft uses it, so the
    /// engine raises no `pickup-fire` for one (`[extension] drives_ai_pickup`).
    pub(super) fn guest_drives_ai_pickup(&self, kind: oag_tables::weapons::ModKind) -> bool {
        #[cfg(feature = "extensions")]
        {
            self.on.guest_drives_ai_pickup(kind)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = kind;
            false
        }
    }

    /// Whether a `pickup-fire` is raised for `slot` and not yet delivered.
    #[cfg(all(test, feature = "extensions"))]
    pub(crate) fn fire_raised(&self, slot: usize) -> bool {
        self.on.fires.iter().any(|fires| fires & (1 << slot) != 0)
    }

    /// The mod's own pickup's fire (`absorbed == false`) or absorb, raised for the module.
    pub(super) fn pickup_used(
        &mut self,
        slot: usize,
        kind: oag_tables::weapons::ModKind,
        absorbed: bool,
    ) {
        #[cfg(feature = "extensions")]
        self.on.pickup_used(slot, kind, absorbed);
        #[cfg(not(feature = "extensions"))]
        let _ = (slot, kind, absorbed);
    }

    /// `slot`'s mod engine scale for this tick's step, reset to `1.0` as it is taken:
    /// `1.0` in every race without a module.
    pub(super) fn take_boost(&mut self, slot: usize) -> f32 {
        #[cfg(feature = "extensions")]
        {
            if self.on.slots.is_empty() {
                return 1.0;
            }
            std::mem::replace(&mut self.on.boost[slot], 1.0)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            1.0
        }
    }

    /// Records this step's weapon hits for the modules' `hit` event.
    pub(super) fn weapon_hits(&mut self, hits: &[oag_weapons::projectile::WeaponHit]) {
        #[cfg(feature = "extensions")]
        self.on.weapon_hits(hits);
        #[cfg(not(feature = "extensions"))]
        let _ = hits;
    }

    /// The slots a `give-shield` started this tick, one bit each, cleared as taken.
    #[cfg(feature = "extensions")]
    pub(super) fn take_shield_gives(&mut self) -> u32 {
        std::mem::take(&mut self.on.gave)
    }

    /// Records a wall contact for `slot` this tick (at most once per slot per tick).
    pub(super) fn wall_contact(&mut self, slot: usize) {
        #[cfg(feature = "extensions")]
        self.on.wall_contact(slot);
        #[cfg(not(feature = "extensions"))]
        let _ = slot;
    }

    /// The modules' state into the race hash: nothing at all when no module runs.
    pub(super) fn hash_into(&self, hasher: &mut oag_core::hash::StateHasher) {
        #[cfg(feature = "extensions")]
        if self.any() {
            self.beacons.hash_into(hasher);
        }
        #[cfg(feature = "extensions")]
        self.on.hash_into(hasher);
        #[cfg(not(feature = "extensions"))]
        let _ = hasher;
    }

    /// Module `index`'s state blob (id order), as its last call left it: for tests and
    /// tools; nothing simulated reads it from here.
    #[must_use]
    pub fn state(&self, index: usize) -> Option<&[u8]> {
        #[cfg(feature = "extensions")]
        {
            self.on.slots.get(index).map(|slot| slot.blob.as_slice())
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = index;
            None
        }
    }

    /// The `fire-effect`s queued this tick, not yet drawn.
    #[cfg(all(test, feature = "extensions"))]
    pub(crate) fn effects_for_tests(&self) -> Vec<(usize, crate::extension_effects::Fired)> {
        self.on.effects.clone()
    }

    /// Module `index`'s state blob.
    #[cfg(all(test, feature = "extensions"))]
    pub(crate) fn blob_for_tests(&self, index: usize) -> Vec<u8> {
        self.on.slot_blob(index)
    }

    /// The events the caps dropped so far: all zero in a race that stays inside them.
    #[must_use]
    pub fn drops(&self) -> Drops {
        #[cfg(feature = "extensions")]
        {
            self.on.drops
        }
        #[cfg(not(feature = "extensions"))]
        {
            Drops::default()
        }
    }

    /// The loops of their own sounds the modules hold, by mod id.
    #[must_use]
    pub fn sound_loops(&self) -> Vec<oag_gameplay::cue::ModSoundLoop> {
        #[cfg(feature = "extensions")]
        {
            self.on.sound_loops()
        }
        #[cfg(not(feature = "extensions"))]
        {
            Vec::new()
        }
    }

    /// Each module's numbers after the last tick, in id order.
    #[must_use]
    pub fn reports(&self) -> Vec<Report> {
        #[cfg(feature = "extensions")]
        {
            self.on.reports()
        }
        #[cfg(not(feature = "extensions"))]
        {
            Vec::new()
        }
    }
}

impl crate::Race {
    /// Phase C: each module's `tick`, its commands into this tick's step. With no
    /// module, returns at once and touches nothing.
    pub(super) fn tick_extensions(&mut self, inputs: &oag_gameplay::PlayerInputs, transited: u32) {
        #[cfg(feature = "extensions")]
        {
            on::tick(&mut self.core.sim, inputs, transited);
            self.core.sim.run_motion();
            #[cfg(feature = "view")]
            self.run_warnings();
            let gave = self.core.sim.extensions.take_shield_gives();
            for slot in (0..oag_gameplay::MAX_SHIPS).filter(|slot| gave & (1 << slot) != 0) {
                crate::stage::stage!(self).shield_activate(slot);
            }
        }
        #[cfg(not(feature = "extensions"))]
        let _ = (inputs, transited);
    }

    /// The call's `raise-warning`s, in module then reply order, onto the viewer's HUD. A
    /// module that faulted this call raises none.
    #[cfg(all(feature = "extensions", feature = "view"))]
    fn run_warnings(&mut self) {
        let warnings = std::mem::take(&mut self.core.sim.extensions.on.warnings);
        for (module, slot, look) in warnings {
            if !on::faulted(&self.core.sim, module) {
                self.raise_mod_warning(slot, look);
            }
        }
    }
}

impl crate::RaceSim {
    /// The call's `transit` and `probe-clearance` commands, in module then reply order: a
    /// transit the race refuses ([`RaceSim::begin_transit`](crate::RaceSim::begin_transit)) faults its module, but for a craft
    /// an earlier module's transit took first, which is dropped; a probe's answer waits for
    /// the next call's `clearance` event.
    #[cfg(feature = "extensions")]
    fn run_motion(&mut self) {
        let motion = std::mem::take(&mut self.extensions.on.motion);
        for (index, command) in motion {
            if on::faulted(self, index) {
                continue;
            }
            // Not moved by a module: a craft that may not use its pickup (a wreck), and one
            // an earlier module took out of the world in this call, which no observation
            // could have shown the later one.
            if let oag_ext_abi::Command::Transit { slot, .. } = command
                && (!self.may_use_pickup(slot.index())
                    || self.world.ships[slot.index()].transit.is_some())
            {
                continue;
            }
            match command {
                oag_ext_abi::Command::Transit {
                    slot,
                    ticks,
                    distance,
                    exit_factor,
                } => {
                    if let Err(why) = self.begin_transit(slot.index(), ticks, distance, exit_factor)
                    {
                        on::fault(self, index, format!("transit refused: {why}"));
                    }
                }
                oag_ext_abi::Command::ProbeClearance {
                    slot,
                    distance,
                    radius,
                } => {
                    let answer = self.clearance(slot.index(), distance, radius);
                    self.extensions.on.clearance[index][slot.index()] = Some(answer);
                }
                oag_ext_abi::Command::FireModEffectAhead {
                    slot,
                    effect,
                    distance,
                } => {
                    let own = self.extensions.on.slots[index]
                        .names
                        .effect(effect.as_str());
                    if let Some(own) = own {
                        self.fire_effect_ahead(index, slot.index(), own, distance);
                    }
                }
                _ => {}
            }
        }
    }

    /// `fire-mod-effect-ahead`: the effect, queued for the view at the middle of the road
    /// `distance` ahead of `slot`'s craft. A distance that does not resolve, or a road with
    /// no spline there, draws nothing.
    #[cfg(feature = "extensions")]
    fn fire_effect_ahead(
        &mut self,
        module: usize,
        slot: usize,
        own: u16,
        distance: oag_ext_abi::Distance,
    ) {
        let Ok((exit, _)) = self.exit_ahead(slot, distance) else {
            return;
        };
        let Some((_, up, at, _)) = self.road_frame(exit) else {
            return;
        };
        self.extensions.on.fire_effect_at(module, slot, own, at, up);
    }
}

impl crate::Race {
    /// The modules' `fire-effect`s, each at its craft's nozzle (the hull's back end),
    /// played from the title's own effect for that trigger or the mod's own effect file;
    /// one that is absent draws nothing (the load report names every one).
    #[cfg(feature = "view")]
    pub(super) fn draw_extension_effects(&mut self) {
        for (slot, fired) in self.core.sim.extensions.take_effects() {
            self.view.play_fired(&self.core, slot, &fired);
        }
    }
}

impl crate::RaceSim {
    /// `slot`'s view's `screen-fill` this tick as straight-alpha `RGBA` in `0..=1`, or
    /// `None` with none (and in a race without a module).
    #[must_use]
    pub fn extension_fill(&self, slot: usize) -> Option<[f32; 4]> {
        #[cfg(feature = "extensions")]
        {
            let (rgba, shader) = (*self.extensions.on.fill.get(slot)?)?;
            (shader.is_none() && rgba.a > 0).then(|| unit(rgba))
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            None
        }
    }

    /// `slot`'s view's `screen-fill` this tick where a shader draws it: the sending mod, the
    /// shader's place in its `[shaders]`, the colour. A wash of alpha 0 still runs: the
    /// shader says what the colour means.
    #[cfg(feature = "view")]
    #[must_use]
    pub(crate) fn extension_shaded_fill(&self, slot: usize) -> Option<(&str, u16, [f32; 4])> {
        #[cfg(feature = "extensions")]
        {
            let on = &self.extensions.on;
            let (rgba, shader) = (*on.fill.get(slot)?)?;
            let (module, shader) = shader?;
            Some((on.module_id(module), shader, unit(rgba)))
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            None
        }
    }

    /// This tick's `draw-beam`s, with the sending mod.
    #[cfg(feature = "view")]
    pub(crate) fn extension_beams(&self) -> impl Iterator<Item = (&str, Beam)> {
        #[cfg(feature = "extensions")]
        {
            let on = &self.extensions.on;
            on.beams
                .iter()
                .map(|(module, beam)| (on.module_id(*module), *beam))
        }
        #[cfg(not(feature = "extensions"))]
        {
            std::iter::empty()
        }
    }

    /// This tick's `portal-view` for `slot`'s view.
    #[cfg(feature = "view")]
    pub(crate) fn extension_portal_view(&self, slot: usize) -> Option<PortalRequest> {
        #[cfg(feature = "extensions")]
        {
            self.extensions.on.portal_views[slot]
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            None
        }
    }

    /// This tick's `set-shader-param`s for `slot`'s view: mod, shader place, scalar, value.
    #[cfg(feature = "view")]
    pub(crate) fn extension_shader_params(
        &self,
        slot: usize,
    ) -> impl Iterator<Item = (&str, u16, u8, f32)> {
        #[cfg(feature = "extensions")]
        {
            let on = &self.extensions.on;
            on.shader_params
                .iter()
                .filter(move |sent| sent.slot == slot)
                .map(|sent| {
                    (
                        on.module_id(sent.module),
                        sent.shader,
                        sent.index,
                        sent.value,
                    )
                })
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            std::iter::empty()
        }
    }

    /// `slot`'s view's `fov-offset` this tick, degrees: `0.0` with none.
    #[must_use]
    pub fn extension_fov_offset(&self, slot: usize) -> f32 {
        #[cfg(feature = "extensions")]
        {
            self.extensions.on.fov.get(slot).copied().unwrap_or(0.0)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            0.0
        }
    }

    /// The race-wide outputs of the modules this tick (`set-sun`, `grade-sky`,
    /// `set-weather`): [`Sky::default`] in a race without a module.
    #[must_use]
    pub fn extension_sky(&self) -> Sky {
        self.extensions.sky()
    }

    /// The modules' numbers for the dev overlay ([`Report`]).
    #[must_use]
    pub fn extension_reports(&self) -> Vec<Report> {
        self.extensions.reports()
    }

    /// Module `index`'s state blob ([`Extensions::state`]).
    #[must_use]
    pub fn extension_state(&self, index: usize) -> Option<&[u8]> {
        self.extensions.state(index)
    }
}

impl crate::Race {
    /// The world-clock reading at which `start.channel` (`oag_ext_abi::channel_key`) last
    /// fired, with `start.value` if it names one (any value if not), the clock the scenery's animations ride: `None` before it has fired.
    #[cfg(feature = "view")]
    #[must_use]
    pub fn channel_started(&self, start: oag_mesh::mesh::Start) -> Option<f32> {
        let tick = self
            .core
            .sim
            .extensions
            .last_fired(start.channel, start.value)?;
        Some(tick as f32 / 60.0 + self.flyby_seconds() + self.world_clock_offset())
    }
}

impl crate::RaceSim {
    /// Whether a simulation module runs in this race (MODDED: no ghost; the input recording is
    /// kept and names the modules, README 4.4. Records do not ask this).
    #[must_use]
    pub fn is_modded(&self) -> bool {
        self.extensions.any()
    }

    /// The simulation modules this race runs, as a replay names them.
    #[must_use]
    pub fn mods_used(&self) -> &[oag_replay::header::ModUse] {
        self.extensions.uses()
    }
}

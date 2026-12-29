//! What a source offers to race on, read from the source.
//!
//! The menus need a list of circuits, and the two obvious ways to get one are
//! both wrong. Hard-coding names would put shipped content in this repository,
//! which [ADR-0006](../../../docs/architecture/adr/0006-no-copyrighted-content.md)
//! forbids. Listing `Data\Environments\*` would list *directories*, and a
//! directory is not a race: `16_Track` and `32_Track` are two entries on the
//! menu and one folder on the disc, the second being the first driven the other
//! way.
//!
//! So the list comes from where the original's own front end gets it:
//! `Data\Plugins\PI001\Definition.xml`, whose `PI_Track` nodes each carry an
//! id, the environment they load and whether they run reversed. The name a
//! player sees is the id looked up in the language's string table, so it is as
//! localised as the rest of the front end and never appears in this repository.
//!
//! ```text
//! <PI_Track name="32_Track">
//!   <Values type="Race" soundregister="2" location="Data\Environments\16_Track"
//!           Reversed="True" availableInZone="true"/>
//! </PI_Track>
//! ```
//!
//! Confidence **88**: the structure is read off the shipped file and every
//! entry on the PSP disc resolves to an environment that exists, but nothing
//! here has been watched running under an emulator, and what `Grid` and
//! `availableInZone` select is not established (`soundregister` is the register
//! the name voice reads, `docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`). See
//! `docs/formats/fexml.md`.
//!
//! # Teams come from the same file, and so does downloadable content
//!
//! `PI_Team` sits beside `PI_Track` in that definition and is read the same
//! way, for the same reason: the roster is data. A [DLC
//! pack](../../../docs/formats/dlc-pack.md) declares its additions as a
//! *fragment of this exact schema*, so mounting one adds nothing to parse -
//! [`teams`] and [`tracks`] run over the pack's manifest unchanged, and
//! [`all_teams`] / [`all_tracks`] concatenate the results.
//!
//! ## An id is not a name
//!
//! `PI_Team name="Mantis"` is an **id**: it is the folder under `Data\Ships\`,
//! it is what a setting stores, and it is not what a player reads. The name on
//! screen comes from the string table, keyed by that id - the disc's own
//! `entries.xml` maps `Mantis` to the name the game shows for it, in every
//! language the release carries. Spelling either one here would put shipped
//! content in this repository; see
//! [ADR-0006](../../../docs/architecture/adr/0006-no-copyrighted-content.md).

use oag_tables::fexml::{Node, parse};

mod model_unlock;
pub mod modes;
pub mod zone;
pub use model_unlock::{MedalCount, ModelUnlock};

/// How many laps the race a player is setting up runs: the mode's own count
/// for the speed class, `None` where no lap ends it. An unresolved class
/// reads as no count rather than a guess.
#[must_use]
pub fn race_laps(mode: oag_race::Mode, class: &str) -> Option<u32> {
    mode.laps_target(oag_race::SpeedClass::census(class)?)
}

/// The lap count a circuit family fixes for a race on it, if `circuit` is in one
/// ([`oag_title::race::CircuitLineage::laps_by_class`]); `None` leaves the engine's count.
#[must_use]
pub fn lineage_laps(
    title: &oag_title::Title,
    circuit: &str,
    mode: oag_race::Mode,
    class: &str,
) -> Option<u32> {
    let laps = title.race.circuit_lineage(circuit)?.laps_by_class?;
    if !matches!(
        mode,
        oag_race::Mode::SingleRace | oag_race::Mode::Tournament | oag_race::Mode::TimeTrial
    ) {
        return None;
    }
    let class = oag_race::SpeedClass::named(class)?;
    let rung = class
        .slot()
        .or((class == oag_race::SpeedClass::SUPER_PHANTOM).then_some(4))?;
    Some(laps[rung])
}

/// The lap count a launch pins: the caller's own [`crate::Options::laps_override`], else
/// [`lineage_laps`] for the circuit it races.
#[must_use]
pub fn launch_laps(
    title: &oag_title::Title,
    circuit: &str,
    options: &crate::Options,
) -> Option<u32> {
    options
        .laps_override
        .or_else(|| lineage_laps(title, circuit, options.mode, &options.class))
}

/// [`race_laps`] for a race on `circuit` of `title`: [`lineage_laps`] where it answers.
#[must_use]
pub fn race_laps_on(
    title: &oag_title::Title,
    circuit: &str,
    mode: oag_race::Mode,
    class: &str,
) -> Option<u32> {
    lineage_laps(title, circuit, mode, class).or_else(|| race_laps(mode, class))
}

#[cfg(feature = "ship-select")]
/// Lays a title's circuits out the way Wipeout HD/Fury's `Track Creation`
/// grid does: every forward circuit in list order, then every reverse one in
/// the same order, and the number of columns that makes (`0` where the two
/// halves are not the same length, which is a plain list).
///
/// A reverse circuit is labelled with its forward twin's name: the original's
/// carousel never spells a direction in the name (`docs/formats/hd-frontend.md`),
/// the direction being the grid's row, and shows a `ReverseIcon` on the model
/// panel.
/// The forward half's order is measured on RPCS3 (Vineta K, Anulpha Pass, Moa
/// Therma, Chenghou Project, Metropia, Sebenco Climb, Ubermall, Sol 2, Talon's
/// Junction, The Amphiseum, Modesto Heights, Tech De Ra, then Vineta K again
/// at twelve presses); the reverse half's is **chosen** to be the same.
#[must_use]
pub fn direction_rows(
    title: &oag_title::Title,
    mode: oag_race::Mode,
    tracks: &[(Track, String)],
) -> (Vec<(Track, String)>, usize) {
    // Outside Zone the carousel shows the ordinary circuits only: the walk
    // that measured it found 24 entries (twelve circuits, two rows), and HD's
    // four Zone-exclusive environments are not among them.
    let zone_only: &[&str] = match title.race.zone {
        oag_title::ZoneCircuit::Separate(list, _) if mode != oag_race::Mode::Zone => list,
        _ => &[],
    };
    let is_zone_only = |track: &Track| {
        let folder = track
            .location
            .rsplit('\\')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        zone_only
            .iter()
            .any(|entry| entry.to_ascii_lowercase().contains(&format!("/{folder}/")))
    };
    let forward: Vec<&(Track, String)> = tracks
        .iter()
        .filter(|(t, _)| !t.reversed && !is_zone_only(t))
        .collect();
    let reverse: Vec<&(Track, String)> = tracks
        .iter()
        .filter(|(t, _)| t.reversed && !is_zone_only(t))
        .collect();
    let mut out: Vec<(Track, String)> = forward.iter().map(|&pair| pair.clone()).collect();
    for (track, label) in reverse.iter().copied() {
        let twin = forward
            .iter()
            .find(|(other, _)| other.location == track.location)
            .map_or_else(|| label.clone(), |(_, name)| name.clone());
        out.push((track.clone(), twin));
    }
    let columns = if reverse.is_empty() || reverse.len() == forward.len() {
        forward.len()
    } else {
        0
    };
    (out, columns)
}

#[cfg(feature = "ship-select")]
/// The sheet name of `track`'s own emblem, for a title whose track screen
/// draws one (`oag_title::FrontEnd::track_select`) and `None` for the rest.
#[must_use]
pub fn track_emblem(title: &oag_title::Title, track: &Track) -> Option<String> {
    title
        .front_end
        .is_some_and(|front_end| front_end.track_select.is_some())
        .then(|| oag_ui_screens::picker::hd::track::emblem_src(&track.location))
}

#[cfg(feature = "ship-select")]
/// The sheet name of `track`'s white icon, the picture its hexagon carries in
/// HD's `Track Creation` grid, on the titles whose track screen has one.
#[must_use]
pub fn track_icon(title: &oag_title::Title, track: &Track) -> Option<String> {
    title
        .front_end
        .is_some_and(|front_end| front_end.track_select.is_some())
        .then(|| oag_ui_screens::picker::hd::track::grid_icon_src(&track.location))
}

/// One thing a player can pick on the Race page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// The plugin's own id, e.g. `32_Track`. This is what a setting stores: it
    /// names the *race*, where a directory names only the geometry.
    pub id: String,
    /// The environment directory, e.g. `Data\Environments\16_Track`.
    pub location: String,
    /// Whether this entry is the circuit run the other way round.
    pub reversed: bool,
    /// Whether a Zone race can be run on this circuit.
    ///
    /// **Read off the entry's own `availableInZone="true"`, and it is a
    /// load-correctness fact rather than a menu one.** On a title whose Zone
    /// circuits are the race ones with a prefixed file
    /// ([`oag_title::ZoneCircuit::Prefixed`]), a circuit without this attribute
    /// carries no `zone_track.vex` at all, so a Zone race on it asks the archive
    /// for a name that hashes to nothing.
    ///
    /// That correlation is measured rather than assumed: all 24 of Pulse's
    /// `PI_Track` entries were probed by name against `pulse-psp-usa.chd` and
    /// the attribute predicts the file **24 times out of 24** - the sixteen that
    /// declare it have their variant, the eight that do not have none.
    /// `crates/raceplay/tests/zone_ground_truth.rs` is that sweep.
    ///
    /// `false` on a title that declares no such attribute anywhere, which is
    /// every title whose Zone circuits are separate - Pure marks its four
    /// `type="Zone"`, HD/Fury marks its own four `zone="true"` on an
    /// otherwise ordinary `type="Race"` entry, and [`tracks_named`] is what
    /// finds either by the name each title already knows its own circuits
    /// by, rather than by which of the two spellings the disc used.
    pub available_in_zone: bool,
    /// The name a `<Unlock Grid="...">` child of this `PI_Track` carries -
    /// `Grid0`, `Grid1`, ... - or `None` for the circuits that author no
    /// `<Unlock>` at all (`16_Track`, `03_Track`, `18_Track` on Pulse).
    ///
    /// A **name**, not an index, exactly as the disc spells it
    /// (`docs/formats/race-setup.md`, "Two unlock axes"). What gates on it is
    /// `crate::unlock`; this only carries what the disc authored.
    pub unlock_grid: Option<String>,
    /// The `soundregister` the entry authors: the value the front end writes
    /// to the sound table's circuit slot when it speaks the circuit's name, and
    /// so which command of `TRTX_NAME` plays (`1` is `TALONS_WHITE`, `2`
    /// `TALONS_BLACK`, in the bank's own order). `None` where the entry has
    /// none, which is every title but Pulse. Measured: all three circuits a
    /// fresh profile lists reached the play call with this value. See
    /// `docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`, "The name voices".
    pub sound_register: Option<u8>,
    /// The `StringTableId` the entry authors: the key its name is filed under
    /// in the string table, where that is not the entry's own id. Omega's ten
    /// circuits of 2048 (`altima`, `arena`, ...) author it (`Track_Altima_0`);
    /// the twenty-eight numbered ones do not, and are named by their id.
    pub string_id: Option<String>,
    /// The pose the entry authors for its circuit model on `Track Creation`: `RotX`, `PosY`
    /// and `PosZ`. `None` where the entry authors none, which is every title but HD.
    pub model_pose: Option<oag_title::CircuitPose>,
    /// The foreign (Unity) track file this entry stands for, or `None` for a
    /// circuit of the source's own. See [`crate::foreign`].
    pub foreign: Option<std::path::PathBuf>,
    /// The `type` the entry authors (`Race`, `Classic`, `Zone`), `None` where it authors none.
    pub kind: Option<String>,
}

impl Track {
    /// The string table key this circuit's name is under: its authored
    /// `StringTableId`, else its own id.
    #[must_use]
    pub fn name_key(&self) -> &str {
        self.string_id.as_deref().unwrap_or(&self.id)
    }

    /// The archive entry name of the `.vex` a *race* loads on this circuit.
    ///
    /// The four-file rule from `docs/formats/track.md`: a circuit ships
    /// `track.vex`, `track_reversed.vex` and the two zone variants, and a
    /// `PI_Track` picks between the first two with `Reversed`.
    ///
    /// **The Zone pair is reached by rewriting this**, not by a second method
    /// here: which rewrite applies is a property of the title rather than of the
    /// circuit, so it lives in [`oag_title::ZoneCircuit::variant_of`] and this
    /// stays the one name a `PI_Track` names by itself.
    #[must_use]
    pub fn entry_name(&self) -> String {
        let file = if self.reversed {
            "track_reversed"
        } else {
            "track"
        };
        format!(r"{}\{file}.vex", self.location)
    }

    /// Whether `entry` addresses [`Self::entry_name`]'s file, whichever spelling it is in: a
    /// title's default circuit need not be written as its plugin definition writes `location`
    /// (`docs/tools/in-game-benchmark.md`, "Reading the screen").
    #[must_use]
    pub fn addresses(&self, entry: &str) -> bool {
        paths_match(&self.entry_name(), entry)
    }
}

/// Reads every raceable `PI_Track` out of a plugin definition, in file order.
///
/// File order on purpose: it is the order the original's own front end would
/// walk, and it puts `16_Track` first, which is the circuit every capture under
/// `data/traces/` was taken on.
///
/// Entries whose `type` is not `Race` are skipped rather than guessed at - what
/// another value means is a per-title question, and [`tracks_of_kind`] is how a
/// caller that knows the answer asks it.
#[must_use]
pub fn tracks(definition_xml: &str) -> Vec<Track> {
    tracks_of_kind(definition_xml, "Race")
}

/// Every `PI_Track` of one `type`, in file order.
///
/// [`tracks`] is this with `"Race"`, which is every circuit both PSP titles let
/// a player race normally. The other values the shipped definitions use are
/// **per-title vocabulary**, which is why this takes the kind rather than
/// offering a variant per name: Pure declares `Zone` (its four Zone-mode
/// circuits) and `Classic` (the Wipeout 1 and 2097 tracks it re-ships), and
/// Pulse declares neither - all 24 of its entries are `Race`, and its Zone
/// circuits are a second file inside those same directories rather than
/// entries of their own.
///
/// So a caller wanting Zone's circuits has to know which title it opened before
/// it knows which question to ask, and [`oag_title::ZoneCircuit`] is what tells
/// it. That dispatch is deliberately **not** wrapped up here: it belongs to the
/// caller that has the title in hand, and a helper doing it would be a title
/// axis living in the engine.
///
/// An entry with no `type` attribute counts as `Race` - no shipped definition
/// omits it, so this is the reading of an absence rather than a rule anything
/// relies on.
#[must_use]
pub fn tracks_of_kind(definition_xml: &str, kind: &str) -> Vec<Track> {
    let root = parse(definition_xml);
    let mut out = Vec::new();
    collect(&root, Some(kind), &mut out);
    out
}

/// Every `PI_Track` in `definition_xml` whose own entry name matches one of
/// `names`, regardless of `type` - kept in `names`' own order rather than file
/// order, since [`oag_title::ZoneCircuit::Separate`] indexes that order with
/// `[0]` for `default_track` and a menu offering the list wants that same
/// circuit shown first.
///
/// **The reason this exists alongside [`tracks_of_kind`]: `type` is not a
/// reliable way to ask "which are this title's Zone circuits".** Pure
/// declares its four `type="Zone"`, which `tracks_of_kind(xml, "Zone")`
/// finds; HD/Fury declares its own four `type="Race"` with a separate
/// `zone="true"` flag - measured against
/// `hdfury-ps3-eu-dec.iso`'s `Data\Plugins\frontend\definition.xml`, all four
/// and only the four pointing at `Zone_1`..`Zone_4`, out of 28 `PI_Track`
/// entries total - so the same kind query answers empty there. Matching by
/// the title's own declared name list (`oag_hd::race::ZONE_TRACKS`) sidesteps
/// the question entirely: it does not care what `type` said, only whether the
/// entry names the circuit the title says is its own.
#[must_use]
pub fn tracks_named(definition_xml: &str, names: &[&str]) -> Vec<Track> {
    let root = parse(definition_xml);
    let mut all = Vec::new();
    collect(&root, None, &mut all);
    names
        .iter()
        .filter_map(|&name| all.iter().find(|track| track.addresses(name)).cloned())
        .collect()
}

fn collect(node: &Node, kind: Option<&str>, out: &mut Vec<Track>) {
    for child in &node.children {
        if child.name == "PI_Track" {
            if let Some(track) = read_track(child, kind) {
                out.push(track);
            }
        } else {
            collect(child, kind, out);
        }
    }
}

/// Whether two entry names address the same archive entry.
///
/// Mirrors [`oag_title::race`]'s own `paths_match`, not shared: `oag-game`
/// does not depend on `oag-title` for this, and this is a small enough fold
/// (leading `/` trimmed, `\` folded to `/`, ASCII-lowercased) that repeating
/// it here costs less than a dependency would.
fn paths_match(a: &str, b: &str) -> bool {
    fn normalise(path: &str) -> String {
        path.trim_start_matches('/')
            .replace('\\', "/")
            .to_ascii_lowercase()
    }
    normalise(a) == normalise(b)
}

/// One team a player can race for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    /// The ship folder, e.g. `Feisar`: the leaf of [`Self::location`].
    ///
    /// What a setting stores, what `--team` accepts, the key the string table's
    /// display name is under, and the component every `Data\Ships\...` path a
    /// race builds is assembled from - **not** the display name itself. See the
    /// module docs.
    ///
    /// **Read off the location rather than the `name` attribute**, which is the
    /// same word on Pulse and on all four packs and is not on Wipeout Pure:
    /// that disc declares `name="AG Systems"` over
    /// `location="Data\Ships\AG_Systems"`, and composing a path from the space
    /// missed both the hull and the handling stats, so a founding team was
    /// dropped from Pure's roster on both pressings. See [`Self::name`].
    pub id: String,
    /// The declared name, where the disc spells it differently from [`Self::id`].
    ///
    /// `None` whenever the two agree, which is every team on every other
    /// source. So this is not "the label": it is the label the *definition*
    /// carries, for when the string table cannot be asked. The table is still
    /// asked first, and this is what stops Pure's menu reading `AG_Systems`
    /// while its string tables go unread.
    pub name: Option<String>,
    /// The ship directory, e.g. `Data\Ships\Feisar`.
    pub location: String,
    /// The string-table id of the team's description, e.g. the `helpText`
    /// attribute. `None` for a team that declares none.
    pub help_text: Option<String>,
    /// The `soundregister` the team authors: the value written to the sound
    /// table's team slot when its name is spoken, so which command of
    /// `TMTX_NAME` plays. `None` where it declares none. Measured on all eight
    /// of a fresh profile's teams; see [`Track::sound_register`].
    pub sound_register: Option<u8>,
    /// The `multiplayer="true"` the entry authors: a team the original's multiplayer pickers and
    /// its attract demo's field draw on. `false` where the entry declares none.
    pub multiplayer: bool,
    /// The alternate paint jobs this team declares, in file order.
    ///
    /// Every `PI_ModelSkin` nested under this team's
    /// `PI_TeamModel name="Normal"`, which on every source measured so far is
    /// exactly two - `Alternative` and `Eliminator`. Empty for a team that
    /// declares none, and for a source whose definition has no
    /// `PI_TeamModel` at all.
    ///
    /// **The hull axis is not here.** `PI_TeamModel`'s own `Concept`/`Zone`
    /// entries name a *file stem* inside the team directory and are
    /// [`oag_title::race::HullVariant`]'s, which needs no per-team data
    /// because every team offers the same two stems. A skin is the other
    /// thing entirely: a texture swap on the same geometry, addressed by a
    /// full path the team declares for itself.
    pub skins: Vec<ModelSkin>,
    /// The four ratings the front end's `Team Selection` bars show, off the
    /// team's own `<FE speed=".." thrust=".." handling=".." shield="..">`
    /// element. `None` for a definition that authors none.
    ///
    /// **This is the table `race-setup.md` recorded as unlocated** - the
    /// per-craft record `TeamSelection_Update` reads through `FUN_08808664`
    /// at `+0xb4..+0xc0` - and it was in the plugin definition all along,
    /// under a child element named for the front end. Assegai's authored
    /// `8/8/9/7`, Qirex's `8/7/8/9`, AG Systems' `7/9/9/8` and Piranha's
    /// `10/6/6/9` are exactly the four bars a PPSSPP capture of the
    /// screen shows (`docs/ui/selection-screens.md`), which is what settles
    /// it as the source rather than a coincidence. Distinct from
    /// `HandlingStats.xml`: these are the *advertised* ratings, not the
    /// physics.
    pub rating: Option<Rating>,
    /// Every `PI_TeamModel` that authors its own `<FE>` ratings, in file
    /// order - Wipeout HD/Fury's shape, where the four front-end ratings sit
    /// on each **model** rather than on the team (`Data\Plugins\Frontend\Definition.xml`
    /// on `DATA00`: Feisar's `normal` authors `7/8/10/8`, its `concept1`
    /// `8/8.5/10/8`). Empty on Pulse and Pure, whose `PI_TeamModel`s author
    /// no `<FE>` and whose ratings are [`Self::rating`]. See [`TeamModel`].
    pub models: Vec<TeamModel>,
    /// The `<Unlock>` rows of every `PI_TeamModel` that names a hull file,
    /// keyed by its `Values location` stem (`extra` for Concept, `zone01` for
    /// Zone). Empty rows for a model that authors none. Not the same list as
    /// [`Self::models`], which holds only HD's `<FE>`-carrying models.
    pub hull_unlocks: Vec<(String, Vec<LoyaltyRow>)>,
    /// Whether a string table keys this team by its `PI_Team` name before its folder
    /// ([`oag_title::Title::pack_string_table`]'s titles). Not authored by the definition: the
    /// loader that knows the title sets it.
    pub key_by_name: bool,
    /// The ids of this team's variants (`oag_title::TeamVariants`) whose files this source
    /// does not ship: plain HD lacks every Fury one. Filled by [`raceable_teams`].
    pub absent_variants: Vec<String>,
    /// The livery this team's craft wears on the shared Zone hull: the
    /// `texturelocation` of its `PI_TeamModel name="zone"` (`zoneship_faisar`).
    /// `None` for a team that authors no such model - 2048's own five.
    pub zone_livery: Option<String>,
    /// The `texturelocation` of the team's `PI_TeamModel name="detonator"`: the livery folder its
    /// craft wears on Detonator's hull.
    pub detonator_livery: Option<String>,
}

/// One `<Unlock Team=".." loyalty=".." Exclusive="..">` row of a craft
/// variant - the only shape a `PI_ModelSkin`/`PI_TeamModel` carries on Pulse.
/// How rows combine is `crate::campaign::unlock::loyalty_unlocked`'s, read off
/// `Definition_IsUnlocked`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoyaltyRow {
    /// The team whose running total is compared, or `any` for "any team's".
    pub team: String,
    /// The total that team needs; `0` for a row naming none.
    pub loyalty: u32,
    /// `Exclusive`: this row alone suffices, rather than being ANDed.
    pub exclusive: bool,
}

/// One `PI_TeamModel` that authors its own front-end ratings - see
/// [`Team::models`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamModel {
    /// The declared name, e.g. `normal`, `concept1`, `chrome_c1`.
    pub name: String,
    /// The `modellocation` directory, e.g. `Data\Ships\Feisar_c1` - the
    /// hull this model races with.
    pub model_location: String,
    /// The four ratings, in **tenths** of the authored `0..=10` scale - HD
    /// authors half points (`thrust="8.5"`), and its `Team Selection` prints
    /// each as three digits (`085`), which is the same number. `None`
    /// unless all four are there.
    pub rating_tenths: Option<Rating>,
    /// The `<FE>` element's `length`, in thousandths (`length="3.8"` is
    /// `3800`): what HD's `Team Selection` fits its craft's depth to
    /// (`oag_title::ShipFit`). `None` where the element authors none.
    pub length_milli: Option<u16>,
    /// Whether the model carries an `<Unlock>` child at all - a model with
    /// none is available from a fresh profile.
    pub has_unlock: bool,
    /// The model's `<Unlock>` rows, in file order: what each asks for. Whether one holds is
    /// `campaign::unlock::model_gate::ModelGate`'s.
    pub unlock: Vec<ModelUnlock>,
    /// The `texturelocation`: the livery folder inside [`Self::model_location`] the hull is
    /// painted from (`livery1`; `SKIN1` is `livery2`). `None` where the model authors none.
    pub texture_location: Option<String>,
    /// The `LiveryNumber` the model's front-end thumbnail is named by:
    /// `<modellocation>\FE\thumb<LiveryNumber>.gtf` exists on the disc for
    /// every model of every team (Feisar's `concept1` is `4`, `Feisar_c1\FE\thumb4.gtf`).
    pub livery_number: Option<u32>,
}

/// The disc's own string id for a team's baseline paint - `Classic` on
/// Pulse's `Team Selection`, resolved through the language table like every
/// other label and falling back to the id itself, which is the English
/// spelling. What the livery row calls the entry that names no
/// [`ModelSkin`].
pub const BASELINE_SKIN: &str = "Classic";

/// A team's four front-end ratings, each `0..=10`. See [`Team::rating`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rating {
    pub speed: u8,
    pub thrust: u8,
    pub handling: u8,
    pub shield: u8,
}

/// One alternate paint job a team declares - a `PI_ModelSkin`.
///
/// **A skin is a texture swap on the same geometry, not a second model**:
/// [`Self::location`] names a `.dat` of four palette-plus-pixels blocks that
/// go over the hull's own `texture1.tga`..`texture4.tga`. See
/// [`oag_texture::ship_skin`] and
/// `docs/ghidra/functions/psp-pulse-usa/ship-skin.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSkin {
    /// The declared name, e.g. `Alternative` or `Eliminator`.
    ///
    /// **Per-title vocabulary, kept as text** for the reason
    /// [`tracks_of_kind`] takes its `kind` as a `&str`: an enum here would
    /// hard-code two shipped names into this repository and would have
    /// nothing to say about a third a pack might declare.
    pub name: String,
    /// The archive entry the skin's bytes are in, e.g.
    /// `Data\Ships\Assegai\ship_alt.dat`.
    ///
    /// **A full path, used verbatim - never composed.** This is the same
    /// `location` attribute whose sibling on `PI_TeamModel` holds a bare file
    /// *stem* (`"ship"`), which is the naming trap `docs/formats/dlc-pack.md`
    /// and `oag_livery`'s module docs both record. Nothing may `format!`
    /// this path out of a team id.
    pub location: String,
    /// The skin's `<Unlock>` rows, in file order. Empty for a skin that
    /// authors none, which is then always offered.
    pub unlock: Vec<LoyaltyRow>,
}

impl Team {
    /// The declared skin of that name, matched case-insensitively.
    ///
    /// Case-insensitive because the name comes from a player - a `--skin`
    /// argument, or a stored setting - and the disc's own spelling
    /// (`Alternative`) is not what anyone types. `None` when the team
    /// declares no such skin, which a caller reports rather than
    /// substituting another team's.
    #[must_use]
    pub fn skin(&self, name: &str) -> Option<&ModelSkin> {
        self.skins
            .iter()
            .find(|skin| skin.name.eq_ignore_ascii_case(name))
    }

    /// The ids a string table may key this team by, in the order to try them: its ship folder
    /// and the `PI_Team` name where the two differ, the name first under
    /// [`Self::key_by_name`] (a Pure pack's `stringtable.xml` keys on the name, `123KlanShip`,
    /// and its circuit `123Klan` shares the folder's spelling;
    /// `docs/formats/pure-campaign.md`, "The packs").
    pub fn string_ids(&self) -> impl Iterator<Item = &str> {
        let folder = self.id.as_str();
        let name = self.name.as_deref();
        let (first, second) = match name {
            Some(name) if self.key_by_name => (name, Some(folder)),
            _ => (folder, name),
        };
        std::iter::once(first).chain(second)
    }

    #[cfg(any(feature = "hud", feature = "endrace-pages"))]
    /// What to show a player for this team.
    ///
    /// **The order is the whole content of this function**, and the middle step
    /// is the one that is easy to get wrong: the string table wins, because
    /// `Mantis` is labelled `Mirage` there and a build that preferred the
    /// definition's own spelling would show the folder name for a pack the
    /// packaging calls something else. [`Self::name`] is only reached for when
    /// the table cannot answer, which on Wipeout Pure is always - its string
    /// tables go unread - and the id is the last resort rather than the first.
    #[must_use]
    pub fn label<'a>(&'a self, strings: &'a oag_ui::language::StringTable) -> &'a str {
        self.string_ids()
            .find_map(|id| strings.get(id))
            .or(self.name.as_deref())
            .unwrap_or(&self.id)
    }
}

/// Reads every raceable `PI_Team` out of a plugin definition, in file order.
///
/// **The `PI_ModelSkin`s under `PI_TeamModel name="Normal"` are collected**
/// into [`Team::skins`], and nothing else about `PI_TeamModel` is: its own
/// `Concept`/`Zone` entries are [`oag_title::race::HullVariant`]'s axis,
/// which needs no per-team data. The `Unlock` pair each skin carries is
/// **deliberately not read** - what `loyalty` accumulates is untraced, so a
/// field holding it would be a number no caller could interpret. See
/// `docs/formats/dlc-pack.md`'s "Entry 0 is a manifest" section for the
/// schema.
#[must_use]
pub fn teams(definition_xml: &str) -> Vec<Team> {
    let root = parse(definition_xml);
    let mut out = Vec::new();
    collect_teams(&root, &mut out);
    out
}

fn collect_teams(node: &Node, out: &mut Vec<Team>) {
    for child in &node.children {
        if child.name == "PI_Team" {
            if let Some(team) = read_team(child) {
                out.push(team);
            }
        } else {
            collect_teams(child, out);
        }
    }
}

fn read_team(node: &Node) -> Option<Team> {
    let declared = node.attr("name")?.to_string();
    let values = node.children_named("Values").next()?;
    if values.attr("type").is_some_and(|kind| kind != "Race") {
        return None;
    }
    let location = values.attr("location")?.to_string();
    // The **folder**, not the declared name. Every path a race builds for a team
    // is `Data\Ships\<folder>\...`, so the folder is the id and the declared
    // name is a label - which is the split `Mantis` already forced, its pack
    // being sold as Mirage. Taking the name would work on all twelve of Pulse's
    // teams and on none of the cases where the two differ.
    let id = location
        .rsplit(['\\', '/'])
        .next()
        .filter(|leaf| !leaf.is_empty())?
        .to_string();
    // Carried only where it says something the id does not. On Pulse and on
    // every pack the two are the same word and this is `None`, which keeps the
    // label lookup below on the string table where it belongs.
    let name = (declared != id).then_some(declared);
    Some(Team {
        id,
        name,
        location,
        help_text: values.attr("helpText").map(str::to_string),
        sound_register: values
            .attr("soundregister")
            .and_then(|v| v.trim().parse().ok()),
        multiplayer: values.attr("multiplayer") == Some("true"),
        skins: read_skins(node),
        rating: read_rating(node),
        models: read_models(node),
        hull_unlocks: read_hull_unlocks(node),
        key_by_name: false,
        absent_variants: Vec::new(),
        zone_livery: read_livery(node, "zone"),
        detonator_livery: read_livery(node, "detonator"),
    })
}

/// [`Team::zone_livery`] and [`Team::detonator_livery`]: the `texturelocation` of the team's
/// `PI_TeamModel` called `model`, matched case-insensitively.
fn read_livery(team: &Node, model: &str) -> Option<String> {
    team.children_named("PI_TeamModel")
        .find(|entry| {
            entry
                .attr("name")
                .is_some_and(|name| name.eq_ignore_ascii_case(model))
        })?
        .value("texturelocation")
        .map(str::to_string)
}

impl Team {
    /// `(team id, livery name)` for this team and each variant of it that races (a Fury `_c1`
    /// craft wears its base team's livery): the rows [`oag_livery::zone_livery::swap`] reads.
    /// Empty for a team with no [`Self::zone_livery`].
    #[must_use]
    pub fn zone_liveries(&self, race: &oag_title::RaceDefaults) -> Vec<(String, String)> {
        self.liveries_of(self.zone_livery.as_deref(), race)
    }

    /// [`Self::zone_liveries`] for the team's `PI_TeamModel name="detonator"`: what a Detonator
    /// race's hull build is given.
    #[must_use]
    pub fn detonator_liveries(&self, race: &oag_title::RaceDefaults) -> Vec<(String, String)> {
        self.liveries_of(self.detonator_livery.as_deref(), race)
    }

    /// The liveries `mode`'s own craft is painted from: the Detonator ones in a Detonator race,
    /// else the Zone ones. The race's hull build and the front end's preview both read this.
    #[must_use]
    pub fn craft_liveries(
        &self,
        race: &oag_title::RaceDefaults,
        mode: oag_race::Mode,
    ) -> Vec<(String, String)> {
        if mode == oag_race::Mode::Detonator {
            self.detonator_liveries(race)
        } else {
            self.zone_liveries(race)
        }
    }

    fn liveries_of(
        &self,
        livery: Option<&str>,
        race: &oag_title::RaceDefaults,
    ) -> Vec<(String, String)> {
        let Some(livery) = livery else {
            return Vec::new();
        };
        let mut out = vec![(self.id.clone(), livery.to_string())];
        if let Some(table) = race.team_variants_for(&self.id) {
            for variant in table.variants {
                out.push((
                    table.join.combine(&self.id, variant.suffix),
                    livery.to_string(),
                ));
            }
        }
        out
    }
}

/// [`Team::zone_liveries`] of every team: what a Zone race's hull build is given.
#[must_use]
pub fn zone_liveries(teams: &[Team], race: &oag_title::RaceDefaults) -> Vec<(String, String)> {
    teams
        .iter()
        .flat_map(|team| team.zone_liveries(race))
        .collect()
}

/// [`Team::detonator_liveries`] of every team: what a Detonator race's hull build is given.
#[must_use]
pub fn detonator_liveries(teams: &[Team], race: &oag_title::RaceDefaults) -> Vec<(String, String)> {
    teams
        .iter()
        .flat_map(|team| team.detonator_liveries(race))
        .collect()
}

/// Every `PI_TeamModel` under `team` that authors an `<FE>` - see
/// [`Team::models`].
fn read_models(team: &Node) -> Vec<TeamModel> {
    team.children_named("PI_TeamModel")
        .filter(|model| model.children_named("FE").next().is_some())
        .filter_map(|model| {
            let fe = model.children_named("FE").next()?;
            let tenths = |attr: &str| {
                let value = fe.attr(attr)?.trim().parse::<f32>().ok()?;
                let scaled = (value * 10.0).round();
                (0.0..=255.0).contains(&scaled).then_some(scaled as u8)
            };
            let rating_tenths = (|| {
                Some(Rating {
                    speed: tenths("speed")?,
                    thrust: tenths("thrust")?,
                    handling: tenths("handling")?,
                    shield: tenths("shield")?,
                })
            })();
            let length_milli = fe.attr("length").and_then(|length| {
                let milli = (length.trim().parse::<f32>().ok()? * 1000.0).round();
                (0.0..=f32::from(u16::MAX))
                    .contains(&milli)
                    .then_some(milli as u16)
            });
            Some(TeamModel {
                name: model.attr("name")?.to_string(),
                model_location: model.value("modellocation")?.to_string(),
                rating_tenths,
                length_milli,
                has_unlock: model.children_named("Unlock").next().is_some(),
                unlock: model_unlock::read(model),
                texture_location: model.value("texturelocation").map(str::to_string),
                livery_number: model
                    .value("LiveryNumber")
                    .and_then(|number| number.trim().parse().ok()),
            })
        })
        .collect()
}

impl Team {
    #[cfg(feature = "ship-select")]
    /// Each of `variant_ids`' own ratings, for a title whose ratings sit on
    /// the model rather than the team ([`Self::models`]): a variant id is a
    /// directory suffix on such a title (`""`, `"_c1"`, `"_n1"` on HD - see
    /// `oag_hd::race::TEAM_VARIANTS`), so its model is the one racing out of
    /// [`Self::location`] joined with that suffix by `join`
    /// ([`oag_title::RaceDefaults::join_for`]: a suffix on HD's directory, a
    /// subdirectory on a numbered craft). Empty when the team has no
    /// per-model ratings at all.
    #[must_use]
    pub fn variant_stats<'a>(
        &self,
        join: oag_title::VariantJoin,
        variant_ids: impl IntoIterator<Item = &'a str>,
    ) -> Vec<Option<oag_ui_screens::picker::hd::Stats>> {
        if self.models.is_empty() {
            return Vec::new();
        }
        variant_ids
            .into_iter()
            .map(|id| {
                let model = self.model_for_variant(join, id)?;
                let rating = model.rating_tenths?;
                Some(oag_ui_screens::picker::hd::Stats {
                    speed: rating.speed,
                    thrust: rating.thrust,
                    handling: rating.handling,
                    shield: rating.shield,
                    length_milli: model.length_milli,
                })
            })
            .collect()
    }

    /// The one livery row of a team its title's variant table does not name:
    /// its own directory, the empty suffix, called what the model that
    /// resolves there is called. `None` when the team authors no per-model
    /// ratings (Pulse's and Pure's teams) or no model sits in its directory.
    ///
    /// Omega's `Tigron` and `Tigron_x` are the two that need it - every one of
    /// their models names one directory, so no `_c1`/`_n1` sibling exists to
    /// table - and without it every row of their honeycomb is a padlock.
    #[must_use]
    pub fn own_directory_variant(&self) -> Option<(String, String)> {
        let model = self.model_for_directory(&self.location)?;
        Some((String::new(), model.name.clone()))
    }

    #[cfg(feature = "ship-select")]
    /// What `Team Selection`'s hex column shows for each of this team's
    /// [`Self::models`], in file order: the model's own thumbnail, and
    /// whether it can be picked right now.
    ///
    /// A row is open when it is the model one of `variant_ids` races as
    /// ([`Self::model_for_variant`], carrying that variant's index) and
    /// padlocked otherwise: the caller passes the ids the profile has opened
    /// (`ship_select::livery_row`), so a model whose `<Unlock>` row does not hold
    /// is a padlock, as the original draws Feisar's on a fresh profile.
    #[must_use]
    pub fn hex_cells<'a>(
        &self,
        join: oag_title::VariantJoin,
        variant_ids: impl IntoIterator<Item = &'a str>,
    ) -> Vec<oag_ui_screens::picker::hd::hex::ModelCell> {
        let offered: Vec<Option<usize>> = variant_ids
            .into_iter()
            .map(|id| {
                let model = self.model_for_variant(join, id)?;
                self.models.iter().position(|candidate| candidate == model)
            })
            .collect();
        self.models
            .iter()
            .enumerate()
            .map(|(row, model)| {
                let variant = offered.iter().position(|offer| *offer == Some(row));
                oag_ui_screens::picker::hd::hex::ModelCell {
                    thumb: model.livery_number.map(|number| {
                        oag_ui_screens::picker::hd::hex::thumb_src(&model.model_location, number)
                    }),
                    open: variant.is_some(),
                    variant,
                }
            })
            .collect()
    }

    /// The model a race directory `directory` (a [`Self::location`] plus a
    /// title's variant suffix, e.g. `Data\Ships\Feisar_c1`) races as in its
    /// own livery, among [`Self::models`]: the one whose `modellocation` names
    /// that directory, case-insensitively, preferring one with no `<Unlock>` -
    /// `Feisar_c1` is both `chrome_c1` (`livery4`, locked) and `concept1`
    /// (`livery1`, open), and the plain `_c1` variant is the second. Of several
    /// with no `<Unlock>` the one named `normal` wins (**chosen**: Omega's
    /// `Tigron_x` names one directory for every model). The other models of a
    /// directory are reached by their livery, [`Self::model_for_variant`].
    /// The model the stored variant id `id` races as: [`oag_title::race::split_livery`]'s suffix
    /// joined to [`Self::location`] by `join`, in its own livery
    /// ([`Self::model_for_directory`]) or, for an id naming one, the model of that directory
    /// whose `texturelocation` is that livery (`"@livery2"` is Feisar's `SKIN1`).
    #[must_use]
    pub fn model_for_variant(&self, join: oag_title::VariantJoin, id: &str) -> Option<&TeamModel> {
        let (suffix, livery) = oag_title::race::split_livery(id);
        let directory = join.combine(&self.location, suffix);
        let Some(livery) = livery else {
            return self.model_for_directory(&directory);
        };
        self.models.iter().find(|model| {
            paths_match(&model.model_location, &directory)
                && model
                    .texture_location
                    .as_deref()
                    .is_some_and(|own| own.eq_ignore_ascii_case(livery))
        })
    }

    /// Every model raced out of one of `suffixes`' directories, in file order, with the variant
    /// id it is raced by: the plain suffix for the directory's own model
    /// ([`Self::model_for_directory`]), the suffix with its `texturelocation`
    /// ([`oag_title::race::livery_variant`]) for a model painted from another livery there. A
    /// model whose livery is its directory's own is that model's duplicate and is left out, as is
    /// one in no directory `suffixes` names (Omega's `vr_hd`).
    #[must_use]
    pub fn model_variants<'a>(
        &self,
        join: oag_title::VariantJoin,
        suffixes: impl IntoIterator<Item = &'a str>,
    ) -> Vec<(String, &TeamModel)> {
        let directories: Vec<(&str, String)> = suffixes
            .into_iter()
            .map(|suffix| (suffix, join.combine(&self.location, suffix)))
            .collect();
        let mut out: Vec<(String, &TeamModel)> = Vec::new();
        for model in &self.models {
            let Some((suffix, directory)) = directories
                .iter()
                .find(|(_, directory)| paths_match(&model.model_location, directory))
            else {
                continue;
            };
            let Some(base) = self.model_for_directory(directory) else {
                continue;
            };
            let id = if std::ptr::eq(base, model) {
                (*suffix).to_string()
            } else {
                match (&model.texture_location, &base.texture_location) {
                    (Some(own), Some(base)) if !own.eq_ignore_ascii_case(base) => {
                        oag_title::race::livery_variant(suffix, Some(own))
                    }
                    _ => continue,
                }
            };
            if !out.iter().any(|(seen, _)| *seen == id) {
                out.push((id, model));
            }
        }
        out
    }

    #[must_use]
    pub fn model_for_directory(&self, directory: &str) -> Option<&TeamModel> {
        // The whole path, not its leaf: a numbered craft's directory is `3` under
        // `Feisar2048` and under `VR_2048` alike.
        let matching = self
            .models
            .iter()
            .filter(|model| paths_match(&model.model_location, directory));
        let first = matching.clone().next();
        let open: Vec<&TeamModel> = matching.filter(|model| !model.has_unlock).collect();
        // Several open models in one directory (Omega's `Tigron_x`, whose models all name it):
        // the one called `normal`, then the first. **Chosen, not measured.**
        open.iter()
            .find(|model| model.name.eq_ignore_ascii_case("normal"))
            .or(open.first())
            .copied()
            .or(first)
    }
}

/// The `<FE>` child's four ratings, or `None` unless all four are there.
fn read_rating(team: &Node) -> Option<Rating> {
    let fe = team.children_named("FE").next()?;
    let number = |attr: &str| fe.attr(attr)?.trim().parse::<u8>().ok();
    Some(Rating {
        speed: number("speed")?,
        thrust: number("thrust")?,
        handling: number("handling")?,
        shield: number("shield")?,
    })
}

/// Every `PI_ModelSkin` nested under this team's `PI_TeamModel name="Normal"`.
///
/// **Only under `Normal`.** `dlc-pack.md` measured the shape across all eight
/// disc teams and a pack manifest: `Normal` is the one variant with skins, and
/// `Concept`/`Zone` are each a single unlockable model carrying their `Unlock`
/// directly. A skin found under either of those would be a shape nothing has
/// seen, and collecting it here would quietly widen a measured schema.
fn read_skins(team: &Node) -> Vec<ModelSkin> {
    team.children_named("PI_TeamModel")
        .filter(|model| model.attr("name") == Some("Normal"))
        .flat_map(|model| model.children_named("PI_ModelSkin"))
        .filter_map(|skin| {
            Some(ModelSkin {
                name: skin.attr("name")?.to_string(),
                location: skin
                    .children_named("Values")
                    .next()?
                    .attr("location")?
                    .to_string(),
                unlock: read_unlock_rows(skin),
            })
        })
        .collect()
}

/// The `<Unlock>` children of `node` as [`LoyaltyRow`]s, in file order.
fn read_unlock_rows(node: &Node) -> Vec<LoyaltyRow> {
    node.children_named("Unlock")
        .map(|row| LoyaltyRow {
            team: row.attr("Team").unwrap_or_default().to_string(),
            loyalty: row
                .attr("loyalty")
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(0),
            exclusive: row
                .attr("Exclusive")
                .is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1"),
        })
        .collect()
}

/// Every `PI_TeamModel`'s hull-file stem with its unlock rows.
fn read_hull_unlocks(team: &Node) -> Vec<(String, Vec<LoyaltyRow>)> {
    team.children_named("PI_TeamModel")
        .filter_map(|model| {
            let stem = model.children_named("Values").next()?.attr("location")?;
            Some((stem.to_string(), read_unlock_rows(model)))
        })
        .collect()
}

/// Every team across `documents`, the first spelling of an id winning.
///
/// Pass the source's own `Definition.xml` first and each mounted pack's
/// manifest after it, which is the order
/// [`oag_pulse::open_with_packs`] mounts them in. First-wins
/// then means the same thing here as it does there: the disc is authoritative
/// and a pack can only add.
#[must_use]
pub fn all_teams(documents: &[String]) -> Vec<Team> {
    let mut out: Vec<Team> = Vec::new();
    for document in documents {
        for team in teams(document) {
            if !out.iter().any(|seen| seen.id == team.id) {
                out.push(team);
            }
        }
    }
    out
}

/// The teams of `declared` a race on `archives` can fly: both files a race reads for a team
/// (its hull and its `handlingstats.xml`) are on the source. Declared and raceable differ when
/// a pack is only half mounted, and a title's own roster can be declared by a bare id that
/// names no craft (2048's, Omega's guest roster), which this resolves to the id a race takes.
///
/// Both names are composed by the same functions `race::load` will call, so the filter cannot
/// disagree with the loader about how a path is spelled. The menu and the server's extractor
/// both ask it, so "offered" is one set.
#[must_use]
pub fn raceable_teams(
    archives: &oag_assets::Archives,
    race: &oag_title::RaceDefaults,
    declared: Vec<Team>,
) -> Vec<Team> {
    // **Wipeout 2048's own roster is two levels deep**: `feisar2048` is a
    // `PI_Team`, and its hull and `handlingstats.xml` are under
    // `feisar2048\1`..`\4`, one numbered craft each. The title's own
    // default team (`oag_2048::race::DEFAULT_TEAM`, `feisar2048\3`) names
    // which slot a race flies, so a team that is not raceable by its bare id
    // is tried at that slot and, if it is there, offered under it - the same
    // stand-in `session::placeholder::raceable_teams` makes, for the same
    // reason: the original's craft picker is unread, so every team flies one
    // fixed craft until it is. No slot on a title whose default team carries
    // none, which is every other title, where this is a no-op.
    let craft_slot = race.team.rsplit_once('\\').map(|(_, slot)| slot);
    let dirs = (race.ship_dir, race.handling_dir);
    let mut teams: Vec<Team> = Vec::new();
    for mut team in declared {
        if raceable(archives, dirs, &team.id) {
            teams.push(team);
            continue;
        }
        if let Some(slot) = craft_slot {
            let slotted = format!("{}\\{slot}", team.id);
            if raceable(archives, dirs, &slotted) {
                team.name = team.name.or_else(|| Some(plain_name(&team.id)));
                team.id = slotted;
                teams.push(team);
                continue;
            }
        }
        // A guest roster this title offers as teams of its own (Omega's 2048-era
        // five): the bare id names no craft, so the team is raceable when every
        // craft it offers is, each in the directories its roster names. Offered
        // under the bare id - the variant row and `combine_variant` choose the craft.
        if let Some(guest) = race.guest_roster.filter(|guest| {
            guest.offer == oag_title::GuestOffer::Always || !archives.add_ons.is_empty()
        }) && guest.variants.teams.contains(&team.id.as_str())
            && guest.variants.variants.iter().all(|variant| {
                let craft = guest.variants.join.combine(&team.id, variant.suffix);
                raceable(
                    archives,
                    (race.ships_for(&craft).dir, race.handling_dir_for(&craft)),
                    &craft,
                )
            })
        {
            teams.push(team);
        }
    }
    tell_years_apart(&mut teams);
    for team in &mut teams {
        team.absent_variants = absent_variants(archives, race, &team.id);
    }
    teams
}

/// Puts the year back on a name another team here carries too: with a pack mounted, 2048's own
/// `Qirex` stands beside HD's.
fn tell_years_apart(teams: &mut [Team]) {
    let shown: Vec<String> = teams
        .iter()
        .map(|team| team.name.as_ref().unwrap_or(&team.id).to_lowercase())
        .collect();
    for (at, team) in teams.iter_mut().enumerate() {
        let folder = team.id.split('\\').next().unwrap_or_default();
        let year = &folder[folder.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
        let shared = shown.iter().filter(|name| **name == shown[at]).count() > 1;
        if shared && !year.is_empty() && year.len() < folder.len() {
            team.name = Some(format!("{} {year}", plain_name(folder)));
        }
    }
}

/// A team's folder as a name to show, for a source whose string table has none: 2048's
/// `AG_Systems2048` is `AG Systems`.
fn plain_name(folder: &str) -> String {
    folder
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .replace('_', " ")
}

/// The ids of `team`'s variants this source lacks the hull or the handling file of. A team
/// offered under a craft slot (2048's `feisar2048\3`) is asked by its bare name.
fn absent_variants(
    archives: &oag_assets::Archives,
    race: &oag_title::RaceDefaults,
    team: &str,
) -> Vec<String> {
    let bare = team.split('\\').next().unwrap_or(team);
    let Some(table) = race.team_variants_for(bare) else {
        return Vec::new();
    };
    table
        .variants
        .iter()
        .map(|variant| table.join.combine(bare, variant.suffix))
        .filter(|id| {
            !raceable(
                archives,
                (race.ships_for(id).dir, race.handling_dir_for(id)),
                id,
            )
        })
        .collect()
}

/// Whether both files a race reads for a team are on this source.
///
fn raceable(
    archives: &oag_assets::Archives,
    (ship_dir, handling_dir): (&str, &str),
    id: &str,
) -> bool {
    archives
        // The ordinary hull, spelled directly rather than through the mode-aware
        // `race::ship_entry_name`: this asks whether a team is *raceable*, which is a question
        // about the normal hull and never about the Zone one.
        .locate(&oag_title::race::entry_name_in(
            ship_dir,
            id,
            oag_pulse::race::ships::HULL,
        ))
        .is_some()
        && archives
            .locate(&oag_tables::handling::entry_name_in(handling_dir, id))
            .is_some()
}

/// The plugin definition documents `names` name, read out of `archives`, then every mounted
/// pack's manifest: the one list [`all_teams`] and [`all_tracks`] read, first spelling winning.
///
/// A name that will not read is dropped, so a source whose definition is unreadable offers
/// nothing rather than failing.
pub fn documents(archives: &mut oag_assets::Archives, names: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if seen.iter().any(|read| read.eq_ignore_ascii_case(name)) {
            continue;
        }
        seen.push(name);
        if let Ok(blob) = archives.read_name(name) {
            out.push(if oag_tables::fexml::is_fexml(&blob) {
                oag_tables::fexml::expand(&blob).unwrap_or_default()
            } else {
                String::from_utf8(blob)
                    .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect())
            });
        }
    }
    out.extend(archives.manifests.iter().cloned());
    out
}

/// Every race across `documents`, the first spelling of an id winning.
///
/// The counterpart of [`all_teams`], with one caveat that matters for a partial
/// pack set: a `PI_Track` is only a *declaration*, and a player who owns one
/// pack of a set can hold a declaration for a circuit whose geometry is in a
/// pack they do not have. Callers filter on
/// [`oag_assets::Archives::locate`] of [`Track::entry_name`] for that
/// reason - the check belongs where the archives are, not here.
///
/// [`all_tracks_of_kind`] with `"Race"`.
#[must_use]
pub fn all_tracks(documents: &[String]) -> Vec<Track> {
    all_tracks_of_kind(documents, "Race")
}

/// [`all_tracks_of_kind`] for each of `kinds` in turn, the first spelling of an id winning: the
/// race page's list ([`oag_title::RaceDefaults::circuit_kinds`]).
#[must_use]
pub fn all_tracks_of_kinds(documents: &[String], kinds: &[&str]) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    for kind in kinds {
        for track in all_tracks_of_kind(documents, kind) {
            if !out.iter().any(|seen| seen.id == track.id) {
                out.push(track);
            }
        }
    }
    out
}

/// Every circuit of one `type` across `documents`, the first spelling of an id
/// winning.
///
/// [`all_tracks`] is this with `"Race"`. A caller that knows its title's Zone
/// circuits are declared apart from the race ones -
/// [`oag_title::ZoneCircuit::Separate`] - asks for `"Zone"` instead, the same
/// dispatch [`oag_title::ZoneCircuit::menu_tracks`] makes on the caller's
/// behalf.
#[must_use]
pub fn all_tracks_of_kind(documents: &[String], kind: &str) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    for document in documents {
        for track in tracks_of_kind(document, kind) {
            if !out.iter().any(|seen| seen.id == track.id) {
                out.push(track);
            }
        }
    }
    out
}

/// Every circuit of every `type` across `documents`, the first spelling of an id winning:
/// what a mod campaign naming another disc's circuit by id may mean (Pure keeps its
/// `Classic` and `Zone` circuits apart from its `Race` ones).
#[must_use]
pub fn every_track(documents: &[String]) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    for document in documents {
        let mut found = Vec::new();
        collect(&parse(document), None, &mut found);
        for track in found {
            if !out.iter().any(|seen| seen.id == track.id) {
                out.push(track);
            }
        }
    }
    out
}

/// The circuit entry a race opens when the caller names none: `default` (the
/// title's own, `oag_title::race::RaceDefaults::track`) when `shipped` has it,
/// else the first of `tracks` that `shipped` has, in the order the title's
/// definition lists them. `None` when the source ships no circuit at all.
///
/// A source can ship fewer circuits than its title declares: the 2048 demo holds
/// `tower` alone, and the title's default is `altima`.
/// `shipped` is "does this source's archive set hold this entry", asked of
/// [`oag_assets::Archives::locate`] by the caller.
#[must_use]
pub fn circuit_to_open(
    default: &str,
    tracks: &[Track],
    shipped: impl Fn(&str) -> bool,
) -> Option<String> {
    if shipped(default) {
        return Some(default.to_string());
    }
    tracks
        .iter()
        .map(Track::entry_name)
        .find(|entry| shipped(entry))
}

/// [`tracks_named`] across `documents`, the first spelling of an id winning -
/// on the same partial-pack-set terms as [`all_tracks`].
#[must_use]
pub fn all_tracks_named(documents: &[String], names: &[&str]) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    for document in documents {
        for track in tracks_named(document, names) {
            if !out.iter().any(|seen| seen.id == track.id) {
                out.push(track);
            }
        }
    }
    out
}

fn read_track(node: &Node, wanted: Option<&str>) -> Option<Track> {
    let id = node.attr("name")?.to_string();
    let values = node.children_named("Values").next()?;
    if let Some(wanted) = wanted
        && values.attr("type").unwrap_or("Race") != wanted
    {
        return None;
    }
    Some(Track {
        id,
        location: values.attr("location")?.to_string(),
        // The shipped file spells it `Reversed="True"`, capitalised, which is
        // why this goes through `flag` rather than comparing to "true".
        reversed: values.flag("Reversed").unwrap_or(false),
        // Lowercase `true` here, where `Reversed` is capitalised - the disc is
        // inconsistent about it and `flag` accepts either, which is the whole
        // reason it exists.
        available_in_zone: values.flag("availableInZone").unwrap_or(false),
        unlock_grid: node
            .children_named("Unlock")
            .find_map(|unlock| unlock.attr("Grid"))
            .map(str::to_string),
        sound_register: values
            .attr("soundregister")
            .and_then(|v| v.trim().parse().ok()),
        string_id: values.attr("StringTableId").map(str::to_string),
        model_pose: read_model_pose(values),
        foreign: None,
        kind: values.attr("type").map(str::to_string),
    })
}

/// `RotX`, `PosY` and `PosZ`, all three finite, off a `PI_Track`'s `Values`.
fn read_model_pose(values: &Node) -> Option<oag_title::CircuitPose> {
    let number = |name: &str| {
        values
            .attr(name)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
    };
    Some(oag_title::CircuitPose {
        rot_x: number("RotX")?,
        pos_y: number("PosY")?,
        pos_z: number("PosZ")?,
    })
}

#[cfg(feature = "hud")]
/// The `FE_REVERSE` key: the front end's own word for a circuit driven the
/// other way.
///
/// A key rather than a word, so what is appended below is the disc's own text
/// in the player's own language - `REVERSE` in english, `RÜCKWÄRTS` in german.
/// Present in all five of Wipeout HD's copies of the string table.
const REVERSE_KEY: &str = "FE_REVERSE";

#[cfg(feature = "hud")]
/// What the RACE page shows for one circuit.
///
/// The name out of [`oag_ui::language::CircuitNames`], falling back to the
/// string table and then to the id - so a circuit whose name nothing on the
/// source resolves shows the id, which is a visible absence rather than a blank
/// row.
///
/// # The one thing this composes, and why it is not an invention
///
/// **Wipeout HD names a circuit and its reverse identically.** `01_Track` and
/// `09_Track` are Vineta K forward and backward, and the copy of the string
/// table that pairs with HD's circuit list reads `VINETA K` for both - eight
/// such pairs among the numbered circuits and four more among the Fury ones.
/// The older copies carried a suffix (`13_TRACK_OLD` is `VINETA K REVERSE`) and
/// the newer numbering dropped it, which is the renumbering saying so in the
/// data: the original draws the direction beside the name rather than inside
/// it, and ships [`REVERSE_KEY`] to draw it with.
///
/// This build's RACE page has one column, so twelve pairs of identical rows
/// would be a menu a player cannot use. So where a reversed circuit resolves to
/// **the same name as the circuit it shares an environment with**, that key's
/// own string is appended. Where the names already differ - which is every
/// circuit on both PSP titles, whose tables name `32_Track` separately from
/// `16_Track` - nothing is appended and this is the name unchanged.
///
/// Two of the disc's own strings joined by this build, then, rather than a word
/// this build made up, and only where the data itself is ambiguous. See
/// `docs/formats/hd-frontend.md`.
#[must_use]
pub fn label(
    track: &Track,
    names: &oag_ui::language::CircuitNames,
    strings: &oag_ui::language::StringTable,
    every: &[Track],
) -> String {
    let name = names
        .get(&track.id)
        .unwrap_or_else(|| strings.get_or_id(&track.id));

    if !track.reversed || !shares_a_name_with_its_forward_twin(track, name, names, strings, every) {
        return name.to_string();
    }
    match strings.get(REVERSE_KEY) {
        Some(reverse) => format!("{name} {reverse}"),
        None => name.to_string(),
    }
}

#[cfg(feature = "hud")]
/// Whether the circuit this one reverses is named the same thing.
fn shares_a_name_with_its_forward_twin(
    track: &Track,
    name: &str,
    names: &oag_ui::language::CircuitNames,
    strings: &oag_ui::language::StringTable,
    every: &[Track],
) -> bool {
    every
        .iter()
        .filter(|other| !other.reversed && other.location == track.location)
        .any(|other| {
            names
                .get(&other.id)
                .unwrap_or_else(|| strings.get_or_id(&other.id))
                == name
        })
}

#[cfg(test)]
mod tests;

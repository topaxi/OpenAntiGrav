//! The race box's selection screens, over the menu stage: the picker model,
//! the disc's layout for it, and the preview mesh for whatever is selected.
//!
//! Held by a screen entry on the activity stack
//! ([`crate::app::screen_stage::Screen::Picker`], ADR-0104), pushed over the menus:
//! while one is open the menu behind it is a picture, and popping it lands back on the
//! page it opened from with nothing rebuilt. See `oag_ui_screens::picker` for the model and
//! `crate::app::session::picker` for the flow that opens and closes one.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::preview::Preview;
use anyhow::{Context, Result};
use log::{debug, warn};
use oag_hud::sprite::Sheet;
use oag_mesh::orbit::Orbit;
use oag_mesh_render::mesh_render::Anisotropy;
use oag_ui::frontend::{Draw, Placed};
use oag_ui_screens::picker::slideshow::Slideshow;
use oag_ui_screens::picker::{self, Picker};

use crate::app::gpu::Gpu;

mod craft;
mod fly_by;
mod read;
mod skins;
pub(crate) use skins::Offer;
mod stereo;

pub(crate) use read::{Builder, Opening, OpeningRead, SharedPipelines};
use read::{Pending, Read, ReadFacts, ReadJob, ShowRead};

/// The longest the frame that opens a screen waits for its first read, half a 60 Hz frame:
/// past it the picture arrives late. Chosen.
const OPENING_WAIT: Duration = Duration::from_millis(8);

/// How many ticks the old picture stays up under a new craft or own circuit while its own is
/// read, so a read of a few milliseconds swaps without a blink. Chosen.
const STALE_TICKS: u32 = 3;

/// [`STALE_TICKS`] on a screen that draws stills and stat bars ([`read::paints_stills`]), where
/// hiding the last picture blanks the bars too: 0.2 s, so a phone or a slow disc does not blink
/// them at every team step.
const STILLS_STALE_TICKS: u32 = 12;

/// Whether a picture `stale` ticks behind the cursor has had its time on screen.
fn past_hold(stale: u32, stills: bool) -> bool {
    stale
        > if stills {
            STILLS_STALE_TICKS
        } else {
            STALE_TICKS
        }
}

/// Where an entry's preview mesh is on the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PreviewSource {
    /// The circuit's outline preview: `<location>\FE\forward.vex` /
    /// `\reverse.vex`, which is what `Track Creation`'s info panel shows.
    /// **Pulse only** - Pure's `Track Selection` draws a pre-rendered
    /// sprite, not a mesh, and has no entry here (see
    /// [`Self::entry_name`]). In the same folder, `screen.xml` names the
    /// stills that fill Pulse's hexagonal window. `zone` picks the Zone
    /// chain of stills, the way the original does for a Zone run. See
    /// `docs/formats/race-setup.md`.
    Track {
        location: String,
        reversed: bool,
        zone: bool,
    },
    /// An own circuit (`crate::own_circuits`): the outline is built from its spline, the stills
    /// are its pictures, and the screen's layout and camera are `donor`'s.
    TrackFile {
        file: std::path::PathBuf,
        donor: String,
        pictures: Vec<std::path::PathBuf>,
        zone: bool,
    },
    /// An own circuit that will not read: nothing is drawn for it.
    Nothing,
    /// The team's front-end hull, and the skins it declares as `(name,
    /// archive entry)` - the paint the livery row cycles. The hull is
    /// `<location>\ship_FE.vex`. **Pulse only**, for the same reason the
    /// track preview is - see [`Self::entry_name`].
    Ship {
        location: String,
        skins: Vec<(String, String)>,
        /// How a variant's suffix joins the team's directory, where the team
        /// has a variant table - the preview follows the selected variant.
        join: Option<oag_title::VariantJoin>,
        /// The craft file this entry previews instead of the title's own, where the race
        /// flies another hull (`oag_raceplay::ship_select::hull::own_hull_file`).
        hull_file: Option<String>,
        /// The whole entry and the mode, for a mode's own craft kept outside the team's
        /// directory (`oag_raceplay::ship_select::hull::own_craft_entry`), which beats the two above.
        own_entry: Option<(String, oag_race::Mode)>,
        /// The race hull this front-end hull's flaps are seated from
        /// (`oag_raceplay::ship_select::hull::race_hull_entry`); `None` where the title draws the race hull.
        race_hull: Option<oag_raceplay::ship_select::hull::RaceHull>,
        /// Each variant id the row offers that paints the hull from another livery folder, with
        /// its folders (`crate::preview::variant::livery_folders`).
        liveries: Vec<(String, crate::preview::variant::Folders)>,
        /// The team's livery on a mode's shared hull, whatever the variant row holds
        /// (`crate::preview::variant::own_craft_folders`).
        own_livery: Option<crate::preview::variant::Folders>,
    },
}

impl PreviewSource {
    /// Whether the last picture goes while this one is read. A disc circuit's stays until the
    /// next lands; an own circuit's file can take far longer to read.
    fn hides_the_last(&self) -> bool {
        match self {
            Self::Track { .. } => false,
            Self::TrackFile { .. } | Self::Nothing | Self::Ship { .. } => true,
        }
    }

    /// The archive entry this preview's mesh is in.
    ///
    /// **Pulse's names, and only Pulse's.** Pure's `Track Selection` and
    /// `Team Selection` do not render a mesh at all: every preview on both
    /// screens is a pre-rendered 256x128 sprite shipped in `FEData.wad`, and
    /// a PPSSPP texture dump matches the pixels the screens draw to those
    /// entries at RMSE 0 - see `docs/formats/race-setup.md`. Pure therefore
    /// has no name to fall through to here, and its pickers draw no preview
    /// until the sprite path exists; [`PickerStage::load_preview`] says so
    /// rather than substituting a mesh, per this project's rule for an asset
    /// that will not resolve.
    ///
    /// This used to return two candidates, Pulse's then Pure's
    /// (`<location>\Ship.vex`, `<location>\track.vex`), on the reading that
    /// Pure drew a real per-entity 3D preview. That reading was wrong, and
    /// the files it named were the in-race hull and the full 4 MB racing
    /// circuit - a stand-in that looked legible, which is exactly how a
    /// wrong picture survives review.
    ///
    /// `None` for a circuit its title draws no model for - see
    /// [`oag_raceplay::ship_select::show::track_entry`].
    fn entry_name(
        &self,
        ship_hull: Option<&str>,
        front_end: Option<&oag_title::FrontEnd>,
    ) -> Option<String> {
        match self {
            Self::Track {
                location, reversed, ..
            } => oag_raceplay::ship_select::show::track_entry(front_end?, location, *reversed),
            Self::TrackFile { donor, .. } => {
                oag_raceplay::ship_select::show::track_entry(front_end?, donor, false)
            }
            Self::Nothing => None,
            Self::Ship {
                own_entry: Some((entry, _)),
                ..
            } => Some(entry.clone()),
            Self::Ship {
                location,
                hull_file,
                ..
            } => Some(format!(
                r"{location}\{}",
                hull_file.as_deref().or(ship_hull).unwrap_or("ship_FE.vex")
            )),
        }
    }
}

/// What a title's front end says about how its selection screens preview an
/// entry - the two facts [`PickerStage`] cannot read off the entry itself.
#[derive(Debug, Clone, Default)]
pub(crate) struct Previews {
    /// Whether this title previews with a mesh at all - see
    /// [`oag_title::FrontEnd::preview_meshes`]. `false` on Pure, whose two
    /// screens preview with stills alone; no mesh is loaded and none is
    /// logged as missing, because none is.
    pub(crate) meshes: bool,
    /// The craft file a title with no `ship_FE.vex` draws instead - see
    /// [`oag_title::FrontEnd::ship_preview_hull`]. Ship screens only: a
    /// circuit still needs [`Self::meshes`].
    pub(crate) ship_hull: Option<&'static str>,
    /// The title's front end, for the per-circuit model table - see
    /// [`oag_title::FrontEnd::circuit_models`].
    pub(crate) front_end: Option<&'static oag_title::FrontEnd>,
    /// The title, for the light its front end's models are drawn in - see
    /// [`crate::preview::model_light`].
    pub(crate) title: Option<&'static oag_title::Title>,
    /// Whether the served front end is the Fury style, which picks that light's file.
    pub(crate) fury: bool,
    /// Whether the menus' backdrop takes a page's models into its scene (the Fury style's
    /// bloom chain): the craft is drawn there, as the original draws it, and not over the page
    /// (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The craft is in the
    /// scene the ladder reads").
    pub(crate) fury_scene: bool,
    /// The front end's own `FEGlobals` table. A per-entity `screen.xml`
    /// declares no globals and still names them for its stills' colour, so
    /// without this Pure's stills tint white - invisible on its white front
    /// end. See [`oag_ui_screens::picker::slideshow::Slideshow::read`].
    pub(crate) globals: Vec<(String, String)>,
    /// The title's own string table, for the panel's `idstring` labels - see
    /// [`oag_ui_screens::picker::slideshow::Slideshow::read`].
    pub(crate) strings: oag_ui::language::StringTable,
}

/// Which axis the ship picker's livery row moves - see
/// `session::picker::open_ship_picker`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiveryAxis {
    /// The team's own `PI_ModelSkin`s: `race.skin`, the original's row.
    Skin,
    /// The title's variant table: `race.variant`, the RACE page's row.
    Variant,
}

/// One opened source the menus' screens share - see `session::menu_source`.
pub(crate) type SharedArchives = Arc<Mutex<oag_assets::Archives>>;

/// Lap lengths measured off the disc on a worker, by track id, filling in as
/// each circuit is read. See [`PickerStage::refresh_info`].
pub(crate) type Distances = Arc<Mutex<HashMap<String, f32>>>;

/// One open selection screen.
pub(crate) struct PickerStage {
    pub(crate) model: Picker,
    pub(crate) layout: picker::Layout,
    pub(crate) livery_axis: LiveryAxis,
    /// Parallel to the model's entries: where each one's preview comes from.
    sources: Vec<PreviewSource>,
    /// The archives the previews are read out of: the menus' own, opened on a worker while
    /// they were up (`session::menu_source`), so neither this screen's opening nor a
    /// selection change opens the disc.
    archives: SharedArchives,
    /// The selected entry's preview, or `None` when its mesh did not load -
    /// which draws nothing there and says so in the log, per this project's
    /// rule for an asset that will not play.
    pub(crate) preview: Option<Preview>,
    /// Which entry and livery `preview` was built for, so a tick that
    /// changed nothing rebuilds nothing.
    built_for: Option<(usize, Option<String>)>,
    /// The latest entry and livery asked for; `built_for` catches up when the read lands.
    requested: Option<(usize, Option<String>)>,
    /// The worker reading `requested` (or the request before it) off the disc.
    pending: Option<Pending>,
    /// The entry [`Self::pending`] is painting a player's look for.
    painting: Option<usize>,
    /// The stills on screen are the disc's and the player's look is to be drawn into them.
    owes_paint: bool,
    /// A read started before this screen opened, for its first request to adopt.
    opening: Option<OpeningRead>,
    /// Whether the first request has been made, which is the one a frame may wait for.
    asked: bool,
    /// Ticks since `requested` was last what `built_for` is.
    stale: u32,
    /// The craft on screen is out of date though its selection is not: a player's skin file
    /// changed ([`skins`]).
    reread: bool,
    /// How often a read of the same entry and livery replaced the craft on screen.
    pub(crate) repaints: u32,
    /// The skin folder's watch, on a Ship Select that offers the player's own skins.
    skins: skins::Watch,
    /// The worker's measurements, on a track picker; `None` on a ship one.
    pub(crate) distances: Option<Distances>,
    anisotropy: Anisotropy,
    /// What this title's front end says about previews - see [`Previews`].
    previews: Previews,
    /// The selected entry's slideshow, when its own `screen.xml` authors
    /// one; see [`oag_raceplay::ship_select::show::slideshow`]. A circuit's is the picture
    /// behind Pulse's hexagonal window and the whole of Pure's track
    /// preview; a craft's is Pure's craft preview and empty on every other
    /// title. `None` when the file is missing or names no chain, which draws
    /// nothing and says so in the log.
    slideshow: Option<Slideshow>,
    /// The front end's own sheet, as the menus were built with it.
    base: Arc<Sheet>,
    /// [`Self::base`] extended with the selected circuit's stills - what the
    /// renderer has to be drawing from for [`Self::slideshow_draws`] to show
    /// anything - and whether the renderer has been handed it yet.
    sheet: Option<Sheet>,
    sheet_uploaded: bool,
    /// The race's lap count on each circuit, in entry order, for HD's `RACE
    /// DISTANCE` row - the length times this. Set by the caller after
    /// [`Self::new`]; `None` when the race has no lap target, which is the
    /// row's `Infinity` glyph.
    pub(crate) laps: Vec<Option<u32>>,
    /// `(seat, seated)` when this is one seat's Ship Select on a split-screen
    /// race box, which reads that seat's device alone - see
    /// `crate::app::session::picker`'s `seat` module. `None` is every ordinary screen.
    pub(crate) seat: Option<(usize, usize)>,
    /// The title's depth fit and the player's own control of the craft as they play across
    /// frames, where the title has either: ticked every frame with whatever model is selected,
    /// so a step carries the last model's depth into the next - see
    /// [`crate::preview::ship_model::ShipPlayer`].
    ship_player: Option<crate::preview::ship_model::ShipPlayer>,
    /// What the devices said this tick about the craft, spent by the next [`Self::tick_craft`].
    craft_input: crate::preview::ship_model::control::CraftInput,
    /// A pointer press that began on the craft's frame is still down.
    craft_grab: bool,
    /// The circuit model's turntable on a title whose update is read, stepped every frame
    /// whichever circuit is selected - see [`crate::preview::track_model::Turntable`].
    turntable: crate::preview::track_model::Turntable,
    /// The poses the step before left, for a draw between two steps - see [`craft::StepBlend`].
    blend: craft::StepBlend,
    /// HD's fly-by clip for the selected circuit - see [`fly_by`].
    fly_by: Option<fly_by::FlyBy>,
    /// The stereo eye the craft is drawn for - see [`stereo`].
    eye: Option<oag_mesh::stereo::Eye>,
}

impl PickerStage {
    #[expect(
        clippy::too_many_arguments,
        reason = "one call site, and each is a separate fact of the screen: the \
                  model, its layout, its axis, its sources, the disc, the worker, \
                  the filter, the sheet, the title's own preview rules and the read \
                  already under way"
    )]
    pub(crate) fn new(
        model: Picker,
        layout: picker::Layout,
        livery_axis: LiveryAxis,
        sources: Vec<PreviewSource>,
        archives: SharedArchives,
        distances: Option<Distances>,
        anisotropy: Anisotropy,
        base: Arc<Sheet>,
        previews: Previews,
        opening: Option<OpeningRead>,
    ) -> Self {
        let mut model = model;
        model.fit(&layout);
        Self {
            model,
            layout,
            livery_axis,
            sources,
            archives,
            preview: None,
            built_for: None,
            requested: None,
            pending: None,
            painting: None,
            owes_paint: false,
            opening,
            asked: false,
            stale: 0,
            reread: false,
            repaints: 0,
            skins: skins::Watch::default(),
            distances,
            anisotropy,
            previews,
            slideshow: None,
            base,
            sheet: None,
            sheet_uploaded: false,
            laps: Vec::new(),
            seat: None,
            ship_player: None,
            craft_input: crate::preview::ship_model::control::CraftInput::default(),
            craft_grab: false,
            turntable: crate::preview::track_model::Turntable::default(),
            blend: craft::StepBlend::default(),
            fly_by: None,
            eye: None,
        }
    }

    /// The sheet the renderer should draw this screen from, the first time
    /// it changes: the front end's own plus the selected circuit's stills.
    /// `None` once handed over, and on a screen with no stills of its own.
    pub(crate) fn take_sheet(&mut self) -> Option<&Sheet> {
        if self.sheet_uploaded {
            return None;
        }
        self.sheet_uploaded = true;
        self.sheet.as_ref()
    }

    /// Where an image sits in whichever sheet this screen draws from - its
    /// own extended one, or the front end's when it has none.
    pub(crate) fn placed(&self, src: &str) -> Option<Placed> {
        self.sheet.as_ref().unwrap_or(&self.base).get(src)
    }

    /// The stills on screen this tick, timed from the last selection change
    /// (see [`oag_ui_screens::picker::slideshow::Slideshow::at`]), faded in over
    /// [`oag_ui_screens::picker::slideshow::CARD_FADE_SECONDS`] - see that constant's own doc
    /// for why this reads it rather than an attribute of its own.
    pub(crate) fn slideshow_draws(&self) -> Vec<Draw> {
        let show = self.slideshow.as_ref().filter(|_| !self.outdated());
        show.map_or_else(Vec::new, |show| {
            let seconds = self.model.since_selection();
            let alpha = (seconds / oag_ui_screens::picker::slideshow::CARD_FADE_SECONDS)
                .clamp(0.0, 1.0)
                * self.model.entry_alpha(self.model.index());
            show.draws_fading(
                seconds,
                oag_ui_screens::picker::slideshow::STEP_FADE_SECONDS,
                &|src| self.placed(src),
            )
            .into_iter()
            .map(|draw| oag_ui_screens::picker::slideshow::fade_draw(draw, alpha))
            .collect()
        })
    }

    /// The selected entry's own `<Mode3D><Model>` pose, when its `screen.xml` authors one -
    /// see [`oag_raceplay::ship_select::show::mode3d_view_projection`] and
    /// [`oag_ui_screens::picker::Layout::mode3d_model`], which picks a shared page half's own.
    /// `None` when none is authored, so a caller falls back to [`crate::preview::orbit_for`].
    pub(crate) fn mode3d_model(&self) -> Option<oag_ui::screen::Model> {
        self.layout.mode3d_model(self.slideshow.as_ref()?)
    }

    /// Asks for the selected entry's stills and preview mesh, in the selected livery, if they
    /// are not the ones already built or being read. A worker reads, parses and builds them
    /// ([`Self::poll_preview`] lands the result).
    pub(crate) fn refresh_preview(&mut self, gpu: &Gpu) {
        let index = self.model.index();
        let livery = self.model.variant().map(|(id, _)| id.clone());
        let key = (index, livery);
        if self.requested.as_ref() == Some(&key) {
            return;
        }
        self.requested = Some(key);
        self.poll_preview(gpu);
        // The screen's first picture has no earlier one to stay up, so the opening frame
        // waits a moment for it. `session::opening_reads` has it landed by then as a rule.
        if !std::mem::replace(&mut self.asked, true)
            && let Some(pending) = self.pending.take()
        {
            if pending.finished() {
                debug!("{:?} opens on a read that has landed", self.model.kind());
            } else {
                debug!("{:?} opens waiting for its read", self.model.kind());
            }
            if pending.finished_within(OPENING_WAIT) {
                self.finish(pending);
            } else {
                self.pending = Some(pending);
            }
        }
    }

    /// Ages the picture on screen: one call a tick.
    pub(crate) fn age_preview(&mut self) {
        self.stale = if self.built_for == self.requested {
            0
        } else {
            self.stale.saturating_add(1)
        };
    }

    /// Whether what is built is another selection's picture that has had its time
    /// ([`past_hold`]): it is not drawn under this one's name.
    fn outdated(&self) -> bool {
        self.built_for != self.requested
            && past_hold(
                self.stale,
                read::paints_stills(&self.previews, self.model.kind()),
            )
            && self.selection_hides_the_last()
            && !self.holds_last_picture()
    }

    fn selection_hides_the_last(&self) -> bool {
        self.requested
            .as_ref()
            .and_then(|(index, _)| self.sources.get(*index))
            .is_some_and(PreviewSource::hides_the_last)
    }

    /// Whether the last picture stays until the next is ready, however long that takes: a step
    /// through one team's looks on a craft screen that paints a player's, whose stat bars are
    /// part of the slideshow (`docs/gameplay/player-skins.md`, "Pure's Ship Select").
    fn holds_last_picture(&self) -> bool {
        read::paints_stills(&self.previews, self.model.kind())
            && same_entry(self.built_for.as_ref(), self.requested.as_ref())
    }

    fn finish(&mut self, pending: Pending) {
        match pending.join() {
            // An entry the cursor has left is not worth a picture under a craft or an own
            // circuit: the next read starts.
            Some(read)
                if self.selection_hides_the_last()
                    && Some(&read.key) != self.requested.as_ref() => {}
            Some(read) => self.land(read),
            None => {
                warn!("the preview worker panicked - the preview keeps its last picture");
                self.built_for = self.requested.clone();
                self.owes_paint = false;
            }
        }
    }

    /// Lands a finished read and starts the one for the latest request, if it differs.
    /// Called every tick and by [`Self::refresh_preview`].
    pub(crate) fn poll_preview(&mut self, gpu: &Gpu) {
        if let Some(pending) = &mut self.pending {
            if pending.finished() {
                let Some(pending) = self.pending.take() else {
                    return;
                };
                self.painting = None;
                self.finish(pending);
            } else if self.painting.is_some_and(|entry| {
                self.requested
                    .as_ref()
                    .is_some_and(|(next, _)| *next != entry)
            }) {
                // The next entry's drawings do not wait for a paint the cursor has left.
                self.pending = None;
                self.painting = None;
            } else {
                return;
            }
        }
        let Some(key) = self.requested.clone() else {
            return;
        };
        if self.built_for.as_ref() == Some(&key) && !self.reread && !self.owes_paint {
            return;
        }
        self.reread = false;
        let entry_changed = self
            .built_for
            .as_ref()
            .is_none_or(|(built, _)| *built != key.0);
        let facts = ReadFacts::of(
            key,
            &self.model,
            &self.layout,
            self.livery_axis,
            &self.sources,
            &self.previews,
            entry_changed,
        );
        self.painting = (facts.paint == read::Paint::Now).then_some(facts.key.0);
        let builder = Builder::of(gpu, self.anisotropy);
        let adopted = self
            .opening
            .take()
            .and_then(|opening| opening.adopt(&facts, &self.archives, &builder));
        self.pending = Some(adopted.unwrap_or_else(|| {
            Pending::start(ReadJob {
                base: facts.slideshow.then(|| Arc::clone(&self.base)),
                facts,
                previews: self.previews.clone(),
                archives: Arc::clone(&self.archives),
                builder,
            })
        }));
    }

    fn land(&mut self, read: Read) {
        let Read {
            key,
            show,
            preview,
            owes_paint,
        } = read;
        // The paint that follows a new entry's own drawings is its first, not a repaint.
        if self.built_for.as_ref() == Some(&key) && !self.owes_paint {
            self.repaints += 1;
        }
        self.owes_paint = owes_paint;
        self.built_for = Some(key);
        self.stale = 0;
        match show {
            ShowRead::Unchanged => {}
            ShowRead::Loaded(show, sheet) => {
                self.slideshow = Some(*show);
                self.sheet = Some(*sheet);
                self.sheet_uploaded = false;
            }
            ShowRead::Failed => self.slideshow = None,
        }
        self.preview = match preview {
            None => None,
            Some(Err(error)) => {
                warn!("{error:#} - the preview draws nothing");
                None
            }
            Some(Ok(preview)) => Some(preview),
        };
    }

    /// The disc circuit whose screen an own circuit borrows: the first listed.
    pub(crate) fn donor(&self) -> Option<String> {
        match self.sources.first()? {
            PreviewSource::Track { location, .. } => Some(location.clone()),
            _ => None,
        }
    }

    /// Adds own circuits to a screen already open ([`crate::own_circuits`]).
    pub(crate) fn append_own(
        &mut self,
        rows: Vec<crate::own_circuits::Row>,
        selected: &str,
        laps: Vec<Option<u32>>,
    ) {
        self.laps.resize(self.model.entries().len(), None);
        self.laps.extend(laps);
        for row in rows {
            self.sources.push(row.source);
            self.model
                .append(vec![(row.entry, row.reason)], Some(selected));
        }
    }

    /// Copies whatever the distance worker has measured so far onto the
    /// panel's `Distance(m)` row, entry by entry. Cheap: one lock, one
    /// pass over the ids; called once a tick.
    pub(crate) fn refresh_info(&mut self) {
        let Some(distances) = &self.distances else {
            return;
        };
        let Ok(measured) = distances.lock() else {
            return;
        };
        let known: Vec<(usize, f32)> = self
            .model
            .entries()
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| measured.get(&entry.id).map(|length| (index, *length)))
            .collect();
        drop(measured);
        for (index, length) in known {
            if self.layout.hd_track.is_some() {
                let [track, race] =
                    picker::hd::track::length_rows(length, self.laps.get(index).copied().flatten());
                self.model.set_track_info(index, 0, track);
                self.model.set_track_info(index, 1, race);
            } else {
                self.model
                    .set_track_info(index, 0, picker::distance_text(length));
            }
        }
    }

    /// The id of the entry whose preview mesh is drawn, `none` when none is: the one the last
    /// landed read was for, which a craft's trails by [`STALE_TICKS`] at most.
    pub(crate) fn drawn_preview(&self) -> String {
        self.built_for
            .as_ref()
            .filter(|_| (self.preview.is_some() || self.slideshow.is_some()) && !self.outdated())
            .filter(|_| {
                !read::paints_stills(&self.previews, self.model.kind())
                    || (self.built_for == self.requested && !self.owes_paint)
            })
            .and_then(|(index, _)| self.model.entries().get(*index))
            .map_or_else(|| "none".to_string(), |entry| entry.id.clone())
    }

    /// Whether the preview is the craft drawn into the Fury backdrop's scene
    /// ([`Previews::fury_scene`]) rather than over the finished page.
    pub(crate) fn craft_in_scene(&self) -> bool {
        self.previews.fury_scene
            && self.previews.ship_hull.is_some()
            && self.model.kind() == picker::Kind::Ship
            && self.preview.is_some()
            && !self.outdated()
    }

    /// Draws the preview mesh into `view`: over the finished frame, or into the Fury
    /// backdrop's scene where [`Self::craft_in_scene`]. The circuit model on
    /// HD's own camera, otherwise the circuit's `<Mode3D>` camera or the orbit.
    pub(crate) fn draw_preview(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        (space, safe_area): (oag_display::space::Space, f32),
    ) {
        let seconds = self.drawn_seconds();
        let (orbit, rect) = (self.orbit_at(seconds), self.layout.preview);
        let hull_swap = self.previews.ship_hull.is_some()
            && self.model.kind() == picker::Kind::Ship
            && !self.hull_phase().visible;
        if hull_swap {
            return;
        }
        // `Track Creation`'s own `<Mode3D>` camera, when authored.

        let track_model = self
            .layout
            .hd_track
            .as_ref()
            .and_then(|screen| screen.model);
        let ship_model = self
            .layout
            .hd
            .as_ref()
            .and_then(|screen| screen.ship_model)
            .filter(|_| {
                self.previews.ship_hull.is_some() && self.model.kind() == picker::Kind::Ship
            });
        // The screen's own fit of the craft's depth, where the title has one and the
        // selected model's box is known.
        let (craft, framing) = self.drawn_craft();
        // `Ship Select`'s `<Mode3D>` craft takes the player's turn on top of its authored
        // rotation; where the title keeps a turned craft in its frame ([`oag_title::ShipControl::keeps_in_frame`])
        // that is [`crate::preview::craft_frame::refit`], else the rotation alone.
        let keeps_in_frame = self.craft_law().is_some_and(|law| law.keeps_in_frame);
        let floor = self.craft_law().map_or(0.0, |law| law.turned_floor);
        let mode3d_model = self.mode3d_model().map(|model| {
            let mut placed =
                oag_raceplay::ship_select::show::placed_mode3d(&model, self.model.kind(), space);
            if !keeps_in_frame {
                placed.rotation[0] += craft.turn[0];
                placed.rotation[1] += craft.turn[1];
            }
            placed
        });
        let ship_fit = self.ship_fit().and_then(|(fit, _)| Some((*fit, framing?)));
        let eye = self.craft_eye();
        let circuit_law = self
            .previews
            .front_end
            .and_then(|front_end| front_end.circuit_turntable);
        let (circuit_pose, _) = crate::preview::track_model::selected_circuit(&self.model);
        let turntable = self.drawn_turntable(circuit_law.as_ref());
        let outdated = self.outdated();
        let Some(preview) = self.preview.as_mut().filter(|_| !outdated) else {
            return;
        };
        preview.set_turn(craft.turn, floor);
        if let Some(widget) = track_model {
            let posing = crate::preview::track_model::Posing::of(
                circuit_law,
                circuit_pose,
                &turntable,
                seconds,
            );
            preview.draw_track_model(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                &widget,
                posing,
                seconds,
            );
        } else if let Some(widget) = ship_model {
            let (view_projection, model) = crate::preview::ship_model::framed(
                &widget,
                ship_fit.as_ref().map(|(fit, framing)| (fit, *framing)),
                &craft,
                space,
                safe_area,
            );
            preview.draw_matrices(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                stereo::through(eye, view_projection),
                model,
                seconds,
            );
        } else if let Some((view_projection, model)) = mode3d_model
            .as_ref()
            .filter(|_| keeps_in_frame && oag_mesh::turned_craft::is_turned(craft.turn))
            .and_then(|rest| {
                let bounds = crate::preview::craft_frame::Bounds::of(preview.model())?;
                crate::preview::craft_frame::refit(&bounds, rest, space, craft.turn)
            })
            .or_else(|| {
                // An eye needs the camera in hand, which [`Preview::draw_auto`] builds itself.
                eye.and(mode3d_model.as_ref()).and_then(|rest| {
                    oag_raceplay::ship_select::show::mode3d_view_projection(rest, space)
                })
            })
        {
            preview.draw_matrices(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                stereo::through(eye, view_projection),
                model,
                seconds,
            );
        } else {
            preview.draw_auto(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                mode3d_model.as_ref(),
                rect,
                orbit,
                seconds,
            );
        }
    }

    /// The title's depth fit and the box of the selected model, where the title
    /// has a fit and the box is known.
    fn ship_fit(&self) -> Option<(&oag_title::ShipFit, [f32; 2])> {
        if self.model.kind() != picker::Kind::Ship {
            return None;
        }
        let front_end = self.previews.front_end?;
        let fit = front_end.ship_preview_fit.as_ref()?;
        let own_craft = match self.sources.get(self.model.index()) {
            Some(PreviewSource::Ship {
                own_entry: Some((_, mode)),
                ..
            }) => Some(*mode),
            _ => None,
        };
        let length = picker::hd::selected_length(&self.model);
        crate::preview::ship_model::box_z(fit, own_craft, length).map(|box_z| (fit, box_z))
    }

    /// Advances the circuit model's turntable by the fixed ticks `dt` seconds make, in the
    /// direction of the selected circuit, as the original's update does every frame.
    pub(crate) fn tick_turntable(&mut self, dt: f32) {
        let Some(law) = self
            .previews
            .front_end
            .and_then(|front_end| front_end.circuit_turntable)
        else {
            return;
        };
        let (_, reversed) = crate::preview::track_model::selected_circuit(&self.model);
        self.turntable.advance(&law, dt, reversed);
    }

    /// The craft's swap state this tick on a title that draws the race hull -
    /// see [`crate::preview::hull_swap`].
    fn hull_phase(&self) -> crate::preview::hull_swap::Phase {
        crate::preview::hull_swap::phase(self.model.seconds(), self.model.since_selection())
    }

    /// How the preview is framed at the screen's clock `seconds` - see
    /// [`crate::preview::orbit_for`] - which a draw between two steps takes off the step.
    fn orbit_at(&self, seconds: f32) -> Orbit {
        if self.previews.ship_hull.is_some() && self.model.kind() == picker::Kind::Ship {
            return crate::preview::hull_orbit();
        }
        crate::preview::orbit_for(self.model.kind(), seconds)
    }
}

/// Where [`finish_preview`] builds: the device, the target the pass draws into, and the
/// sampling the menus use.
pub(crate) struct PreviewTarget<'a> {
    pub(crate) device: &'a wgpu::Device,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) anisotropy: Anisotropy,
}

/// `file` in the directory of the archive entry `entry`.
fn beside(entry: &str, file: &str) -> String {
    let directory = entry
        .rsplit_once('\\')
        .map_or("", |(directory, _)| directory);
    format!(r"{directory}\{file}")
}

/// The livery folders a ship source paints its hull from: the selected variant's where it names
/// one, else the mode's own craft's (whose fixed row holds no variant id).
fn livery_of<'a>(
    source: &'a PreviewSource,
    variant: Option<&str>,
) -> Option<oag_livery::LiveryFolder<'a>> {
    let PreviewSource::Ship {
        liveries,
        own_livery,
        ..
    } = source
    else {
        return None;
    };
    variant
        .and_then(|variant| liveries.iter().find(|(id, _)| id == variant))
        .map(|(_, folders)| folders)
        .or(own_livery.as_ref())
        .map(crate::preview::variant::Folders::folder)
}

/// A preview mesh read and parsed off the disc, not yet on the GPU: everything
/// [`finish_preview`] needs, read before the pipelines are asked for.
pub(crate) struct PreviewData {
    name: String,
    model: oag_mesh::mesh::Model,
    ramp: Option<crate::preview::track_model::Ramp>,
    /// The front end's light for a craft, see [`crate::preview::model_light`].
    light: Option<oag_mesh_render::mesh_render::Light>,
    /// The craft is drawn into the Fury backdrop's scene ([`Previews::fury_scene`]), so it is
    /// built for that layer's format.
    in_scene: bool,
    /// The craft's model authors an extra pass the title draws on a hull
    /// ([`Preview::with_hull_shine`]).
    hull_shine: bool,
    /// The depth steps the title draws that craft into, where it reproduces the original's
    /// ([`crate::preview::stepped_hull`]).
    hull_steps: Option<oag_mesh_render::mesh_render::stepped::Steps>,
}

/// The disc half of a preview.
pub(crate) fn read_preview(
    archives: &mut oag_assets::Archives,
    previews: &Previews,
    kind: picker::Kind,
    source: &PreviewSource,
    livery: Option<&str>,
    axis: LiveryAxis,
) -> Result<PreviewData> {
    // A hull file on a skin row (Pulse's Concept and Zone) is read in place of the team's
    // ordinary front-end hull, with its flaps seated from that race hull; no paint over it.
    let hull = livery
        .and_then(|value| oag_raceplay::ship_select::livery_row::hull_of(previews.title?, value));
    let livery = if hull.is_some() { None } else { livery };
    let mut source = source.clone();
    if let (
        Some(stem),
        PreviewSource::Ship {
            hull_file,
            race_hull,
            own_entry: None,
            ..
        },
    ) = (hull, &mut source)
    {
        *hull_file = Some(format!("{stem}_FE.vex"));
        if let Some(race_hull) = race_hull {
            race_hull.entry = beside(&race_hull.entry, &format!("{stem}.vex"));
        }
    }
    let name = source
        .entry_name(previews.ship_hull, previews.front_end)
        .context("no circuit model on the disc")?;
    let circuit_model = crate::preview::draws_circuit_model(previews.front_end, kind);
    // The variant row picks the directory the hull is read from; the
    // skin row picks a paint over it.
    let (skin, variant) = match axis {
        LiveryAxis::Skin => (livery, None),
        LiveryAxis::Variant => (None, livery.filter(|id| !id.is_empty())),
    };
    let variant_name = match (&source, variant) {
        (PreviewSource::Ship { location, join, .. }, Some(variant))
            if previews.ship_hull.is_some() =>
        {
            let located = crate::preview::variant::variant_location(*join, location, variant);
            PreviewSource::Ship {
                location: located,
                skins: Vec::new(),
                join: None,
                hull_file: None,
                own_entry: None,
                race_hull: None,
                liveries: Vec::new(),
                own_livery: None,
            }
            .entry_name(previews.ship_hull, previews.front_end)
        }
        _ => None,
    };
    let mut model = if circuit_model {
        crate::preview::psp2_scene::model(archives, &name)
            .with_context(|| format!("{name} did not resolve as a preview mesh"))?
    } else {
        let entry = variant_name.as_deref().unwrap_or(&name);
        let race_hull = match &source {
            PreviewSource::Ship { race_hull, .. } => race_hull.as_ref(),
            PreviewSource::Track { .. }
            | PreviewSource::TrackFile { .. }
            | PreviewSource::Nothing => None,
        };
        let livery = livery_of(&source, variant);
        crate::preview::variant::model_or_default(archives, entry, Some(&name), race_hull, livery)
            .with_context(|| format!("{entry} did not resolve as a preview mesh"))?
            .0
    };
    if let PreviewSource::TrackFile { file, .. } = &source {
        let (track, _) = oag_raceplay::foreign::read_any(file)?;
        model = crate::own_circuits::outline::build(&model, &track.ai)
            .with_context(|| format!("{}: no outline from its spline", file.display()))?;
    }
    // The chosen paint over the hull's own texture slots - the same
    // swap a race makes (`oag_livery::ship_skin`), and the same
    // rule when it fails: the hull keeps its own paint, and the log
    // says so.
    if let (PreviewSource::Ship { skins, .. }, Some(skin)) =
        (&source, skin.filter(|s| !s.is_empty()))
        && let Some((_, entry)) = skins.iter().find(|(id, _)| id == skin)
    {
        let player = previews.title.and_then(|title| title.race.player_skins);
        for line in crate::preview::paint(archives, entry, &name, &mut model, player) {
            debug!("preview {name}: {line}");
        }
    }
    if previews.ship_hull.is_some() && matches!(source, PreviewSource::Ship { .. }) {
        crate::preview::frame_hull(&mut model);
    }
    // The circuit model's own material: the ramp comes out of the model
    // and the preview recolours its vertices every frame.
    let ramp = if circuit_model {
        Some(
            crate::preview::track_model::Ramp::of(archives, &name, &mut model)
                .with_context(|| format!("{name}: reading its material"))?,
        )
    } else {
        None
    };
    debug!(
        "preview {name}: {} vertices, {} triangles",
        model.vertices.len(),
        model.indices.len() / 3
    );
    // Set after every hull, variant and paint swap: the selection screen's craft culls the back
    // faces its batches author, as the race's does.
    if matches!(source, PreviewSource::Ship { .. }) {
        model.per_batch_cull = previews
            .title
            .is_some_and(|title| title.looks.culls_batch_back_faces(archives.layout.platform));
        model.viewer_floor = previews
            .front_end
            .and_then(|front_end| front_end.ship_control)
            .is_some_and(|control| control.turned_floor > 0.0);
    }
    let craft = previews.title.zip(previews.ship_hull).is_some()
        && matches!(source, PreviewSource::Ship { .. });
    let in_scene = craft && previews.fury_scene;
    let light = match previews.title.filter(|_| craft) {
        Some(title) => {
            let tone = if in_scene {
                crate::preview::Tone::Scene
            } else {
                crate::preview::Tone::Page(None)
            };
            let mut report = Vec::new();
            let light =
                crate::preview::model_light(archives, title, previews.fury, tone, &mut report);
            for line in report {
                debug!("preview {name}: {line}");
            }
            light
        }
        None => None,
    };
    let hull_shine = matches!(source, PreviewSource::Ship { .. })
        && previews.title.is_some_and(|title| {
            title
                .looks
                .menu_hull_shine
                .applies(archives.layout.platform)
        });
    let hull_steps = previews.title.and_then(|title| {
        crate::preview::stepped_hull::steps(&title.looks.menu_hull_depth, archives.layout.platform)
    });
    Ok(PreviewData {
        name,
        model,
        ramp,
        light,
        in_scene,
        hull_shine,
        hull_steps,
    })
}

/// The GPU half of a preview, on whichever thread holds `pipelines`.
pub(crate) fn finish_preview(
    data: PreviewData,
    target: &PreviewTarget<'_>,
    pipelines: &mut oag_mesh_render::mesh_render::KeptBuildCache,
) -> Result<Preview> {
    let PreviewData {
        name,
        model,
        ramp,
        light,
        in_scene,
        hull_shine,
        hull_steps,
    } = data;
    let format = if in_scene {
        crate::render::SCENE_LAYER_FORMAT
    } else {
        target.format
    };
    let preview = pipelines
        .build(|| {
            let preview = Preview::new(
                target.device,
                target.queue,
                format,
                target.anisotropy,
                model,
            )?;
            if hull_shine {
                preview.with_hull_shine(
                    target.device,
                    target.queue,
                    format,
                    target.anisotropy,
                    hull_steps,
                )
            } else {
                Ok(preview)
            }
        })
        .with_context(|| format!("building the preview for {name}"))?;
    let preview = match light {
        Some(light) => preview.lit_by(target.queue, light),
        None => preview,
    };
    Ok(match ramp {
        Some(ramp) => preview.with_ramp(ramp),
        None => preview,
    })
}

/// Whether two `(entry, livery)` keys are looks of one entry.
fn same_entry(
    built: Option<&(usize, Option<String>)>,
    asked: Option<&(usize, Option<String>)>,
) -> bool {
    matches!((built, asked), (Some((built, _)), Some((asked, _))) if built == asked)
}

#[cfg(test)]
mod tests {
    use super::{PreviewSource, livery_of, past_hold, same_entry};

    #[test]
    fn another_teams_stills_stand_for_twelve_ticks_and_a_hull_for_three() {
        assert!(!past_hold(12, true));
        assert!(past_hold(13, true));
        assert!(!past_hold(3, false));
        assert!(past_hold(4, false));
    }

    #[test]
    fn a_look_of_the_same_team_is_held_and_another_team_is_not() {
        let feisar_disc = (0, None);
        let feisar_loud = (0, Some("user:Loud".to_string()));
        let auricom = (1, None);
        assert!(same_entry(Some(&feisar_disc), Some(&feisar_loud)));
        assert!(!same_entry(Some(&feisar_loud), Some(&auricom)));
        assert!(!same_entry(None, Some(&auricom)));
    }

    /// Pulse's name, and no fallthrough to Pure's - Pure's `Team Selection`
    /// draws a `FEData.wad` sprite, not this hull. See [`PreviewSource::entry_name`].
    #[test]
    fn ship_names_pulses_front_end_hull() {
        let source = PreviewSource::Ship {
            location: r"Data\Ships\Feisar".to_string(),
            skins: Vec::new(),
            join: None,
            hull_file: None,
            own_entry: None,
            race_hull: None,
            liveries: Vec::new(),
            own_livery: None,
        };
        assert_eq!(
            source.entry_name(None, None).as_deref(),
            Some(r"Data\Ships\Feisar\ship_FE.vex")
        );
    }

    /// A Zone race previews the Zone hull's front-end twin, not the race hull's, and so does
    /// Pulse's Detonator, which flies that hull.
    #[test]
    fn a_zone_race_previews_the_zone_hull() {
        let zone =
            oag_raceplay::ship_select::hull::own_hull_file(oag_pulse::TITLE, oag_race::Mode::Zone);
        let source = PreviewSource::Ship {
            location: r"Data\Ships\Feisar".to_string(),
            skins: Vec::new(),
            join: None,
            hull_file: zone,
            own_entry: None,
            race_hull: None,
            liveries: Vec::new(),
            own_livery: None,
        };
        assert_eq!(
            source.entry_name(None, None).as_deref(),
            Some(r"Data\Ships\Feisar\Zone_FE.vex")
        );
        assert_eq!(
            oag_raceplay::ship_select::hull::own_hull_file(
                oag_pulse::TITLE,
                oag_race::Mode::Detonator
            )
            .as_deref(),
            Some("Zone_FE.vex")
        );
        assert_eq!(
            oag_raceplay::ship_select::hull::own_hull_file(
                oag_pulse::TITLE,
                oag_race::Mode::TimeTrial
            ),
            None
        );
        assert_eq!(
            oag_raceplay::ship_select::hull::own_hull_file(
                oag_hd::TITLE,
                oag_race::Mode::Detonator
            ),
            None,
            "HD's Detonator hull is outside the team's directory"
        );
        assert_eq!(
            oag_raceplay::ship_select::hull::own_hull_file(oag_hd::TITLE, oag_race::Mode::Zone),
            None,
            "HD's Zone craft is a ship of its own, not a file in the team's directory"
        );
    }

    /// A Zone race's hull reads through the team's Zone livery, though its row holds no variant
    /// id; a variant's own livery wins where the row names one.
    #[test]
    fn a_zone_source_paints_the_hull_when_the_row_names_no_variant() {
        use crate::preview::variant::Folders;
        let folders = |own: &str, worn: &str, fall_back| Folders {
            own: own.into(),
            worn: worn.into(),
            fall_back,
        };
        let source = PreviewSource::Ship {
            location: r"Data\Ships\Qirex".to_string(),
            skins: Vec::new(),
            join: None,
            hull_file: None,
            own_entry: None,
            race_hull: None,
            liveries: vec![("@livery2".into(), folders("livery1", "livery2", false))],
            own_livery: Some(folders("zoneship_zone", "zoneship_quirex", true)),
        };
        for variant in [None, Some("")] {
            let folder = livery_of(&source, variant).expect("the Zone livery");
            assert_eq!((folder.worn, folder.fall_back), ("zoneship_quirex", true));
        }
        let folder = livery_of(&source, Some("@livery2")).expect("the variant's own");
        assert_eq!((folder.worn, folder.fall_back), ("livery2", false));
    }

    /// HD names its race hull, not a `ship_FE.vex` that no HD archive carries.
    #[test]
    fn ship_names_the_titles_hull_file() {
        let source = PreviewSource::Ship {
            location: r"Data\Ships\Feisar_c1".to_string(),
            skins: Vec::new(),
            join: None,
            hull_file: None,
            own_entry: None,
            race_hull: None,
            liveries: Vec::new(),
            own_livery: None,
        };
        assert_eq!(
            source.entry_name(Some("ship.vex"), None).as_deref(),
            Some(r"Data\Ships\Feisar_c1\ship.vex")
        );
    }

    /// A Zone race on HD or Omega previews the hull the race flies, kept outside the team's own
    /// directory, whichever team is picked: not the team's race hull. Fails on a screen that
    /// names `<team>\ship.vex` in Zone.
    #[test]
    fn a_zone_race_previews_the_shared_hull_where_the_title_keeps_it_outside_the_team() {
        for title in [oag_hd::TITLE, oag_omega::TITLE] {
            let entry = |team: &str, mode| {
                oag_raceplay::ship_select::hull::own_craft_entry(title, team, mode)
            };
            let zone = entry("Assegai", oag_race::Mode::Zone).expect("a Zone hull entry");
            assert_eq!(
                entry("Feisar", oag_race::Mode::Zone),
                Some(zone.clone()),
                "{}",
                title.name
            );
            assert_eq!(
                entry("Assegai", oag_race::Mode::TimeTrial),
                None,
                "{}",
                title.name
            );
            let source = PreviewSource::Ship {
                location: r"Data\Ships\Assegai".to_string(),
                skins: Vec::new(),
                join: None,
                hull_file: None,
                own_entry: Some((zone.clone(), oag_race::Mode::Zone)),
                race_hull: None,
                liveries: Vec::new(),
                own_livery: None,
            };
            assert_eq!(
                source.entry_name(Some("ship.vex"), None).as_deref(),
                Some(zone.as_str())
            );
        }
        // Pulse's Zone hull is a file in the team's own directory, and Pure draws no mesh.
        for title in [oag_pulse::TITLE, oag_pure::TITLE] {
            assert_eq!(
                oag_raceplay::ship_select::hull::own_craft_entry(
                    title,
                    "Feisar",
                    oag_race::Mode::Zone
                ),
                None,
                "{}",
                title.name
            );
        }
    }

    /// `zone` steers the still chain, not the mesh name: a Zone run previews
    /// the same forward ribbon the ordinary run does.
    #[test]
    fn track_name_follows_reversed_only() {
        let forward = PreviewSource::Track {
            location: r"Data\Environments\01_Vineta_K".to_string(),
            reversed: false,
            zone: false,
        };
        assert_eq!(
            forward
                .entry_name(None, Some(oag_pulse::FRONT_END))
                .as_deref(),
            Some(r"Data\Environments\01_Vineta_K\FE\forward.vex")
        );
        let reversed = PreviewSource::Track {
            location: r"Data\Environments\01_Vineta_K".to_string(),
            reversed: true,
            zone: false,
        };
        assert_eq!(
            reversed
                .entry_name(None, Some(oag_pulse::FRONT_END))
                .as_deref(),
            Some(r"Data\Environments\01_Vineta_K\FE\reverse.vex")
        );
        let zone = PreviewSource::Track {
            location: r"Data\Environments\01_Vineta_K".to_string(),
            reversed: false,
            zone: true,
        };
        assert_eq!(
            zone.entry_name(None, Some(oag_pulse::FRONT_END)).as_deref(),
            Some(r"Data\Environments\01_Vineta_K\FE\forward.vex")
        );
    }

    /// HD names each circuit's own scene, and a circuit with no row has no
    /// model at all.
    #[test]
    fn hd_track_names_its_circuit_scene() {
        let source = |location: &str| PreviewSource::Track {
            location: location.to_string(),
            reversed: true,
            zone: false,
        };
        assert_eq!(
            source(r"Data\Environments\10_Sebenco_Climb")
                .entry_name(None, Some(oag_hd::frontend::FRONT_END))
                .as_deref(),
            Some(r"Data\Environments\10_Sebenco_Climb\FE\track06.vex")
        );
        assert_eq!(
            source(r"Data\Environments\99_Nowhere")
                .entry_name(None, Some(oag_hd::frontend::FRONT_END)),
            None
        );
    }
}

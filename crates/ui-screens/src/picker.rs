//! The race box's two selection screens: **Track Select** and **Ship Select**.
//!
//! Wipeout Pulse authors these as `Track Creation` and `Team Selection` in
//! `Data\Plugins\PI001\GUI\Selection_Definition.xml`, and both are the same
//! shape: a wrapping list moved with up/down, a counter under an up and a
//! down arrow, a preview on the left, and an info panel on the right whose
//! rows are the disc's own widgets - see
//! `docs/formats/race-setup.md` for the widget inventory and
//! `docs/ui/selection-screens.md` for the capture this was drawn against.
//!
//! **The tree is ours, the presentation is the disc's** - the same line
//! `docs/architecture/menus.md` draws for the menus. What is ours here is
//! *where the screens sit* (the RACE page's START row opens the first, the
//! first's confirm opens the second) and *what they list* (whatever the
//! source offers, packs included). Everything drawn comes off the screen the
//! disc authors: the arrows, the counter, the hex-grid panel, the rules, the
//! stat rows and the bars are all read out of the XML by [`Layout::read`]
//! with their authored positions, colours and texture sub-rects, and this
//! module only decides what each named widget *says*.
//!
//! The previews are 3D and are not drawn by this crate - it emits no mesh.
//! [`Layout::preview`] is where one goes, and the composition root draws it
//! there with `oag_game::preview`. Two things the original draws are left
//! out rather than invented: the circuit flythrough behind the hexagonal
//! window (the real track scene, not a front-end asset - see
//! `race-setup.md`), and the `Loyalty` bar, which reads a per-team counter
//! this build does not keep.

use oag_gameplay::input::{Button, Input};
use oag_ui::frontend::{Align, Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Layers, Picture, Skin};
use oag_ui::screen::{EntryClock, Fill, Image, Screen, Screens, Text};

mod body;
pub mod borrow;
pub mod card;
pub mod credit;
pub mod hd;
pub mod help;
mod listing;
mod own;
pub mod pointer;
mod selector;
pub mod slideshow;
mod split;

/// How long (0.2 s, 12 frames) a grid of rows ignores the pad after it takes a direction:
/// `TrackHexSelection_Update` sets its input counter to -0.2 on every direction it takes and takes none while it is negative
/// (`docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`, "Track Select"). RAM: held for a
/// second, `right` stepped at 0.05, 0.56 and 0.88 s, so it is a floor under the input layer's
/// own repeat and not its rate.
const STEP_COOLDOWN_FRAMES: u32 = 12;

/// The grid the selection screens are authored in on the PSP, which every
/// number this module carries of its own was read against. A PS2 layout is
/// the same screens scaled onto its 640x448 grid, so a constant measured
/// here is scaled the same way - see [`Layout::read`]'s `grid`.
const PSP_GRID: [f32; 2] = [480.0, 272.0];

/// Which of the two screens a [`Picker`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `Track Creation`: circuits.
    Track,
    /// `Team Selection`: teams, with a livery axis.
    Ship,
}

/// A team's four authored ratings, `0..=10`, as `Definition.xml` states them
/// on each `PI_Team`'s own `<FE speed=".." thrust=".." handling=".."
/// shield="..">` element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rating {
    pub speed: u8,
    pub thrust: u8,
    pub handling: u8,
    pub shield: u8,
}

impl Rating {
    /// The four in the order the screen draws them, each with the name of
    /// the widget pair (`<name> Bar`, `<name>`) that shows it.
    fn bars(self) -> [(&'static str, u8); 4] {
        [
            ("Speed", self.speed),
            ("Thrust", self.thrust),
            ("Handling", self.handling),
            ("Shield", self.shield),
        ]
    }

    /// How full a ten-segment bar is for `value`, clamped to the bar.
    #[must_use]
    pub fn fraction(value: u8) -> f32 {
        f32::from(value.min(10)) / 10.0
    }
}

/// What one list entry knows beyond its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Details {
    /// A circuit: the three info rows, in the order the screen's `Info1`,
    /// `Info2`, `Info3` widgets draw them - distance, lap record, race
    /// record. Already formatted; an unknown value is whatever the caller
    /// chose to say for one (the original's own is `-.--.--`).
    ///
    /// `emblem` is the sheet name of the circuit's own emblem texture, on a
    /// title whose track screen draws one (Wipeout HD/Fury's `Emblem`
    /// widget, [`hd::track::emblem_src`]) and `None` on every other.
    ///
    /// `reversed` is whether this is the circuit run the other way round,
    /// which HD's screen shows with its own `ReverseIcon` widgets.
    Track {
        info: [String; 3],
        emblem: Option<String>,
        /// The circuit's white icon, the picture its hexagon in `Track
        /// Creation`'s grid carries ([`hd::track::grid_icon_src`]); `None`
        /// where the title draws no such grid.
        icon: Option<String>,
        reversed: bool,
        /// The pose the circuit's own entry authors for its model, on a title whose screen
        /// takes it from there ([`oag_title::FrontEnd::circuit_turntable`]).
        model_pose: Option<oag_title::CircuitPose>,
    },
    /// A team: its ratings, when the definition authors them, and its
    /// selectable liveries as `(id, label)` pairs - empty for a team that
    /// offers none, which draws no livery row rather than a fixed word.
    ///
    /// `stats` is parallel to `variants`: each livery's own ratings, where
    /// the title authors them per model rather than per team - Wipeout
    /// HD/Fury's shape, see [`hd::Stats`]. Empty on every other title.
    Ship {
        rating: Option<Rating>,
        variants: Vec<(String, String)>,
        stats: Vec<Option<hd::Stats>>,
        /// The team's running loyalty total, which `Team Selection`'s
        /// `Loyalty` block shows. `None` where the title keeps no such
        /// counter, and the block is then not drawn at all.
        loyalty: Option<u32>,
        /// The team's models as Wipeout HD/Fury's hex column draws them,
        /// one per `PI_TeamModel` in file order - see [`hd::hex`]. Empty
        /// where the title draws no such grid.
        models: Vec<hd::hex::ModelCell>,
        /// The sprite of the team's own `Logo` ([`hd::logo_src`] of its directory),
        /// which the `CHOOSE TEAM` frame shows. `None` where the title draws none.
        logo: Option<String>,
    },
}

/// One thing a player can pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What a setting stores - a `PI_Track` id or a team folder.
    pub id: String,
    /// The disc's own name for it, in the chosen language.
    pub label: String,
    pub details: Details,
}

/// What a tick of input did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The selection moved to another entry.
    Moved,
    /// The livery moved, on a [`Kind::Ship`] picker with more than one.
    VariantChanged,
    /// The player confirmed the selection.
    Confirmed,
    /// The player backed out.
    Back,
    /// The screen's Help overlay opened or closed ([`help::Help`]).
    Help,
}

impl Event {
    /// The navigation sound the original's selection screens play for it
    /// (`UPDOWN` on a move, `LEFTRIGHT` on a livery step, `ACCEPT`, `DECLINE`),
    /// per `docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`.
    #[must_use]
    pub fn nav(self) -> Option<oag_ui::menu::nav::Nav> {
        use oag_ui::menu::nav::Nav;
        match self {
            Self::Moved => Some(Nav::Moved(None)),
            Self::VariantChanged => Some(Nav::Stepped(None)),
            Self::Confirmed => Some(Nav::Accept),
            Self::Back => Some(Nav::Decline),
            // `Cell Help` opening has no cue recovered, and the pickers' Help is the same widget.
            Self::Help => None,
        }
    }
}

/// The screen's state: which entry, which livery, and how long it has been
/// open - the last for the turntable, which is the composition root's to
/// spin but this model's to time, so a capture at `--ticks N` is a fixed
/// pose.
#[derive(Debug, Clone)]
pub struct Picker {
    /// The buttons that back out and open help, see [`Self::set_roles`].
    roles: oag_ui::roles::Roles,
    kind: Kind,
    entries: Vec<Entry>,
    /// The hint widget of each entry that cannot be confirmed ([`Self::with_refused`]).
    refused: Vec<Option<&'static str>>,
    /// Why each appended entry cannot be confirmed, one line, by entry index ([`Self::append`]).
    reasons: Vec<Option<String>>,
    index: usize,
    variant: usize,
    seconds: f32,
    /// Where the glow ladder of the panel's `pulse="true"` texts stands when it is not
    /// [`Self::seconds`] ([`Self::set_text_seconds`]).
    text_seconds: Option<f32>,
    /// A still's pin of the hex ring's pulse clock ([`Self::set_ring_seconds`]).
    ring_seconds: Option<f32>,
    /// The input cooldown of a grid of rows (`TrackHexSelection + 0x14c`) in 60 Hz frames left: a
    /// direction is taken only at 0, which sets it to [`STEP_COOLDOWN_FRAMES`].
    step_gate: u32,
    /// Seconds since the selection last moved - the slideshow's clock,
    /// which the original restarts on every selection (`TrackSelection_ApplySelection`
    /// transitions the new circuit's own state machine to `Info` afresh).
    since_selection: f32,
    /// `HexSelection`'s step: the slide, the deferred step and the ring's ease.
    slide: hd::slide::Slide,
    /// Seconds since the page became current, which its `vwipe` images count their `delay` from.
    /// Separate from [`Self::seconds`] so a still can state the wipes finished without moving the
    /// craft's turntable or the slideshow.
    entry: EntryClock,
    /// Whether the entries move left/right and the livery up/down - see
    /// [`Self::with_entries_across`].
    across: bool,
    /// Entries per row on a screen that lays them out as a grid whose rows
    /// are directions - see [`Self::with_rows`]. `0` for a plain list.
    columns: usize,
    /// HD's hex grid under a finger, in columns off the selected one - see
    /// [`Self::pan`]. At rest on `0.0`.
    scroll: oag_ui::kinetic::Kinetic,
    /// The window of a screen that lists its entries ([`Self::fit`]); `None` on any other.
    listing: Option<listing::Listing>,
    /// Whether the finger now down may pan the grid: its press landed on a
    /// hex tile - see [`Self::pointer`]. `true` until a press says
    /// otherwise, so a drag whose touch-down was never seen still pans.
    grabbed: bool,
    /// Whether the finger down now landed on a listed row, so its drag scrolls the list.
    listed_grab: bool,
    /// Whether this seat has confirmed on a split screen's shared Ship Select
    /// and is waiting for the others - see [`Self::lock`].
    locked: bool,
    /// The line under a livery's name, by `(entry id, livery id)` - see [`Self::set_credits`].
    credits: Vec<(String, String, String)>,
    /// Whether each entry's livery is fixed by the mode, parallel to the entries - see
    /// [`Self::with_fixed_livery`].
    fixed_livery: Vec<bool>,
    /// Whether the screen has a Help overlay to open - see [`Self::set_help_available`].
    help_available: bool,
    /// Whether the host opens a music playlist - see [`Self::hide_playlist_prompt`].
    playlist_hidden: bool,
    /// Each entry's own description for the Help overlay, parallel to the entries - see
    /// [`Self::with_help_texts`].
    help_texts: Vec<Option<String>>,
    /// Each entry's own description, typed along the footer while it is selected, parallel to
    /// the entries - see [`Self::with_descriptions`].
    descriptions: Vec<String>,
    /// Whether the Help overlay is up. It takes the tick whole.
    help_open: bool,
}

impl Picker {
    /// The buttons this screen backs out on, from `oag_title::Title::menu_buttons`.
    pub fn set_roles(&mut self, roles: oag_ui::roles::Roles) {
        self.roles = roles;
    }

    /// Says whether the screen authors a Help overlay ([`Layout::help`]): only then does
    /// `roles.help` open one. Closes an overlay that is up when it is taken away.
    pub fn set_help_available(&mut self, available: bool) {
        self.help_available = available;
        if !available {
            self.help_open = false;
        }
    }

    /// For a host that opens no music playlist: the screen's `Music playlist` prompt, a button
    /// and its word, is then not drawn.
    pub fn hide_playlist_prompt(&mut self) {
        self.playlist_hidden = true;
    }

    /// Gives each entry its own description for the Help overlay (`Team Help`'s `Team Ship Help`),
    /// parallel to the entries, already worded. An entry with none keeps the XML's text.
    #[must_use]
    pub fn with_help_texts(mut self, texts: Vec<Option<String>>) -> Self {
        self.help_texts = texts;
        self
    }

    /// Gives each entry the description the footer types while it is selected, parallel to the
    /// entries, already worded: Pure's `Text->Team Selection->Team->Feisar` (see
    /// [`description_key`]). Empty where the disc authors none.
    #[must_use]
    pub fn with_descriptions(mut self, descriptions: Vec<String>) -> Self {
        self.descriptions = descriptions;
        self
    }

    /// The selected entry's footer description, `None` where it has none.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        if let Some(reason) = self.unavailable() {
            return Some(reason);
        }
        self.descriptions
            .get(self.index)
            .map(String::as_str)
            .filter(|text| !text.trim().is_empty())
    }

    /// The selected entry's own Help description, if it has one.
    #[must_use]
    pub fn help_text(&self) -> Option<&str> {
        self.help_texts.get(self.index)?.as_deref()
    }

    /// Whether the screen has a Help overlay to open ([`Self::set_help_available`]).
    #[must_use]
    pub fn has_help(&self) -> bool {
        self.help_available
    }

    /// Whether the Help overlay is up.
    #[must_use]
    pub fn help_open(&self) -> bool {
        self.help_open
    }

    /// A picker over `entries`, opened on `selected` when that id is one of
    /// them and on the first otherwise, with `variant` chosen the same way
    /// among the selected entry's liveries.
    #[must_use]
    pub fn new(
        kind: Kind,
        entries: Vec<Entry>,
        selected: Option<&str>,
        variant: Option<&str>,
    ) -> Self {
        let index = selected
            .and_then(|id| entries.iter().position(|entry| entry.id == id))
            .unwrap_or(0);
        let mut out = Self {
            roles: oag_ui::roles::Roles::default(),
            kind,
            entries,
            refused: Vec::new(),
            reasons: Vec::new(),
            index,
            variant: 0,
            seconds: 0.0,
            text_seconds: None,
            ring_seconds: None,
            step_gate: 0,
            since_selection: 0.0,
            slide: hd::slide::Slide::at_rest(index),
            entry: EntryClock::default(),
            across: false,
            columns: 0,
            scroll: oag_ui::kinetic::Kinetic::default(),
            listing: None,
            grabbed: true,
            listed_grab: false,
            locked: false,
            credits: Vec::new(),
            fixed_livery: Vec::new(),
            help_available: false,
            playlist_hidden: false,
            help_texts: Vec::new(),
            descriptions: Vec::new(),
            help_open: false,
        };
        out.variant = variant
            .and_then(|id| out.variants().iter().position(|(v, _)| v == id))
            .unwrap_or(0);
        out
    }

    /// Replaces entry `index`'s liveries, for a list that changed while the screen is up. The
    /// chosen livery stays chosen by its id, else the first is. A livery keeps its ratings.
    pub fn set_variants(&mut self, index: usize, new: Vec<(String, String)>) {
        let chosen = (index == self.index)
            .then(|| self.variant().map(|(id, _)| id.clone()))
            .flatten();
        let Some(Details::Ship {
            variants, stats, ..
        }) = self.entries.get_mut(index).map(|entry| &mut entry.details)
        else {
            return;
        };
        if !stats.is_empty() {
            *stats = new
                .iter()
                .map(|(id, _)| {
                    let at = variants.iter().position(|(old, _)| old == id)?;
                    stats.get(at).copied().flatten()
                })
                .collect();
        }
        *variants = new;
        if index == self.index {
            self.variant = chosen
                .and_then(|id| self.variants().iter().position(|(v, _)| *v == id))
                .unwrap_or(0);
        }
    }

    /// Swaps the two axes: left/right steps the entry and up/down the
    /// livery - Wipeout HD/Fury's `Team Selection`, whose `HexSelection`
    /// grid lays the teams out as columns (the selected one is the
    /// `SelectedColumnCol` column, centred) and each team's models as rows.
    /// **Chosen, not measured**: read off the grid's own shape on an RPCS3
    /// frame; no capture has pressed a direction on that screen.
    #[must_use]
    pub fn with_entries_across(mut self) -> Self {
        self.across = true;
        self
    }

    /// Whether the entries move left/right and the livery up/down. See [`Self::with_entries_across`].
    #[must_use]
    pub fn entries_across(&self) -> bool {
        self.across
    }

    /// Draws the livery as the screen's `skin fixed` label instead of its `skin` cycler: the
    /// mode picks the craft's livery, so there is nothing to step through. The original's
    /// `TeamSelection_Update` hides the cycler and its two arrows and shows `skin fixed` in
    /// Zone (`Zone`) and in an Eliminator race (`Eliminator`), where every other mode shows the
    /// cycler (`docs/ghidra/functions/psp-pulse-usa/zone-mode.md`). The label is the chosen
    /// livery's own ([`Self::variant`]); a screen that authors no `skin fixed` text draws none.
    ///
    /// `fixed` answers for an entry's id: one roster's teams may fly the mode's own hull where
    /// another's keep theirs.
    #[must_use]
    pub fn with_fixed_livery(mut self, fixed: impl Fn(&str) -> bool) -> Self {
        self.fixed_livery = self.entries.iter().map(|entry| fixed(&entry.id)).collect();
        self
    }

    /// Whether the selected entry's livery is the mode's rather than the player's - see
    /// [`Self::with_fixed_livery`].
    #[must_use]
    pub fn fixed_livery(&self) -> bool {
        self.fixed_livery.get(self.index).copied().unwrap_or(false)
    }

    /// The lines a Pulse Ship Select draws under a livery's name, as `(entry id, livery id,
    /// line)`: who made a player's own skin.
    pub fn set_credits(&mut self, credits: Vec<(String, String, String)>) {
        self.credits = credits;
    }

    /// The line under the chosen livery's name, when it has one.
    #[must_use]
    pub fn credit(&self) -> Option<&str> {
        let entry = &self.selected()?.id;
        let (livery, _) = self.variant()?;
        self.credits
            .iter()
            .find(|(team, id, _)| team == entry && id == livery)
            .map(|(_, _, line)| line.as_str())
    }

    /// Changes whether entry `index`'s livery is the mode's, for a list that changed while the
    /// screen is up.
    pub fn set_fixed(&mut self, index: usize, fixed: bool) {
        if let Some(entry) = self.fixed_livery.get_mut(index) {
            *entry = fixed;
        }
    }

    /// Whether entry `index`'s livery is the mode's rather than the player's.
    #[must_use]
    pub fn fixed_at(&self, index: usize) -> bool {
        self.fixed_livery.get(index).copied().unwrap_or(false)
    }

    /// Lays the entries out as rows of `columns`, the way Wipeout HD/Fury's
    /// `Track Creation` does with its `TrackHexSelection` of two rows: left
    /// and right step along the row and wrap at its end, up and down move to
    /// the same column of the other row. The rows are the two directions of
    /// each circuit, so the entries must be ordered every forward circuit,
    /// then every reverse one, in the same circuit order.
    ///
    /// **The wrap at the row's end is measured** - `right` pressed twelve
    /// times from Vineta K lands on Vineta K again on an RPCS3 walk, the
    /// cursor still on the top row - **and so is up/down for the row**
    /// (2026-09-29: `Down` drew the reverse glyph with the lower hexagon
    /// highlighted, `Up` went back).
    #[must_use]
    pub fn with_rows(mut self, columns: usize) -> Self {
        self.across = true;
        self.columns = columns;
        let (column, _, row) = self.slide_axis();
        let slide = hd::slide::Slide::at_rest(column).on_row(row);
        self.slide = if columns > 0 { slide.leading() } else { slide };
        self
    }

    /// What the hex grid's slide follows: `(column, columns, row)`. A list of teams is one row
    /// of its own entries; a grid of rows steps along the selected row and moves the ring between
    /// rows without sliding the lattice (`TrackHexSelection_Update` steps on the column only).
    fn slide_axis(&self) -> (usize, usize, usize) {
        match self.columns {
            0 => (self.index, self.entries.len(), 0),
            width => (
                self.index % width,
                width.min(self.entries.len()),
                self.index / width,
            ),
        }
    }

    /// How many entries one row of [`Self::with_rows`] holds; `0` for a list.
    #[must_use]
    pub fn row_width(&self) -> usize {
        self.columns
    }

    /// Whether the entries are laid out as more than one row - see
    /// [`Self::with_rows`].
    #[must_use]
    pub fn has_rows(&self) -> bool {
        self.columns > 0 && self.entries.len() > self.columns
    }

    #[must_use]
    pub fn kind(&self) -> Kind {
        self.kind
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    #[must_use]
    pub fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.index)
    }

    /// The selected entry's liveries; empty for a circuit or a team with none.
    #[must_use]
    pub fn variants(&self) -> &[(String, String)] {
        match self.selected().map(|entry| &entry.details) {
            Some(Details::Ship { variants, .. }) => variants,
            _ => &[],
        }
    }

    /// Which of [`Self::variants`] is chosen.
    #[must_use]
    pub fn variant_index(&self) -> usize {
        self.variant
    }

    /// The chosen livery, when the selected team offers any.
    #[must_use]
    pub fn variant(&self) -> Option<&(String, String)> {
        self.variants().get(self.variant)
    }

    /// Seconds since the screen opened, off the fixed tick.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    /// Seconds the panel's glow ladder has run: [`Self::seconds`] unless a still pins it
    /// ([`Self::set_text_seconds`]).
    #[must_use]
    pub fn text_seconds(&self) -> f32 {
        self.text_seconds.unwrap_or(self.seconds)
    }

    /// Pins the glow ladder of the panel's `pulse="true"` texts apart from [`Self::seconds`]: the
    /// original's text counter and the screen's own clock are separate counters (`None` follows
    /// the screen's).
    pub fn set_text_seconds(&mut self, seconds: Option<f32>) {
        self.text_seconds = seconds.map(|seconds| seconds.max(0.0));
    }

    /// Seconds on the hex ring's pulse clock: [`Self::seconds`] unless a still pins it
    /// ([`Self::set_ring_seconds`]).
    #[must_use]
    pub fn ring_seconds(&self) -> f32 {
        self.ring_seconds.unwrap_or(self.seconds)
    }

    /// Pins the hex ring's pulse apart from [`Self::seconds`]: the ring's phase is a counter of the
    /// widget's own updates (`HexSelection + 0xe0`), which the original never resets between
    /// visits, so a pair script pins it to what it read (`None` follows the screen's clock, which
    /// a new picker starts at 0: live play does not carry the count across visits).
    pub fn set_ring_seconds(&mut self, seconds: Option<f32>) {
        self.ring_seconds = seconds.map(|seconds| seconds.max(0.0));
    }

    /// Seconds since the selection last moved, or since the screen opened.
    /// See [`slideshow::Slideshow::at`].
    #[must_use]
    pub fn since_selection(&self) -> f32 {
        self.since_selection
    }

    /// Seconds since the selection moved, `None` while it has not moved since the screen opened.
    #[must_use]
    pub fn seconds_since_step(&self) -> Option<f32> {
        (self.since_selection < self.seconds).then_some(self.since_selection)
    }

    /// The hex grid's step state, see [`hd::slide::Slide`].
    #[must_use]
    pub fn slide(&self) -> &hd::slide::Slide {
        &self.slide
    }

    /// The clock the page's `vwipe` images wait their `delay` on.
    #[must_use]
    pub fn entry(&self) -> EntryClock {
        self.entry
    }

    /// Sets [`Self::entry`], for a still drawn a stated time after the page opened
    /// ([`EntryClock::finished`] for a still with none).
    pub fn set_entry(&mut self, entry: EntryClock) {
        self.entry = entry;
    }

    /// Sets [`Self::since_selection`], for a still drawn a known time after a step; the hex grid's
    /// slide is then that far into a forward step onto the selected entry.
    pub fn set_since_selection(&mut self, seconds: f32) {
        self.since_selection = seconds;
        let (column, count, row) = self.slide_axis();
        self.slide =
            hd::slide::Slide::stepped(column, count, seconds, self.columns > 0).on_row(row);
    }

    /// Advances the screen's own clock by one fixed tick.
    pub fn tick(&mut self, dt: f32) {
        self.seconds += dt;
        self.since_selection += dt;
        let (column, count, row) = self.slide_axis();
        self.slide.follow_row(row);
        self.slide.tick(dt, column, count);
        self.step_gate = self
            .step_gate
            .saturating_sub((dt * 60.0).round().max(0.0) as u32);
        self.entry.tick(dt);
        self.scroll.tick(dt, &pointer::hex_extent());
        self.tick_list(dt);
    }

    /// Rewrites one info row of a circuit entry - how a distance measured on
    /// a worker after the screen opened reaches the panel. A ship entry, or
    /// a row the panel has no widget for, is left alone.
    pub fn set_track_info(&mut self, index: usize, row: usize, value: String) {
        if let Some(Entry {
            details: Details::Track { info, .. },
            ..
        }) = self.entries.get_mut(index)
            && let Some(slot) = info.get_mut(row)
        {
            *slot = value;
        }
    }

    /// Holds the selection: a seat on the shared split Ship Select that has
    /// confirmed. Until [`Self::unlock`] the picker moves for nothing, and only
    /// back is heard - which the caller reads as taking the confirm back.
    pub fn lock(&mut self) {
        self.locked = true;
    }

    /// Lets the selection move again.
    pub fn unlock(&mut self) {
        self.locked = false;
    }

    /// Whether [`Self::lock`] holds the selection.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Marks the entries that cannot be confirmed: `refused[i]` names the text widget the screen
    /// shows while entry `i` is selected, `None` leaves the entry open. The selection moves over a
    /// refused entry as over any other.
    #[must_use]
    pub fn with_refused(mut self, refused: Vec<Option<&'static str>>) -> Self {
        self.refused = refused;
        self
    }

    /// The hint widget of the selected entry where it cannot be confirmed.
    #[must_use]
    pub fn refusal(&self) -> Option<&'static str> {
        self.refused.get(self.index).copied().flatten()
    }

    /// Reports a confirm of the selected entry, or nothing where the entry is refused: the
    /// original's press does nothing there, with no sound.
    fn confirm(&self, out: &mut Vec<Event>) {
        if self.refusal().is_none() && self.unavailable().is_none() {
            out.push(Event::Confirmed);
        }
    }

    /// Consumes this tick's presses and reports what they did.
    ///
    /// **Up/down wrap**, which is measured: the original's three-entry track
    /// list walked round with `down` alone lands back at `1/3` on the fourth
    /// press (`race-setup.md`). A screen that lists its entries ([`Self::fit`]) stops at the
    /// ends instead. Left/right move the livery and are inert on
    /// a circuit, where the original opens `Track Help` instead
    /// ([`help::Help`]). Cross or Start confirms; Back backs out; Help opens the overlay.
    pub fn update(&mut self, input: &mut Input) -> Vec<Event> {
        let mut out = Vec::new();
        if self.locked {
            // Cross and Back are reported; what they do to a hold is the session's.
            if input.take(Button::Cross) {
                out.push(Event::Confirmed);
            }
            if self.roles.take_back(input) {
                out.push(Event::Back);
            }
            return out;
        }
        if self.help_open {
            // The overlay closes on any of cross, triangle and circle: its own three `Redirect`s,
            // the same on both pressings. Back is one of them, so it closes the overlay and does
            // not leave the screen; the directions do nothing under it.
            let closed = [
                self.roles.help,
                Button::Cross,
                Button::Triangle,
                Button::Circle,
            ]
            .into_iter()
            .fold(false, |closed, button| input.take(button) | closed);
            if closed {
                self.help_open = false;
                out.push(Event::Help);
            }
            for direction in [Button::Up, Button::Down, Button::Left, Button::Right] {
                input.take(direction);
            }
            return out;
        }
        if self.help_available && self.roles.take_help(input) {
            self.help_open = true;
            out.push(Event::Help);
            return out;
        }
        let (next, previous, next_variant, previous_variant) = if self.across {
            (Button::Right, Button::Left, Button::Down, Button::Up)
        } else {
            (Button::Down, Button::Up, Button::Right, Button::Left)
        };
        for (button, step, vertical) in [
            (next, 1, false),
            (previous, -1, false),
            (next_variant, 1, true),
            (previous_variant, -1, true),
        ] {
            if !input.take(button) || (self.columns > 0 && self.step_gate > 0) {
                continue;
            }
            let moved = if vertical {
                self.step_vertical(step)
            } else {
                self.step_entry(step)
            };
            if self.columns > 0 && moved.is_some() {
                self.step_gate = STEP_COOLDOWN_FRAMES;
            }
            out.extend(moved);
        }
        // A pad step interrupts a fling; a coast's own steps come after.
        if !out.is_empty() {
            self.scroll.settle(&pointer::hex_extent());
        }
        out.extend(self.fold_pan());
        out.extend(self.settle_list());
        if input.take(Button::Cross) || input.take(Button::Start) {
            self.confirm(&mut out);
        }
        if self.roles.take_back(input) {
            out.push(Event::Back);
        }
        out
    }
}

/// Which face a widget's `font` role draws in, as a multiple of the menu
/// face's own size.
///
/// The menu renderer draws one face - the title's `menu` - and the disc's
/// selection screens author three roles on top of it: `Menu` for the name,
/// `default` for the stat rows and `small` for the footer. A role is drawn as
/// the menu face scaled by the ratio of the two faces' line heights, which
/// keeps every row at the height the disc states even though the glyphs are
/// the bigger face's. Measured at boot from the faces actually loaded, where
/// both are; see [`Layout::read`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceScales {
    /// `default` over `menu`.
    pub default: f32,
    /// `small` over `menu`.
    pub small: f32,
    /// Whether `default` text draws in a `Default`-role atlas of its own
    /// ([`oag_ui::frontend::Draw::FacedText`], native size, mixed case) rather
    /// than as the menu face scaled by [`Self::default`]. True on Pulse, where
    /// the renderer's face slot carries `pulse_text.fnt`.
    pub native_default: bool,
    /// The glyph-slot role whose atlas is the `small` face, when the renderer holds it
    /// ([`oag_title::MenuSkin::small_font`]): `small` text then draws in that atlas at its own
    /// size ([`Self::small`] is not applied), where otherwise it is the menu face scaled by
    /// [`Self::small`].
    pub small_role: Option<&'static str>,
}

impl Default for FaceScales {
    /// Pulse's own three faces: `menu` is 22 px tall, `small` 17 and
    /// `default` 13 (`docs/ui/menus-original.md`, `docs/formats/fnt.md`).
    fn default() -> Self {
        Self {
            default: 13.0 / 22.0,
            small: 17.0 / 22.0,
            native_default: false,
            small_role: None,
        }
    }
}

impl FaceScales {
    /// `default` over `menu` off the faces actually loaded. With no `menu` face it is `1.0` where
    /// the title's rows are the `default` face ([`oag_title::MenuSkin::default_face_is_row_face`]),
    /// and Pulse's measured ratio elsewhere.
    #[must_use]
    pub fn default_ratio(default_line: f32, menu_line: Option<f32>, is_row_face: bool) -> f32 {
        match menu_line {
            Some(menu) => default_line / menu,
            None if is_row_face => 1.0,
            None => Self::default().default,
        }
    }
}

/// The disc's own layout for one selection screen, with every string
/// already looked up.
#[derive(Debug, Clone)]
pub struct Layout {
    /// The screen title, resolved - `RB_TRACK_SEL` or `RC_SHIPSEL`.
    pub title: String,
    /// The screen's widgets at their screen positions.
    pub screen: Screen,
    /// Where the 3D preview goes, in the screen's own grid.
    ///
    /// **Ours.** Neither screen authors a widget for its preview - the
    /// original places each in code (`race-setup.md`) - so this is read off
    /// the capture instead: the craft fills the left of `Team Selection`
    /// between the arrows and the panel, and the circuit outline sits on
    /// `Track Creation`'s panel between the name block and the first stat
    /// row.
    pub preview: [f32; 4],
    /// The info panel's own rect - the `Infogradient` widget - which the
    /// name block and the counter are laid out against.
    pub panel: [f32; 4],
    pub faces: FaceScales,
    /// How much larger this screen's grid is than the PSP's, per axis -
    /// `[1, 1]` on the PSP, `[4/3, 448/272]` on the PS2. Every number this
    /// module measured off the PSP capture is multiplied by it.
    pub scale: [f32; 2],
    /// `Some(seat)` on one half of the shared two-person ship page ([`Self::read_split`]),
    /// whose craft takes its own `<Mode3D>` pose ([`Self::mode3d_model`]).
    pub split_half: Option<usize>,
    /// Wipeout HD/Fury's own widgets, on a layout [`hd::read`] built -
    /// `None` on every layout [`Self::read`] builds. Its presence is what
    /// sends [`draw_list`] and [`pointer::targets`] down HD's own path.
    pub hd: Option<Box<hd::TeamScreen>>,
    /// Wipeout HD/Fury's own `Track Creation`, on a layout
    /// [`hd::track::read`] built - `None` on every other. The track
    /// screen's counterpart to [`Self::hd`]; at most one is set.
    pub hd_track: Option<Box<hd::track::TrackScreen>>,
    /// The screen's Help overlay, read off the `Redirect` it authors to it on a face button -
    /// `None` on a layout that authors none ([`help::Help`]).
    pub help: Option<help::Help>,
    /// The scale the team's name draws at: `1.0`, the menu face as authored. A layout
    /// borrowed from the PS2 pressing for a smaller grid draws it smaller, as its stat
    /// rows are ([`borrow`]).
    pub name_scale: f32,
    /// How far apart a `<Menu>`'s rows sit, where the title measured it: Pure's
    /// `Main Menu`, chain screens and `Team Selection` all step 18 grid lines
    /// (`oag_title::FlowFiles::row_pitch`). `None` steps one line of the menu
    /// face, as the widget authors no pitch.
    pub entry_pitch: Option<f32>,
}

impl Layout {
    /// Whether this is one of Wipeout HD/Fury's own two selection screens,
    /// which share the footer's navigation legend.
    #[must_use]
    pub fn is_hd(&self) -> bool {
        self.hd.is_some() || self.hd_track.is_some()
    }
}

/// A circuit's length as the track screen's `Distance` row prints it: `%d` of the whole
/// number (`0x08a8491c`), and `--` (`0x08a84920`) for 0, which `0x088ede50` tests first.
#[must_use]
pub fn distance_text(length: f32) -> String {
    let whole = length as i32;
    if whole == 0 {
        "--".to_string()
    } else {
        whole.to_string()
    }
}

impl Layout {
    /// Sets the string of the screen's named text widgets from `strings`, one
    /// `(widget name, string id)` pair each: what the screen's class writes in code in
    /// place of the `idstring` its XML authors ([`oag_title::FrontEnd::track_label_overrides`]).
    /// An id the table does not hold leaves the authored string, and a name no widget
    /// carries changes nothing.
    pub fn override_labels(&mut self, pairs: &[(&str, &str)], strings: &StringTable) {
        for (name, id) in pairs {
            let Some(resolved) = strings.get(id) else {
                continue;
            };
            for text in &mut self.screen.texts {
                if text.name.as_deref() == Some(name) {
                    text.string = Some(resolved.to_string());
                }
            }
        }
    }

    /// Reads `Track Creation` or `Team Selection` off the parsed front-end
    /// XML, resolving every `idstring` through `strings`.
    ///
    /// `None` when the screen is not in `screens` at all - a title that does
    /// not author one, or a Pulse boot whose `Selection_Definition.xml`
    /// failed to load - which leaves the caller with no picker rather than
    /// an empty one.
    ///
    /// `grid` is the screen space the XML is authored in - the PSP's 480x272
    /// or the PS2's 640x448. The widgets carry their own positions either
    /// way; what it scales is the handful of numbers this module measured
    /// off the PSP capture rather than read out of a widget.
    #[must_use]
    pub fn read(
        screens: &Screens,
        kind: Kind,
        strings: &StringTable,
        faces: FaceScales,
        grid: [f32; 2],
    ) -> Option<Self> {
        // Two names for the track screen because the titles disagree and
        // neither is a guess: Pulse's own is "Track Creation", Pure's is
        // "Track Selection" (`docs/formats/race-setup.md`) - tried in order,
        // the same shape `oag_pulse::race::shield_entry_names` uses for a
        // title-divergent file name. Every title so far names its ship
        // screen "Team Selection" alike, so that one needs no list.
        let names: &[&str] = match kind {
            Kind::Track => &["Track Creation", "Track Selection"],
            Kind::Ship => &["Team Selection"],
        };
        let name = names.iter().find(|n| screens.by_name(n).is_some())?;
        let scale = [grid[0] / PSP_GRID[0], grid[1] / PSP_GRID[1]];
        let mut screen = screens.by_name(name)?.clone();
        strip_player_suffix(&mut screen);
        let help = help::Help::read(&screen, screens, strings, faces, grid);
        let mut layout = Self::from_screen(screen, name, kind, strings, faces, scale)?;
        layout.help = help;
        Some(layout)
    }

    /// The layout of one authored `screen`, already reduced to the widgets of
    /// the one picker it draws - [`Self::read`] for a whole screen, and
    /// [`Self::read_split`] for each half of one.
    fn from_screen(
        mut screen: Screen,
        name: &str,
        kind: Kind,
        strings: &StringTable,
        faces: FaceScales,
        scale: [f32; 2],
    ) -> Option<Self> {
        for text in &mut screen.texts {
            if let Some(id) = text.idstring.as_deref()
                && let Some(resolved) = strings.get(id)
            {
                text.string = Some(resolved.to_string());
            }
        }
        // The screen's own title is its one `Title`-face text - unnamed,
        // placed at the skin's `TitleXOffset`/`TitleYOffset` like every
        // other screen's, and drawn as chrome rather than as a body widget.
        let title = screen
            .texts
            .iter()
            .find(|text| is_title(text))
            .and_then(|text| text.string.clone())
            .unwrap_or_else(|| name.to_string());
        // `Infogradient` is the panel's own translucent backing, and the one
        // fill on either screen that carries a name.
        let panel = screen
            .fills
            .iter()
            .find(|fill| fill.name.as_deref() == Some("Infogradient"))
            .map_or(
                [
                    290.0 * scale[0],
                    25.0 * scale[1],
                    170.0 * scale[0],
                    200.0 * scale[1],
                ],
                |fill| {
                    [
                        fill.x,
                        fill.y,
                        fill.width.unwrap_or(170.0 * scale[0]),
                        fill.height.unwrap_or(200.0 * scale[1]),
                    ]
                },
            );
        // The first rule under the name block is the top of the stat rows;
        // the outline sits between the two. Measured on the capture at
        // panel y+40 to the first `line bg`, and the craft on the left
        // between the arrow column and the panel.
        let first_rule = screen
            .fills
            .iter()
            .filter(|fill| {
                fill.gradient.is_some()
                    && fill
                        .height
                        .is_some_and(|height| (height - 14.0 * scale[1]).abs() < 1.5)
            })
            .map(|fill| fill.y)
            .fold(f32::INFINITY, f32::min);
        let preview = match kind {
            Kind::Track => {
                // Under the tallest name block the panel authors - three
                // lines of the menu face from `Info Track 3.1`'s own `y` -
                // and above the first stat rule.
                let name_bottom = screen
                    .texts
                    .iter()
                    .filter(|text| {
                        text.name
                            .as_deref()
                            .is_some_and(|n| n.starts_with("Info Track "))
                    })
                    .map(|text| text.y)
                    .fold(panel[1], f32::max)
                    + 24.0 * scale[1];
                let bottom = if first_rule.is_finite() {
                    first_rule
                } else {
                    panel[1] + panel[3] * 0.6
                };
                [
                    panel[0],
                    name_bottom,
                    panel[2],
                    (bottom - name_bottom).max(1.0),
                ]
            }
            Kind::Ship => [
                10.0 * scale[0],
                40.0 * scale[1],
                panel[0] - 20.0 * scale[0],
                190.0 * scale[1],
            ],
        };
        Some(Self {
            title,
            screen,
            preview,
            panel,
            faces,
            scale,
            split_half: None,
            hd: None,
            hd_track: None,
            help: None,
            name_scale: 1.0,
            entry_pitch: None,
        })
    }

    /// The scale a widget's `font` role draws at in the menu face.
    fn face_scale(&self, font: &str) -> f32 {
        match font.to_ascii_lowercase().as_str() {
            "default" if self.faces.native_default => 1.0,
            "default" => self.faces.default,
            "small" if self.faces.small_role.is_some() => 1.0,
            "small" => self.faces.small,
            _ => 1.0,
        }
    }
}

/// The screen, as layers: the frame's backdrops, the title, and everything
/// the picker itself draws.
///
/// The same shape [`oag_ui::menu::draw_list`] returns for a menu page, so the
/// composition root composites both the same way. `sprites` answers where an
/// image's `src` sits in the sheet; an image the sheet does not hold is left
/// out rather than drawn as a box.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the same eight facts of a frame `menu::draw_list` takes, plus the sheet"
)]
pub fn draw_list(
    picker: &Picker,
    layout: &Layout,
    skin: &Skin,
    frame: &Frame,
    backdrop: Option<Picture>,
    race_behind: bool,
    sprites: &dyn Fn(&str) -> Option<Placed>,
    measure: &dyn Fn(&str) -> f32,
) -> Layers {
    let mut layers = Layers::behind(skin, frame, backdrop, race_behind);
    layers.push_title(skin, frame, layout.title.clone());
    // A showcase screen (Pulse's) draws its own `Help` prompt among its widgets; a listing
    // screen (Pure's) takes the frame's footer, and its rows must not be moved by it.
    layers.footer_in_body =
        layout.hd.is_none() && layout.hd_track.is_none() && layout.screen.menu.is_none();
    layers.body = match (layout.hd.as_deref(), layout.hd_track.as_deref()) {
        (Some(extra), _) => hd::body(picker, layout, extra, frame, sprites),
        (None, Some(extra)) => hd::track::body(picker, layout, extra, frame, sprites),
        (None, None) => {
            let mut body = body::body(picker, layout, skin, sprites, measure);
            body.extend(selected_arrow(picker, layout, skin, frame));
            if let Some(shown) = picker.list_window() {
                body.extend(frame.scroll_arrows_for(
                    shown.start,
                    shown.len(),
                    picker.entries().len(),
                ));
            }
            body
        }
    };
    layers
}

/// The frame's cursor arrow beside the selected entry of a listing screen (Pure's), at the
/// entry's own origin and scale. Nothing on a screen with no `<Menu>` (Pulse's) or a frame
/// with no `ArrowSelect`.
fn selected_arrow(picker: &Picker, layout: &Layout, skin: &Skin, frame: &Frame) -> Option<Draw> {
    let menu = layout.screen.menu.as_ref()?;
    picker.entries().get(picker.index())?;
    let (scale, pitch) = entry_geometry(layout, skin, menu);
    let slot = picker.index() - picker.list_window().map_or(0, |shown| shown.start);
    frame.select_arrow_at(menu.x, menu.y + slot as f32 * pitch, scale)
}

/// The entry list, on a screen that lists rather than shows one at a time.
///
/// **The two titles disagree on the shape of a selection screen.** Pulse
/// shows the *selected* entry alone, in named `<Text>` widgets its
/// `Selection_Definition.xml` authors (`Info Track 1.1`, `Info1`, the stat
/// bars) - so it has no `<Menu>` and this draws nothing. Pure authors one
/// `<Menu name="Track">` / `<Menu name="Team">` per screen and no named text
/// at all, and lists every entry down the left the way its own `Language
/// Selection` lists languages.
///
/// The widget states its own x, y, scale, colour and alignment; **it states
/// no row pitch**, so the step is one line of the widget's own font at the
/// widget's own scale - exactly the rule `oag_ui::frontend::draw`'s
/// `DisplayLanguages` block already infers for this same widget on this same
/// title, and deliberately not [`Skin::row_pitch`], which is a menu *page*'s
/// step and carries that page's leading and `MenuScale`. The selected row takes the title's own
/// measured selected ink and no highlight band: a real capture of Pure's
/// `Language Selection` has no band at all, and inventing one here would
/// contradict a measurement already in the tree.
///
/// Coordinates are the widget's own and are **not** put through
/// [`Layout::scale`]: that factor exists for this build's own constants, and
/// a screen's widgets already arrive in the grid being drawn in - which is
/// why the PS2 pressing's panel reads `387` where the PSP's reads `290`.
/// Every other widget in [`body`] follows the same rule.
///
/// A list longer than its viewport shows only [`Picker::list_window`]'s rows, the original's way
/// (`docs/ui/selection-screens.md`, "Pure's lists scroll").
fn entry_rows(picker: &Picker, layout: &Layout, skin: &Skin) -> Vec<Draw> {
    let Some(menu) = layout.screen.menu.as_ref() else {
        return Vec::new();
    };
    let (scale, pitch) = entry_geometry(layout, skin, menu);
    let align = Align::parse(&menu.align);
    // The title's own measured pair, not the widget's `color` attribute -
    // see `oag_ui::frontend::draw`'s `DisplayLanguages` block for why: on
    // Pure that attribute resolves to `TextColor`, which is the *selected*
    // row's ink, and using it for both loses the selection cue.
    let normal = skin.normal();
    let shown = picker.list_window().unwrap_or(0..picker.entries().len());
    picker.entries()[shown.clone()]
        .iter()
        .enumerate()
        .map(|(slot, entry)| {
            let at = shown.start + slot;
            let mut color = if at == picker.index() {
                skin.selected()
            } else {
                normal
            };
            color[3] *= picker.entry_alpha(at);
            Draw::Text {
                x: menu.x,
                y: menu.y + slot as f32 * pitch,
                scale,
                color,
                border: None,
                align,
                text: entry.label.clone(),
                wrap_width: None,
            }
        })
        .collect()
}

/// The string id of an entry's footer description on a listing screen: `Text->SCREEN->MENU->ID`,
/// the form Pure's chain screens read their rows' descriptions by
/// (`Text->Team Selection->Team->Feisar`, `Text->Track Selection->Track->Mandrashee` in its string
/// table). `None` for a screen with no `<Menu>` (Pulse's).
#[must_use]
pub fn description_key(layout: &Layout, id: &str) -> Option<String> {
    let menu = layout.screen.menu.as_ref()?;
    Some(format!("Text->{}->{}->{id}", layout.screen.name, menu.name))
}

/// The scale and row pitch a `<Menu>`'s entries are drawn and hit-tested at.
///
/// **The widget names no `font`, and the original draws its rows in the menu face**,
/// the same face and `MenuScale` as the chain screens before it (a PPSSPP capture
/// of Pure's `Team Selection`, 2026-10-29: rows 36.4 px apart in a 2x frame, 18.2
/// grid lines, the chain's own 18 measured 2026-10-12). So the face ratio of a
/// `font` role does not apply, and the step is [`Layout::entry_pitch`] where the
/// title measured one, else one line of the menu face.
pub(crate) fn entry_geometry(
    layout: &Layout,
    skin: &Skin,
    menu: &oag_ui::screen::Menu,
) -> (f32, f32) {
    let scale = menu.scale;
    let pitch = layout.entry_pitch.map_or_else(
        || skin.line_height() * scale,
        |measured| measured * layout.scale[1],
    );
    (scale, pitch)
}

/// The glyph role a widget's `font` asks for when it is the title's `Stats` face
/// ([`oag_ui::language::roles::STATS`]): the team panel's labels and values and a
/// circuit's record and length cells. A title that loads no such face draws the
/// `FacedText` in the primary atlas, exactly as the plain text it replaces.
pub(crate) fn stats_role(font: &str) -> Option<&'static str> {
    font.eq_ignore_ascii_case("stats")
        .then_some(oag_ui::language::roles::STATS)
}

/// A circuit's name split into the lines the panel has blocks for.
///
/// Greedy by word against the panel's inner width, capped at the three
/// lines `Info Track 3.x` authors. The two names the capture shows agree:
/// `Talon's Junction White` broke as three lines and `Moa Therma White` as
/// two, which is what a greedy wrap at the panel's 142 usable units in the
/// `Menu` face produces.
fn wrap_name(label: &str, layout: &Layout, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let inner = layout.panel[2] - 2.0 * 14.0 * layout.scale[0];
    let mut lines: Vec<String> = Vec::new();
    for word in label.split_whitespace() {
        let full = lines.len() == 3;
        match lines.last_mut() {
            Some(line) if full || measure(&format!("{line} {word}")) <= inner => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    if lines.is_empty() {
        lines.push(label.to_string());
    }
    lines
}

/// Drops the PS2's player index off every widget name.
///
/// The PS2 pressing authors `Team Selection` for split screen, so every
/// widget on it is `honey0`/`honey1`, `Speed Bar0`/`Speed Bar1` and so on -
/// one set per player - where the PSP's are bare (`docs/formats/race-setup.md`).
/// The one-player screen reads the `0` set under the PSP's own names; the `1`
/// set only exists on `Team SelectionSplit`, which [`Layout::read_split`]
/// reads, a half at a time, for a split-screen race box.
/// Keyed on the counter: a screen with a `honey0` and no `honey` is one
/// authored that way, and a screen with a bare `honey` (`Track Creation` on
/// both discs) is left alone, `Info Track 1.1` and `line bg10` included.
fn strip_player_suffix(screen: &mut Screen) {
    let suffixed = |name: &Option<String>, want: &str| {
        name.as_deref()
            .is_some_and(|n| n.len() == want.len() + 1 && n.starts_with(want) && n.ends_with('0'))
    };
    let has_counter = screen
        .texts
        .iter()
        .any(|text| suffixed(&text.name, "honey"));
    let has_bare = screen
        .texts
        .iter()
        .any(|text| text.name.as_deref() == Some("honey"));
    if !has_counter || has_bare {
        return;
    }
    let strip = |name: &mut Option<String>| {
        if let Some(n) = name
            && n.len() > 1
            && n.ends_with('0')
        {
            n.pop();
        }
    };
    screen
        .texts
        .iter_mut()
        .for_each(|text| strip(&mut text.name));
    screen
        .images
        .iter_mut()
        .for_each(|image| strip(&mut image.name));
    screen
        .fills
        .iter_mut()
        .for_each(|fill| strip(&mut fill.name));
}

/// Whether a widget is the screen's title: the one text in the `Title` face.
fn is_title(text: &Text) -> bool {
    text.font.eq_ignore_ascii_case("Title")
}

pub(crate) fn fill_draw(fill: &Fill) -> Draw {
    fill.draw()
}

/// An image widget's sheet sub-rect, for a caller drawing one outside this
/// module's own walk.
#[must_use]
pub fn image_uv(image: &Image, placed: Placed) -> [f32; 4] {
    placed.sheet_rect([
        image.u.unwrap_or(0.0),
        image.v.unwrap_or(0.0),
        image.texture_width.unwrap_or(placed.width as f32),
        image.texture_height.unwrap_or(placed.height as f32),
    ])
}

#[cfg(test)]
mod tests;

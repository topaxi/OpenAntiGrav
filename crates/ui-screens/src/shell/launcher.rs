//! The chooser itself: the rows a caller hands in, the cursor over them, the
//! input and the draw list. Finding images, adding files and Steam are the
//! caller's (`docs/ui/launcher.md`).

use oag_disc::Platform;
use oag_display::space::SCREEN;
use oag_gameplay::input::{Button, Input};
use oag_title::Title;
use oag_ui::frontend::{Align, Draw};
use oag_ui::hints::{Entry, Hint, Line, Press};

pub mod art;
mod baked;
pub mod button;
pub mod cards;
pub mod depth;
mod icons;
mod lettering;
pub mod package;
pub mod route;
pub mod steam;

/// One disc image the chooser offers.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// What to hand `oag_source::source::resolve`'s callers: the path, as a string.
    pub source: String,
    /// The file's own name, which is what a player recognises the row by.
    pub name: String,
    /// What the disc says it runs on, or [`Platform::Unknown`] if it says
    /// nothing.
    pub platform: Platform,
    /// The disc's serial, normalised. `None` on a source that carries none - an
    /// `oag-unpack` extract, or an image whose identity block would not read.
    pub serial: Option<String>,
    /// Whether it can be played, and if not, why not.
    pub state: State,
}

/// Whether a candidate is playable, and what to say when it is not.
#[derive(Debug, Clone)]
pub enum State {
    /// It opened, as this title.
    Playable(&'static Title),
    /// It did not open. The string is for the player, and names the fix when
    /// there is one to name.
    Unavailable(String),
    /// A `.vpk` whose compressed game archives have to be indexed once.
    /// Selecting the row does it ([`package`]).
    NeedsIndex {
        /// Inflated bytes to pass over.
        bytes: u64,
        /// Why the last try stopped.
        failed: Option<package::IndexFailure>,
    },
    /// A `.vpk` that cannot be played, said in the launcher's own words.
    Refused(package::Refusal),
}

impl Candidate {
    /// Whether the cursor may land on this row.
    #[must_use]
    pub fn is_playable(&self) -> bool {
        matches!(self.state, State::Playable(_))
    }

    /// The title this row opens as, or `None` when it did not open.
    #[must_use]
    pub fn playable(&self) -> Option<&'static Title> {
        match &self.state {
            State::Playable(title) => Some(title),
            State::Unavailable(_) | State::NeedsIndex { .. } | State::Refused(_) => None,
        }
    }

    /// Whether the cursor may land on this row: it plays, or it can be
    /// unlocked from here.
    #[must_use]
    pub fn is_selectable(&self) -> bool {
        matches!(self.state, State::Playable(_) | State::NeedsIndex { .. })
    }

    /// The title's name, or the reason it has none.
    #[must_use]
    pub fn title(&self) -> &str {
        match &self.state {
            State::Playable(title) => title.name,
            State::Unavailable(_) | State::Refused(_) => UNAVAILABLE,
            State::NeedsIndex { .. } => NEEDS_INDEX,
        }
    }

    /// The platform and serial, as one column.
    #[must_use]
    pub fn provenance(&self) -> String {
        match &self.serial {
            Some(serial) => format!("{} {serial}", self.platform),
            None => self.platform.to_string(),
        }
    }
}

/// What a row that will not open is headed instead of a title.
pub const UNAVAILABLE: &str = "WILL NOT OPEN";

/// What a compressed `.vpk` row is headed in the console's report.
const NEEDS_INDEX: &str = "NEEDS PREPARING";

/// Whether a run that named no source shows the chooser over these rows: with a
/// choice to make, when asked to (`forced`), and **always** when the one row
/// there is cannot be booted, since booting it would end the run before any
/// window. No rows is not a chooser; the not-found screen says that.
#[must_use]
pub fn shows_chooser(rows: &[Candidate], forced: bool) -> bool {
    rows.len() > 1 || (forced && !rows.is_empty()) || rows.iter().any(|row| !row.is_playable())
}

/// The long form of [`State::Unavailable`]'s reason, for the boot report.
///
/// `None` for a row that opened. Separate from what the screen draws because
/// stdout has no right edge: this is where the pointer into `docs/` goes, and
/// where a person reading a terminal gets the whole story rather than the
/// half that fits in 480 units.
#[must_use]
pub fn advice(row: &Candidate) -> Option<String> {
    let why = match &row.state {
        State::Unavailable(why) => why.clone(),
        // The file's own reason was logged as it was read; this is the row's line.
        State::Refused(_) | State::NeedsIndex { .. } => {
            let lines = Chooser::new(Vec::new()).package_lines(row);
            return Some(
                lines
                    .iter()
                    .map(|line| line.trim())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        State::Playable(_) => return None,
    };
    Some(format!("{} will not open: {why}", row.name))
}

/// Which build the corner of the screen names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Build {
    /// A release's version, empty for any other build.
    pub release: &'static str,
    /// The short commit hash.
    pub hash: &'static str,
    /// The commit's date, empty when unknown.
    pub date: &'static str,
}

/// The chooser: a list of candidates and a cursor over the playable ones.
#[derive(Debug)]
pub struct Chooser {
    rows: Vec<Candidate>,
    cursor: usize,
    /// What to say instead of a list when there is no disc image to list, from
    /// [`Self::not_found`]. `None` for an ordinary chooser.
    notice: Option<Vec<String>>,
    /// A file is being dragged over the window, not yet dropped.
    hovering: bool,
    /// The pointer rests on the version in the corner.
    build_hovered: bool,
    /// Screen pixels a grid unit covers ([`route::PIXELS`] on the desktop).
    art_pixels: f32,
    build: Build,
    /// The card view's state, `None` for the list.
    cards: Option<cards::Cards>,
    /// The `.vpk` indexing and its words.
    indexes: package::Indexes,
    /// The Steam action, `None` where there is no Steam.
    steam: Option<steam::SteamUi>,
    /// The caller's add button: its label's string id. `None` where there is none.
    add_button: Option<&'static str>,
    /// The cursor of keys and pad is on the add button, not on a game.
    on_button: bool,
    /// The add button was pressed, not yet taken by the caller.
    add_pressed: bool,
    /// The stereo depth's way from one focus to the next.
    depth: depth::Track,
}

impl Chooser {
    /// Takes a surveyed list, parking the cursor on the first playable row.
    ///
    /// A list with nothing playable in it is a real state - a folder of
    /// encrypted images - and it is left with the cursor at zero and
    /// [`Self::pick`] refusing. The screen still says what is there and why
    /// none of it works, which is the entire reason those rows are listed.
    #[must_use]
    pub fn new(rows: Vec<Candidate>) -> Self {
        let cursor = rows.iter().position(Candidate::is_selectable).unwrap_or(0);
        Self {
            rows,
            cursor,
            notice: None,
            hovering: false,
            build_hovered: false,
            art_pixels: route::PIXELS,
            build: Build::default(),
            cards: None,
            steam: None,
            indexes: package::Indexes::default(),
            add_button: None,
            on_button: false,
            add_pressed: false,
            depth: depth::Track::default(),
        }
    }

    /// A chooser with nothing to choose, which says why instead.
    ///
    /// For a build with no terminal to print `resolve`'s not-found message to
    /// (a phone): the same screen the chooser is drawn on carries the text, so a
    /// player is told what to do rather than shown a window that closes.
    #[must_use]
    pub fn not_found(notice: Vec<String>) -> Self {
        Self {
            notice: Some(notice),
            ..Self::new(Vec::new())
        }
    }

    /// Names `build` in the corner.
    #[must_use]
    pub fn with_build(mut self, build: Build) -> Self {
        self.build = build;
        self
    }

    /// The screen the art was rasterised for, which the draw must match (`art::build`).
    #[must_use]
    pub fn with_art_pixels(mut self, pixels: f32) -> Self {
        self.art_pixels = pixels;
        self
    }

    /// Offers a button under the games, labelled by the string `id`, for the caller to
    /// act on ([`Self::take_add_press`]).
    #[must_use]
    pub fn with_add_button(mut self, id: &'static str) -> Self {
        self.add_button = Some(id);
        self
    }

    /// The not-found text, when this is that screen.
    #[must_use]
    pub fn notice(&self) -> Option<&[String]> {
        self.notice.as_deref()
    }

    /// The rows, in the order they are drawn.
    #[must_use]
    pub fn rows(&self) -> &[Candidate] {
        &self.rows
    }

    /// Which row the cursor is on.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Puts the cursor on row `at`.
    pub fn set_cursor(&mut self, at: usize) {
        self.cursor = at;
    }

    /// Lists `row`: in the place of the row with the same source, else at the end,
    /// which ends the not-found screen. Returns where it is.
    pub fn upsert_row(&mut self, row: Candidate) -> usize {
        match self.rows.iter().position(|r| r.source == row.source) {
            Some(at) => {
                self.rows[at] = row;
                at
            }
            None => {
                self.rows.push(row);
                self.notice = None;
                self.rows.len() - 1
            }
        }
    }

    /// Whether anything here can be played.
    #[must_use]
    pub fn has_playable(&self) -> bool {
        self.rows.iter().any(Candidate::is_playable)
    }

    /// Whether the cursor has anywhere to go: a row that plays or can be
    /// unlocked.
    #[must_use]
    pub fn has_selectable(&self) -> bool {
        self.rows.iter().any(Candidate::is_selectable)
    }

    /// Whether a file is being dragged over the window, for the screen to say
    /// it will be used.
    pub fn set_hovering(&mut self, hovering: bool) {
        self.hovering = hovering;
    }

    /// Whether the add button was pressed since the last call.
    pub fn take_add_press(&mut self) -> bool {
        std::mem::take(&mut self.add_pressed)
    }

    /// Moves and selects, returning the source picked when one is.
    ///
    /// Edges are consumed the way [`oag_ui::menu::Menu::update`] consumes them,
    /// and for the same reason: one press is one press whichever device saw it,
    /// and a held key must not walk the list.
    pub fn update(&mut self, input: &mut Input, back: Button) -> Option<String> {
        self.tick_clock();
        let picked = self.update_screen(input, back);
        self.follow_clock(false);
        picked
    }

    /// One tick of the card look's clock, for a caller that takes a tick's input
    /// itself and then calls [`Self::follow_clock`].
    pub fn tick_clock(&mut self) {
        if let Some(cards) = &mut self.cards {
            cards.clock.step();
        }
        let count = if self.is_cards() {
            self.card_list().len()
        } else {
            self.rows.len()
        };
        let focus = self.depth_focus();
        self.depth.step(focus, count);
    }

    /// The card or, in the list, the row that stands in front in stereo 3D: none while the
    /// screen has a button, a note or a pass in front of the games.
    fn depth_focus(&self) -> Option<usize> {
        if self.notice.is_some()
            || self.add_button_focused()
            || self.indexing().is_some()
            || self.hovering
        {
            return None;
        }
        if self.is_cards() {
            let list = self.card_list();
            let focus = self.focused_card();
            list.get(focus)
                .is_some_and(|card| self.selectable_card(card))
                .then_some(focus)
        } else {
            self.rows
                .get(self.cursor)
                .is_some_and(Candidate::is_selectable)
                .then_some(self.cursor)
        }
    }

    fn update_screen(&mut self, input: &mut Input, back: Button) -> Option<String> {
        if self.indexing().is_some() {
            // Nothing else moves while the archive is written out.
            if input.take(back) {
                self.cancel_index();
            }
            return None;
        }
        if self.update_add_button(input) {
            return None;
        }
        if self.is_cards() {
            return self.update_cards(input);
        }
        if input.take(Button::Down)
            && !(self.cursor_is_last_selectable() && self.reach_add_button())
        {
            self.step(1);
        }
        if input.take(Button::Up) {
            self.step(-1);
        }

        let confirmed = input.take(Button::Cross) | input.take(Button::Start);
        if confirmed {
            if self.request_index() {
                return None;
            }
            self.pick()
        } else {
            None
        }
    }

    /// Consumes a tick of pointer input - see [`oag_ui::pointer`] - and
    /// returns the source picked when one is, on the same terms as
    /// [`Self::update`].
    ///
    /// **Ours**, like the screen. Hovering a playable row moves the cursor
    /// onto it, a click on one picks it, the wheel steps the cursor, and a
    /// row that will not open is not a target at all - the same rule
    /// [`Self::step`] applies, so the pointer cannot land the cursor where
    /// the d-pad refuses to. The rows are tested where [`Self::draw_list`] puts
    /// them: [`row_at`] is the one place that arithmetic is written.
    pub fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<String> {
        self.hover_build(pointer);
        let picked = self.pointer_screen(pointer);
        self.follow_clock(false);
        picked
    }

    /// Whether the pointer rests on the version in the corner, for a caller that
    /// takes a tick's pointer itself.
    pub fn hover_build(&mut self, pointer: &oag_ui::pointer::Pointer) {
        self.build_hovered = pointer
            .at
            .is_some_and(|at| cards::inside(at, self.build_target()));
    }

    fn pointer_screen(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<String> {
        if pointer.is_idle() {
            return None;
        }
        if let Some([x, y, w, h]) = self.cancel_target() {
            let hit = pointer
                .at
                .is_some_and(|(px, py)| px >= x && px < x + w && py >= y && py < y + h);
            if pointer.clicked && hit {
                self.cancel_index();
            }
            return None;
        }
        let open = self.open_card();
        if self.pointer_add_button(pointer) {
            return None;
        }
        if self.is_cards() {
            return self.pointer_cards(pointer, open);
        }
        if pointer.scroll != 0 {
            self.step(pointer.scroll.signum() as isize);
        }
        let row = pointer
            .at
            .and_then(|at| row_at(at, self.rows.len()))
            .filter(|&row| self.rows[row].is_selectable());
        if pointer.moved
            && let Some(row) = row
        {
            self.cursor = row;
        }
        if pointer.clicked
            && let Some(row) = row
        {
            self.cursor = row;
            if self.request_index() {
                return None;
            }
            return self.pick();
        }
        None
    }

    /// The source under the cursor, if it is one that can be played.
    #[must_use]
    pub fn pick(&self) -> Option<String> {
        self.rows
            .get(self.cursor)
            .filter(|row| row.is_playable())
            .map(|row| row.source.clone())
    }

    /// Moves the cursor to the next playable row in `direction`, wrapping.
    ///
    /// Rows that will not open are stepped over rather than landed on: a cursor
    /// that can sit on a row nothing will happen from is a screen that looks
    /// broken. Nothing playable at all leaves the cursor where it is rather
    /// than looping forever.
    fn step(&mut self, direction: isize) {
        let count = self.rows.len();
        if count == 0 || !self.has_selectable() {
            return;
        }

        let mut at = self.cursor;
        for _ in 0..count {
            at = at
                .wrapping_add_signed(direction)
                .wrapping_add(count)
                .rem_euclid(count);
            if self.rows[at].is_selectable() {
                self.cursor = at;
                return;
            }
        }
    }

    /// What the screen looks like: a heading, one line per candidate, and a footer.
    ///
    /// Drawn in the 480x272 grid every other screen of ours is authored in - this
    /// one has no source, so it has no source's grid to borrow, and the renderer's
    /// own default is the PSP's.
    #[must_use]
    pub fn draw_list(&self) -> Vec<Draw> {
        self.draw_list_layered().0
    }

    /// [`Self::draw_list`] with the draws that stand in front of the screen.
    #[must_use]
    pub fn draw_list_layered(&self) -> (Vec<Draw>, Vec<depth::Layer>) {
        let (mut out, layers) = self.list_draw();
        self.draw_cancel(&mut out);
        self.draw_add_button(&mut out);
        (self.with_drop_note(out, SCREEN.1 - 34.0), layers)
    }

    /// What the caller's stage draws: the cards, or [`Self::draw_list`]'s list.
    /// `sheet` is the one the caller built from the titles' art, which the list
    /// needs none of. The not-found text is the list's either way.
    #[must_use]
    pub fn draw(&self, sheet: &oag_hud::sprite::Sheet) -> Vec<Draw> {
        self.draw_layered(sheet).0
    }

    /// [`Self::draw`] with the draws that stand in front of the screen in stereo 3D.
    #[must_use]
    pub fn draw_layered(&self, sheet: &oag_hud::sprite::Sheet) -> (Vec<Draw>, Vec<depth::Layer>) {
        if let Some(out) = route::draw(self, sheet) {
            return out;
        }
        if self.is_cards() && self.notice().is_none() {
            // Under the heading: the foot of the screen is the captions'.
            let (mut out, layers) = self.draw_cards(sheet);
            self.draw_cancel(&mut out);
            self.draw_add_button(&mut out);
            return (self.with_drop_note(out, 24.0), layers);
        }
        self.draw_list_layered()
    }

    /// `out` with the note a file being dragged over the window gets, at `y`.
    #[must_use]
    pub fn with_drop_note(&self, mut out: Vec<Draw>, y: f32) -> Vec<Draw> {
        if self.hovering {
            out.push(text(
                if y < SCREEN.1 / 2.0 {
                    SCREEN.0 / 2.0
                } else {
                    MARGIN
                },
                y,
                1.0,
                SELECTED,
                &self.indexes.words.say("OAG_ADD_DROP_NOTE"),
            ));
        }
        out
    }

    fn list_draw(&self) -> (Vec<Draw>, Vec<depth::Layer>) {
        let mut layers = Vec::new();
        let mut out = vec![Draw::Fill {
            rect: [0.0, 0.0, SCREEN.0, SCREEN.1],
            color: BACKDROP,
        }];

        out.push(text(MARGIN, 24.0, 1.0, HEADING, "OPENANTIGRAV"));
        if let Some(notice) = self.notice() {
            out.push(text(
                MARGIN,
                40.0,
                1.0,
                UNAVAILABLE_COLOUR,
                "NO DISC IMAGE FOUND",
            ));
            for (index, line) in notice.iter().enumerate() {
                out.push(text(
                    MARGIN,
                    FIRST_ROW + index as f32 * ROW,
                    1.0,
                    TEXT,
                    line,
                ));
            }
            return (out, layers);
        }
        let words = &self.indexes.words;
        out.push(text(
            MARGIN,
            40.0,
            1.0,
            DIM,
            &words.say("OAG_LAUNCHER_SELECT_IMAGE"),
        ));

        let focus = self.depth_focus();
        for (index, row) in self.rows().iter().enumerate() {
            let start = out.len();
            let y = FIRST_ROW + index as f32 * ROW;
            let selected =
                index == self.cursor() && row.is_selectable() && !self.add_button_focused();
            let colour = if !row.is_selectable() {
                UNAVAILABLE_COLOUR
            } else if selected {
                SELECTED
            } else {
                TEXT
            };

            if selected {
                out.push(Draw::Fill {
                    rect: [MARGIN - 4.0, y - 2.0, SCREEN.0 - MARGIN * 2.0 + 8.0, ROW],
                    color: HIGHLIGHT,
                });
            }

            out.push(text(MARGIN, y, 1.0, colour, &self.row_title(row)));
            out.push(text(TITLE_COLUMN, y, 1.0, colour, &row.provenance()));
            out.push(text(NAME_COLUMN, y, 1.0, colour, &row.name));
            depth::push(
                &mut layers,
                start..out.len(),
                depth::ROW * self.depth.item(index, focus),
            );
        }

        // Why each unlistenable row will not open, under the list rather than on
        // it: they are sentences, the rows are a table, and the rows the cursor
        // cannot reach are the ones a player most needs a sentence for. One line
        // each, because two encrypted images have two different names.
        let mut note = FIRST_ROW + (self.rows().len() as f32 + 1.0) * ROW;
        for row in self.rows() {
            let why = match &row.state {
                State::Unavailable(why) => why.as_str(),
                State::Playable(_) => continue,
                State::NeedsIndex { .. } | State::Refused(_) => {
                    for line in self.package_lines(row) {
                        out.push(text(MARGIN, note, 1.0, UNAVAILABLE_COLOUR, &line));
                        note += ROW;
                    }
                    continue;
                }
            };
            out.push(text(
                MARGIN,
                note,
                1.0,
                UNAVAILABLE_COLOUR,
                &format!("{}: {why}", row.name),
            ));
            note += ROW;
        }

        // Always drawn, and at the bottom rather than after the notes: the keys are
        // what a player needs on the first frame, and a screen where they vanish as
        // soon as something is wrong is a screen that helps least when it matters.
        out.push(text(
            MARGIN,
            SCREEN.1 - 20.0,
            1.0,
            DIM,
            &oag_ui::hints::line_text(&hint_entries(words)),
        ));

        // Bottom right: the one screen every build shows before anything else can go wrong, which
        // makes it the answer to "which build is this" for a bug report.
        out.push(Draw::Text {
            x: SCREEN.0 - MARGIN,
            y: SCREEN.1 - 20.0,
            scale: 1.0,
            color: DIM,
            border: None,
            align: Align::Right,
            text: self.build_text(),
            wrap_width: None,
        });

        (out, layers)
    }

    /// What the corner says: under the pointer, a release's commit in the version's place.
    pub fn build_text(&self) -> String {
        build_label(self.build, self.build_hovered)
    }

    /// The letters kept free for [`Self::build_text`]: its longer form, so that nothing beside
    /// it moves when the pointer changes it.
    pub fn build_letters(&self) -> usize {
        [false, true]
            .map(|hovered| build_label(self.build, hovered).chars().count())
            .into_iter()
            .max()
            .unwrap_or_default()
    }

    /// The corner's text as a target, a little larger than its letters.
    fn build_target(&self) -> [f32; 4] {
        if let Some(rect) = self.route_build_target() {
            return rect;
        }
        let y = if self.is_cards() {
            12.0
        } else {
            SCREEN.1 - 20.0
        };
        let width = self.build_letters() as f32 * BUILD_ADVANCE;
        [SCREEN.0 - MARGIN - width, y - 3.0, width + 3.0, 14.0]
    }

    /// The key hints the draw list puts on screen: the footer's.
    #[must_use]
    pub fn hints(&self) -> Vec<Hint> {
        if self.notice().is_some() {
            return Vec::new();
        }
        let entries = self
            .card_hint_entries()
            .unwrap_or_else(|| hint_entries(&self.indexes.words));
        let steam = self.steam_hint().filter(|_| !self.steam_message_shown());
        let place = |x, y, align, scale| route::HintLine { x, y, align, scale };
        let (footer, offer) = match self.route_screen() {
            Some((_, layout)) => (layout.footer, layout.steam),
            None => (
                place(MARGIN, SCREEN.1 - 20.0, Align::Left, 1.0),
                place(SCREEN.0 - MARGIN, 24.0, Align::Right, 1.0),
            ),
        };
        let lines = [
            (Some(entries.as_slice()), footer),
            (steam.as_deref(), offer),
        ];
        lines
            .into_iter()
            .filter_map(|(entries, at)| {
                let line = Line {
                    entries: entries?,
                    x: at.x,
                    y: at.y,
                    align: at.align,
                    height: HINT_HEIGHT * at.scale,
                };
                Some(oag_ui::hints::legend(
                    oag_ui::font::builtin(),
                    at.scale,
                    &[line],
                ))
            })
            .flatten()
            .collect()
    }
}

/// Which build this is: a release's version, or its commit under the pointer; any other build's
/// commit and its date.
pub fn build_label(build: Build, hovered: bool) -> String {
    let Build {
        release,
        hash,
        date,
    } = build;
    match (release.is_empty(), hovered) {
        (false, false) => release.to_string(),
        (false, true) => hash.to_string(),
        (true, _) if date.is_empty() => hash.to_string(),
        (true, _) => format!("{hash} {date}"),
    }
}

/// Which row a point is over: the band the list highlights the selected row
/// with, from `FIRST_ROW` down at `ROW` a step and the margin's width across.
pub fn row_at(at: (f32, f32), count: usize) -> Option<usize> {
    oag_ui::pointer::row_at(
        at,
        MARGIN - 4.0,
        SCREEN.0 - MARGIN * 2.0 + 8.0,
        FIRST_ROW - 2.0,
        ROW,
        count,
    )
}

/// One line of text, left aligned, with no border.
pub fn text(x: f32, y: f32, scale: f32, color: [f32; 4], body: &str) -> Draw {
    Draw::Text {
        x,
        y,
        scale,
        color,
        border: None,
        align: Align::Left,
        text: body.to_string(),
        wrap_width: None,
    }
}

/// Where the list starts, and how far apart its rows are.
pub const MARGIN: f32 = 16.0;
/// About a letter's width in the corner's text, for its target alone.
const BUILD_ADVANCE: f32 = 6.0;
pub const FIRST_ROW: f32 = 64.0;
pub const ROW: f32 = 14.0;
/// Where the platform-and-serial column starts, and the file name after it.
///
/// **Wide enough for `oag_omega::TITLE.name`**, the longest of the five at 25
/// characters (150 units in the engine's own 5x7 face) against Wipeout HD's
/// 10 - `title_and_provenance_columns_do_not_overlap_their_neighbour` in this
/// module's tests is what caught the overlap a narrower column left when
/// Omega's row first landed here, and what would catch it again.
pub const TITLE_COLUMN: f32 = 176.0;
pub const NAME_COLUMN: f32 = 280.0;

pub const BACKDROP: [f32; 4] = [0.02, 0.03, 0.06, 1.0];
pub const HIGHLIGHT: [f32; 4] = [0.16, 0.36, 0.62, 1.0];
pub const HEADING: [f32; 4] = [0.92, 0.95, 1.0, 1.0];
pub const TEXT: [f32; 4] = [0.72, 0.78, 0.86, 1.0];
pub const SELECTED: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub const DIM: [f32; 4] = [0.48, 0.53, 0.60, 1.0];
pub const UNAVAILABLE_COLOUR: [f32; 4] = [0.55, 0.36, 0.36, 1.0];

/// How tall a footer hint is: the engine's own 5x7 face is 7 rows at scale 1, and a row of
/// the list is [`ROW`].
const HINT_HEIGHT: f32 = ROW;

/// The list's footer keys: ENTER and X start the row under the cursor (the cross), ESCAPE quits.
pub fn hint_entries(words: &package::Words) -> Vec<Entry> {
    vec![
        Entry::new(None, words.say("OAG_LAUNCHER_UP_DOWN")),
        Entry::button(Button::Cross, words.say("OAG_LAUNCHER_START")).after("   "),
        Entry::new(Some(Press::Escape), words.say("OAG_LAUNCHER_QUIT")).after("   "),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_finds_the_version_where_it_is_drawn() {
        let row = Candidate {
            source: "data/images/a.chd".into(),
            name: "a.chd".into(),
            platform: Platform::Psp,
            serial: None,
            state: State::Playable(oag_pulse::TITLE),
        };
        let mut chooser = Chooser::new(vec![row]).with_build(Build {
            release: "",
            hash: "abc1234",
            date: "2026-12-24",
        });
        let expected = chooser.build_text();
        let (x, y) = chooser
            .draw_list()
            .iter()
            .find_map(|draw| match draw {
                Draw::Text { x, y, text, .. } if *text == expected => Some((*x, *y)),
                _ => None,
            })
            .expect("the build is drawn");
        for (at, on) in [
            (Some((x - 4.0, y + 4.0)), true),
            (Some((x - 4.0, y - 40.0)), false),
            (Some((x - 4.0, y + 4.0)), true),
            (None, false),
        ] {
            chooser.pointer(&oag_ui::pointer::Pointer {
                at,
                ..Default::default()
            });
            assert_eq!(chooser.build_hovered, on, "{at:?}");
        }
    }
}

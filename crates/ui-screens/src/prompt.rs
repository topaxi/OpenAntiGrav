//! Modal overlays over the menus: an on-screen [`Keyboard`], a yes/no
//! [`Confirm`], and [`message_draw`] for a status line neither of those two
//! fit - see its own doc for why a third shape exists. [`axis_preview_draw`]
//! is the odd one out: not modal at all, and documented on itself for why.
//!
//! Like [`oag_ui::menu`], this holds no GPU handles, opens no files and reads
//! no clock. It takes an [`Input`] snapshot in and emits an [`Outcome`] and a
//! list of [`Draw`]s out, both plain data, so every one of it can be driven
//! headlessly in a unit test - see `docs/architecture/workspace-layout.md`.
//!
//! # Why a keyboard exists here at all
//!
//! Nothing in this project could accept typed text before this module. The
//! whole menu layer is rows and abstract buttons, so a feature that needs a
//! *name* - renaming a pilot, and eventually a profile, a replay or a saved
//! setup - had no way to ask for one. A physical keyboard is not the answer
//! on its own: `oag_input` maps real devices onto an abstract button layer
//! precisely so a pad works everywhere a keyboard does, and a text field only
//! a keyboard can fill would be the first thing in the build that a pad
//! cannot reach.
//!
//! So this is **pad-first**: a grid of keys stepped with the d-pad, typed with
//! Cross, deleted with Square, accepted with Start or the grid's own accept
//! key, cancelled with Circle. A desk keyboard types into it directly as well
//! - that is the binary's own `typing` module, which turns a raw key event
//!   into an [`Edit`] and is deliberately a separate, testable decision from
//!   this model, the same way `rebind` is separate from the CONTROLS page.
//!
//! # Nothing here is recovered, and that was checked rather than assumed
//!
//! **The layout below is ours: chosen, not measured, and carries no
//! confidence score.** What the disc was searched for, and what turned up,
//! matters more than the conclusion:
//!
//! - **No keyboard layout and no key glyphs, anywhere on Pulse.** Nothing to
//!   recover, so nothing was.
//! - **The `sceUtilityOsk` hypothesis is refuted, not confirmed.** All four
//!   of the firmware on-screen keyboard's NIDs are *absent* from both Pulse
//!   executables, while `MsgDialog`, `Savedata` and `Netconf` are present -
//!   so Pulse does not hand text entry to the system either. (Wipeout Pure is
//!   the opposite and does link it.)
//! - **Pulse authors its own text-entry screen, and it is not a keyboard.**
//!   A `<TagInput>` widget: a row of character cells the player scrolls one
//!   glyph at a time, with an alphabet held in the executable.
//!
//! So why does a grid still exist at all, now that `oag_ui_screens::tag_entry` plays
//! that widget? **Because the authored alphabet cannot spell every pilot
//! name.** `crate::pilots::check_name` allows lowercase, digits, `-` and
//! `_`; the disc's 70-character alphabet has no `_` at all, and a longer
//! name than the authored `length` (10) never fits either. RENAME opens
//! `TagEntry` only when the alphabet - filtered live through
//! [`accepts`] - already covers every glyph the current name holds;
//! otherwise this grid, unchanged. See `docs/formats/fexml.md`'s
//! `TagInput` section for the gate and `session::pilot_editor::Session::tag_entry_for_rename`
//! for where it runs.
//!
//! # Every label is passed in, already resolved
//!
//! [`Labels`] and [`ConfirmLabels`] are plain `String`s the caller has already
//! looked up in its own [`StringTable`](oag_ui::language::StringTable). This
//! module holds no table and no literal English of its own beyond the key
//! glyphs, which are the characters a name may contain and are not language.
//! It is the same seam [`oag_ui::menu::Choice::labelled`] draws - what a row
//! *stores* against what it *shows* - one layer up.

pub mod hints;

use oag_gameplay::input::{Button, Input};
use oag_ui::frontend::{Align, Draw};
use oag_ui::menu::nav::{Dir, Nav};
use oag_ui::menu::{Menu, Skin};

/// The navigation sounds a prompt called for since they were last taken, the
/// way [`Menu::take_nav`] is for a menu: the model logs, the composition root
/// plays whichever cue the title's front-end bank carries.
///
/// What each prompt logs is on the prompt: `TagEntry` is Pulse's own widget and
/// its cues are measured (`docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`,
/// "Text entry and dialogs"); [`Keyboard`] and [`Confirm`] have no counterpart
/// on the disc, so theirs mirror it and are chosen, not measured.
#[derive(Debug, Clone, Default)]
pub struct NavLog(Vec<Nav>);

impl NavLog {
    /// Logs one cue.
    pub(crate) fn push(&mut self, nav: Nav) {
        self.0.push(nav);
    }

    /// The cues logged since the last call, oldest first.
    #[must_use]
    pub fn take(&mut self) -> Vec<Nav> {
        std::mem::take(&mut self.0)
    }
}

/// What a prompt did on a tick.
///
/// Deliberately carries no payload: what was typed is [`Keyboard::text`], read
/// off the model the caller already holds. A payload here would be a second
/// copy of the buffer, which is the mistake `session/pilot_editor.rs`'s own
/// module doc explains at length for the pilot rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Still on screen; nothing to do.
    Pending,
    /// The player accepted. Read [`Keyboard::text`] or take [`Confirm`]'s yes.
    Accepted,
    /// The player backed out. Change nothing.
    Cancelled,
}

/// One cell of the [`Keyboard`]'s grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Types this character.
    Char(char),
    /// Removes the last character typed.
    Delete,
    /// Finishes, the same as Start.
    Accept,
}

/// The characters the grid offers, in the order they are laid out.
///
/// **Exactly the set `crate::pilots::check_name` allows**, which is the
/// point: a grid that offered a space or a slash would be offering a key that
/// makes the name it is building invalid, and a player would find that out
/// only on pressing accept. It is not a claim that every future caller wants
/// the same set - when one wants uppercase or punctuation this becomes a
/// parameter, and it is cheap to make one then rather than to guess now.
const KEYS: &str = "abcdefghijklmnopqrstuvwxyz0123456789-_";

/// The alphabet of an address: digits, the dot and the hyphen and the letters a host name is
/// made of, then the colon of a port and of an IPv6 literal and the brackets that set one off
/// (`[::1]:60000`). 41 characters, so with the two special keys the grid is five rows where a
/// pilot's is four. **Ours, chosen**: LAN play's manual address entry and the online lobby's
/// ([`Keyboard::with_keys`]).
pub const ADDRESS_KEYS: &str = "0123456789.-abcdefghijklmnopqrstuvwxyz:[]";

/// How many cells a row of the grid holds.
///
/// **Chosen, not measured.** Ten by ten-times-four arithmetic: [`KEYS`] is 38
/// characters and the two special keys make 40, which is four full rows of ten
/// with nothing left ragged. Ten cells also still fit across the 480-wide
/// screen at the measured menu scale with room for a 3-character label in the
/// widest of them.
pub const COLUMNS: usize = 10;

/// Every cell, characters first and the two special keys last.
pub const CELLS: usize = KEYS.len() + 2;

/// How many rows of [`COLUMNS`] the default grid has.
#[cfg(test)]
const GRID_ROWS: usize = CELLS.div_ceil(COLUMNS);

/// What the cell at `index` does.
#[must_use]
pub fn key_at(index: usize) -> Key {
    match KEYS.chars().nth(index) {
        Some(c) => Key::Char(c),
        None if index == KEYS.len() => Key::Delete,
        _ => Key::Accept,
    }
}

/// Whether `c` is a character the grid offers, and so one a desk keyboard may
/// type into the buffer.
///
/// **The one place the two input paths agree.** Without this the grid would
/// offer one set and a real keyboard another, and a name typed at the desk
/// could be one the pad could never have produced - or one
/// `crate::pilots::check_name` refuses.
#[must_use]
pub fn accepts(c: char) -> bool {
    KEYS.contains(c)
}

/// The text a [`Keyboard`] draws that is not a key: already resolved, never
/// looked up here. See this module's own doc.
#[derive(Debug, Clone, Default)]
pub struct Labels {
    /// What is being named - "RENAME PILOT".
    pub title: String,
    /// The delete key's own label.
    pub delete: String,
    /// The accept key's own label.
    pub accept: String,
    /// One line under the grid saying which button does what. Drawn only when
    /// it is not empty, so a caller with nothing to say says nothing.
    pub hint: String,
}

/// An on-screen keyboard: a grid of keys, a buffer, and a note.
///
/// Reusable by construction - it knows nothing about pilots, or about what the
/// text it is building will be used for. See this module's doc.
#[derive(Debug, Clone)]
pub struct Keyboard {
    /// The buttons that back out and open help, see [`Self::set_roles`].
    roles: oag_ui::roles::Roles,
    /// The word on the way out a finger taps, empty where none is drawn.
    back_word: String,
    labels: Labels,
    text: String,
    /// A live remark about what is currently typed - "this replaces the
    /// built-in". Set from outside every tick, because whether there is
    /// anything to say depends on what the text *means*, which is exactly what
    /// this type does not know.
    note: Option<String>,
    /// How many characters the buffer may hold.
    limit: usize,
    /// Which cell the cursor is on, indexing [`Self::key`].
    cell: usize,
    /// The characters the grid offers, in order; [`KEYS`] unless set by [`Self::with_keys`].
    keys: &'static str,
    navs: NavLog,
}

impl Keyboard {
    /// The buttons this screen backs out on, from `oag_title::Title::menu_buttons`.
    pub fn set_roles(&mut self, roles: oag_ui::roles::Roles) {
        self.roles = roles;
    }

    /// A keyboard opened on `initial`, holding at most `limit` characters.
    ///
    /// `initial` is **not** filtered against [`KEYS`]: what a caller seeds it
    /// with is that caller's business, and silently dropping characters from a
    /// name a player is looking at would be worse than showing them a name
    /// they must now edit. It *is* truncated to `limit`, because a buffer over
    /// its own limit could never be got back under one except by deleting.
    #[must_use]
    pub fn new(labels: Labels, initial: &str, limit: usize) -> Self {
        Self::with_keys(labels, initial, limit, KEYS)
    }

    /// [`Self::new`] over another alphabet of characters, [`ADDRESS_KEYS`] for an address.
    /// The two special keys follow the characters, whatever their number.
    #[must_use]
    pub fn with_keys(labels: Labels, initial: &str, limit: usize, keys: &'static str) -> Self {
        Self {
            roles: oag_ui::roles::Roles::default(),
            back_word: String::new(),
            labels,
            text: initial.chars().take(limit).collect(),
            note: None,
            limit: limit.max(1),
            cell: 0,
            keys,
            navs: NavLog::default(),
        }
    }

    /// The sounds the grid called for since the last call. **Chosen, not
    /// measured**: Pulse has no keyboard, so the grid borrows its `TagInput`'s
    /// cues - a cursor step plays `UPDOWN`, a character typed or deleted
    /// `LEFTRIGHT` (that widget's advance and step back), a refused one (the
    /// buffer full or empty) `DECLINE`, accept `ACCEPT`, cancel `DECLINE`.
    #[must_use]
    pub fn take_nav(&mut self) -> Vec<Nav> {
        self.navs.take()
    }

    /// Whether `c` is a character this grid offers: what a desk key may type into it.
    #[must_use]
    pub fn accepts(&self, c: char) -> bool {
        self.keys.contains(c)
    }

    /// How many cells the grid has: the characters and the two special keys.
    fn cells(&self) -> usize {
        self.keys.len() + 2
    }

    /// How many rows of [`COLUMNS`] the grid has.
    fn grid_rows(&self) -> usize {
        self.cells().div_ceil(COLUMNS)
    }

    /// What the cell at `index` does.
    fn key(&self, index: usize) -> Key {
        match self.keys.chars().nth(index) {
            Some(c) => Key::Char(c),
            None if index == self.keys.len() => Key::Delete,
            _ => Key::Accept,
        }
    }

    /// What has been typed so far.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets, or clears, the live remark drawn under the buffer.
    ///
    /// Called every tick by whoever knows what the text means. Cheap, and
    /// deliberately not a callback: a closure here would have to borrow the
    /// caller's own state for as long as the prompt was open.
    pub fn set_note(&mut self, note: Option<String>) {
        self.note = note;
    }

    /// The cell the cursor is on, for a test and for the draw list.
    #[must_use]
    pub fn selected(&self) -> Key {
        self.key(self.cell)
    }

    /// Applies one edit, from the grid or from a desk keyboard alike.
    ///
    /// Public because the binary's own `typing` module produces exactly this
    /// from a raw key event: one place decides what an edit *is*, and two
    /// devices may say one happened.
    pub fn edit(&mut self, edit: Edit) {
        match edit {
            Edit::Type(c) => {
                if self.text.chars().count() < self.limit {
                    self.text.push(c);
                    self.navs.push(Nav::Stepped(Some(Dir::Right)));
                } else {
                    self.navs.push(Nav::Decline);
                }
            }
            Edit::Delete => {
                if self.text.pop().is_some() {
                    self.navs.push(Nav::Stepped(Some(Dir::Left)));
                } else {
                    self.navs.push(Nav::Decline);
                }
            }
        }
    }

    /// Consumes a tick of input and says what happened.
    ///
    /// **Every button is taken as an edge**, exactly as
    /// [`oag_ui::menu::Menu::update`] does and for a sharper version of the
    /// same reason: the Cross that opened this prompt and the Cross that
    /// closes it are one press each, and a prompt that only *peeked* would
    /// accept on the very edge that opened it and reopen forever.
    pub fn update(&mut self, input: &mut Input) -> Outcome {
        let (mut row, mut column) = (self.cell / COLUMNS, self.cell % COLUMNS);
        if input.take(Button::Right) {
            column = (column + 1) % COLUMNS;
            self.navs.push(Nav::Moved(Some(Dir::Right)));
        }
        if input.take(Button::Left) {
            column = (column + COLUMNS - 1) % COLUMNS;
            self.navs.push(Nav::Moved(Some(Dir::Left)));
        }
        if input.take(Button::Down) {
            row = (row + 1) % self.grid_rows();
            self.navs.push(Nav::Moved(Some(Dir::Down)));
        }
        if input.take(Button::Up) {
            row = (row + self.grid_rows() - 1) % self.grid_rows();
            self.navs.push(Nav::Moved(Some(Dir::Up)));
        }
        // A grid whose last row is short would otherwise let the cursor land
        // on a cell that is not there. `CELLS` is a whole number of rows
        // today, so this is the guard that keeps changing `KEYS` from being a
        // panic rather than a ragged bottom row.
        self.cell = (row * COLUMNS + column).min(self.cells() - 1);

        // A pad shortcut for the key the cursor would otherwise have to travel
        // to. Ours, and the one convenience worth having: deleting a typo is
        // the most repeated action on any on-screen keyboard, and making it a
        // round trip across the grid every time is what makes one tedious.
        if input.take(Button::Square) {
            self.edit(Edit::Delete);
        }
        if self.roles.take_back(input) {
            return self.cancel();
        }
        // Start accepts wherever the cursor is, the same shorthand
        // `Menu::update` gives it for activating a row.
        if input.take(Button::Start) {
            return self.accept();
        }
        if input.take(Button::Cross) {
            match self.selected() {
                Key::Char(c) => self.edit(Edit::Type(c)),
                Key::Delete => self.edit(Edit::Delete),
                Key::Accept => return self.accept(),
            }
        }
        Outcome::Pending
    }

    /// Consumes a tick of pointer input - see [`oag_ui::pointer`] - and says
    /// what happened, on the same [`Outcome`] terms as [`Self::update`].
    ///
    /// **Ours.** A click on a cell is a move onto it and a press of it, one
    /// gesture, so a finger can type on the grid without a cursor to steer
    /// first. Hovering a cell moves the cursor onto it, so a mouse sees which
    /// key it is over before pressing. The secondary button cancels, as
    /// circle does. Nothing else - the buffer, the note, the hint - is a
    /// target, and a click on the scrim behind the panel is ignored rather
    /// than read as a cancel: a stray click must not throw a name away.
    ///
    /// `skin` is the one the prompt is drawn with, so the cells are tested
    /// where [`Self::draw`] just put them: [`Grid`] is the one place the
    /// arithmetic is written.
    pub fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer, skin: &Skin) -> Outcome {
        if pointer.is_idle() {
            return Outcome::Pending;
        }
        if pointer.back || crate::touch_back::tapped(&self.back_word, pointer, skin) {
            return self.cancel();
        }
        let Some(at) = pointer.at else {
            return Outcome::Pending;
        };
        let cell = self.grid(skin).cell_at(at, self.cells());
        if pointer.moved
            && let Some(cell) = cell
        {
            self.land_on(cell);
        }
        if pointer.clicked
            && let Some(cell) = cell
        {
            self.land_on(cell);
            match self.selected() {
                Key::Char(c) => self.edit(Edit::Type(c)),
                Key::Delete => self.edit(Edit::Delete),
                Key::Accept => return self.accept(),
            }
        }
        Outcome::Pending
    }

    /// Puts the cursor on `cell`, logging the step only when it moved, so a
    /// pointer resting on a key is not a cue per event.
    fn land_on(&mut self, cell: usize) {
        if cell != self.cell {
            self.navs.push(Nav::Moved(None));
        }
        self.cell = cell;
    }

    fn accept(&mut self) -> Outcome {
        self.navs.push(Nav::Accept);
        Outcome::Accepted
    }

    fn cancel(&mut self) -> Outcome {
        self.navs.push(Nav::Decline);
        Outcome::Cancelled
    }

    /// Draws a way out for a finger saying `word` ([`crate::touch_back`]); empty takes it away.
    pub fn set_back_word(&mut self, word: &str) {
        word.clone_into(&mut self.back_word);
    }

    /// Replaces the hint line under the grid.
    pub fn set_hint(&mut self, hint: String) {
        self.labels.hint = hint;
    }

    /// The hint line under the grid, as [`Self::draw`] draws it.
    #[must_use]
    pub fn hint(&self) -> &str {
        &self.labels.hint
    }

    /// Where [`Self::draw`] puts the hint line on `skin`, which the hints of its entries are
    /// laid over (`oag_ui::hints::legend_wrapped`).
    #[must_use]
    pub fn hint_place(skin: &Skin) -> oag_ui::hints::Wrapped {
        let panel = Panel::new(skin);
        oag_ui::hints::Wrapped {
            x: panel.text_x,
            y: panel.bottom() - panel.line * 1.4,
            scale: panel.scale * 0.6,
            width: panel.text_width,
        }
    }

    /// The grid as [`Self::draw`] lays it out on `skin`: rows at their own pitch, closed
    /// up where an alphabet has more of them than fit above the hint line.
    fn grid(&self, skin: &Skin) -> Grid {
        let panel = Panel::new(skin);
        // The buffer's line, then the note's: **reserved whether or not a note is
        // drawn, and by enough for two wrapped lines of one**, so a note never lands
        // on the top row and the grid does not jump when one appears mid-typing.
        let y = panel.body_y + panel.line * 1.3 + panel.line * NOTE_ROOM;
        let room = Self::hint_place(skin).y - y;
        let pitch = if skin.touch_rows() {
            (skin.space().size.1 * TOUCH_KEY).max(panel.line * KEY_PITCH)
        } else {
            panel.line * KEY_PITCH
        };
        Grid::new(&panel, y, pitch.min(room / self.grid_rows() as f32))
    }

    /// What this looks like, over whatever is already on screen.
    ///
    /// `skin` is where every colour and the row pitch come from, the same way
    /// `oag_ui::menu::rows` reads them, so a title with a taller face gets a
    /// taller keyboard rather than one drawn at PSP numbers on an HD screen.
    /// The *arrangement* is this module's own and is marked as such
    /// throughout.
    #[must_use]
    pub fn draw(&self, skin: &Skin) -> Vec<Draw> {
        let panel = Panel::new(skin);
        let mut out = panel.frame(&self.labels.title);

        let line = panel.line;
        // The buffer, drawn larger than a row because it is the one thing on
        // this screen the player is actually building.
        let mut y = panel.body_y;
        // A caret, so an empty buffer is visibly empty rather than
        // indistinguishable from a missing one.
        let buffer: Vec<char> = format!("{}_", self.text).chars().collect();
        let lines = buffer_lines(&buffer);
        for (n, line_text) in lines.iter().enumerate() {
            out.push(Draw::Text {
                x: panel.text_x,
                y: y + line * BUFFER_LINE_PITCH * n as f32,
                scale: panel.scale
                    * if lines.len() == 1 {
                        1.4
                    } else {
                        SPLIT_BUFFER_SCALE
                    },
                color: skin.selected(),
                border: None,
                align: Align::Left,
                text: line_text.clone(),
                wrap_width: None,
            });
        }
        // The note sits under the last line of the buffer, so a split one pushes it down.
        y += line
            * if lines.len() == 1 {
                1.3
            } else {
                SPLIT_NOTE_DROP
            };
        if let Some(note) = &self.note {
            out.push(Draw::Text {
                x: panel.text_x,
                y,
                scale: panel.scale * NOTE_SCALE,
                color: NOTE,
                border: None,
                align: Align::Left,
                text: note.clone(),
                wrap_width: Some(panel.text_width),
            });
        }
        let grid = self.grid(skin);
        let (cell_w, cell_h) = (grid.cell_w, grid.cell_h);
        // A closed-up grid's keys are drawn smaller with it; a finger's taller one keeps them
        // and centres them in the cell.
        let base = cell_h.min(line * KEY_PITCH);
        let closed = base / (line * KEY_PITCH);
        for index in 0..self.cells() {
            let [x, top, _, _] = grid.cell(index);
            let selected = index == self.cell;
            if selected {
                // **A box, not a brightened glyph - chosen, not measured.**
                // `menu::rows` deliberately draws no fill behind the selected
                // row, because a capture of the original shows none and a
                // column of seven rows reads fine on brightness alone. Forty
                // cells in a grid do not: finding the one brighter glyph among
                // them is a search, and a box is the cheapest thing that makes
                // it a glance. Nothing on the disc is being contradicted here,
                // because the disc has no grid.
                out.push(Draw::Fill {
                    rect: [x, top, cell_w - 2.0, cell_h - 2.0],
                    color: CURSOR,
                });
            }
            let label = match self.key(index) {
                Key::Char(c) => c.to_string(),
                Key::Delete => self.labels.delete.clone(),
                Key::Accept => self.labels.accept.clone(),
            };
            // A special key's word longer than a cell's three letters (German `ENTF` beside
            // `OK`) is drawn smaller by the difference.
            let fit = (KEY_GLYPHS / label.chars().count().max(1) as f32).min(1.0);
            out.push(Draw::Text {
                x: x + cell_w * 0.5,
                y: top + (cell_h - base) * 0.5 + base * (0.1 + 0.4 * (1.0 - fit)),
                // Under a row's own scale, unlike everything else here: the
                // two special keys are three and two glyphs wide in a cell
                // sized for one, and at full scale `DEL` and `OK` ran into
                // each other in the bottom-right corner.
                scale: panel.scale * 0.85 * closed * fit,
                color: if selected {
                    skin.selected()
                } else {
                    skin.normal()
                },
                border: None,
                align: Align::Centre,
                text: label,
                wrap_width: None,
            });
        }

        if !self.labels.hint.is_empty() {
            // **Small enough to stay on one line, and pinned to the panel's
            // own bottom rather than to the grid's.** The first version put
            // it a third of a line under the last row at 0.8 scale, and the
            // shipped English hint wrapped to two - the second of which drew
            // *below the panel*, over the front end's own footer chrome.
            // Caught by looking at a capture; the arithmetic had looked fine.
            let at = Self::hint_place(skin);
            out.push(Draw::Text {
                x: at.x,
                y: at.y,
                scale: at.scale,
                color: skin.normal(),
                border: None,
                align: Align::Left,
                text: self.labels.hint.clone(),
                wrap_width: Some(at.width),
            });
        }
        out.extend(crate::touch_back::draw(&self.back_word, skin));
        out
    }
}

/// The longest buffer, in glyphs, drawn on one line at full size. **Chosen, not measured:** a
/// name or an address (40 at most) is shorter on the faces it was looked at; Pure's fits 22 at
/// this size and 2048's 27.
const ONE_LINE_GLYPHS: usize = 20;
/// A buffer past [`ONE_LINE_GLYPHS`] is drawn on two lines at this share of a row's size: 33
/// glyphs of the widest face fit the panel's width, which 64 digits of a lobby certificate and
/// its caret need, and the keyboard's grid, which the pointer hit-tests, stays where it was.
const SPLIT_BUFFER_SCALE: f32 = 0.78;
/// The second line of a split buffer, in rows below the first.
const BUFFER_LINE_PITCH: f32 = 0.9;
/// Where the note goes under a split buffer, in rows below its first line.
const SPLIT_NOTE_DROP: f32 = 1.9;

/// The lines a buffer is drawn on: one, or two halves when it is too long for a line.
fn buffer_lines(buffer: &[char]) -> Vec<String> {
    if buffer.len() <= ONE_LINE_GLYPHS {
        return vec![buffer.iter().collect()];
    }
    let (first, second) = buffer.split_at(buffer.len().div_ceil(2));
    vec![first.iter().collect(), second.iter().collect()]
}

/// One change to a [`Keyboard`]'s buffer, whichever device asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Append this character.
    Type(char),
    /// Remove the last one.
    Delete,
}

/// The longest special key label drawn at full size, in glyphs. **Chosen, not measured.**
const KEY_GLYPHS: f32 = 3.0;

/// A grid row's height, as a share of a line. **Chosen, not measured.**
const KEY_PITCH: f32 = 0.78;

/// A grid row's height to a finger ([`Skin::touch_rows`]), as a share of the screen's: 6.6 mm
/// on a 6.2 inch phone. **Chosen, not measured.**
const TOUCH_KEY: f32 = 0.1;

/// Where the [`Keyboard`]'s cells are: the one place the grid's arithmetic
/// is written, read by [`Keyboard::draw`] to paint them and by
/// [`Keyboard::pointer`] to find the one under a point.
///
/// **Chosen, not measured**, like the grid itself: `COLUMNS` cells across
/// the panel's text width, each `cell_h` tall, from `top` down.
struct Grid {
    left: f32,
    top: f32,
    cell_w: f32,
    cell_h: f32,
}

impl Grid {
    fn new(panel: &Panel, top: f32, cell_h: f32) -> Self {
        Self {
            left: panel.text_x,
            top,
            cell_w: panel.text_width / COLUMNS as f32,
            cell_h,
        }
    }

    /// Cell `index`'s rect, `[x, y, width, height]`, the full pitch of the
    /// cell rather than the two-unit-shy box the cursor is drawn as - the
    /// gap between two keys belongs to whichever is nearer, not to neither.
    fn cell(&self, index: usize) -> [f32; 4] {
        let (row, column) = (index / COLUMNS, index % COLUMNS);
        [
            self.left + column as f32 * self.cell_w,
            self.top + row as f32 * self.cell_h,
            self.cell_w,
            self.cell_h,
        ]
    }

    /// The cell under `at`, if any.
    fn cell_at(&self, at: (f32, f32), cells: usize) -> Option<usize> {
        let row = oag_ui::pointer::row_at(
            at,
            self.left,
            self.cell_w * COLUMNS as f32,
            self.top,
            self.cell_h,
            cells.div_ceil(COLUMNS),
        )?;
        let column = ((at.0 - self.left) / self.cell_w).floor() as usize;
        let index = row * COLUMNS + column.min(COLUMNS - 1);
        (index < cells).then_some(index)
    }
}

/// Where a [`Confirm`] puts its message, in the skin's grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// The text's left edge.
    pub x: f32,
    /// The message's first line.
    pub y: f32,
    /// The width the message wraps to.
    pub width: f32,
    /// One line's height.
    pub line: f32,
    /// The text scale.
    pub scale: f32,
    /// The top of the line the answers stand on; anything under the message stays above it.
    pub answers_y: f32,
}

/// The text a [`Confirm`] draws. See [`Labels`].
#[derive(Debug, Clone, Default)]
pub struct ConfirmLabels {
    /// What is being asked - "DELETE PILOT".
    pub title: String,
    /// The whole question, and anything the player needs to know before
    /// answering it. Wrapped to the panel.
    pub message: String,
    /// The affirmative answer's label.
    pub yes: String,
    /// The negative answer's label.
    pub no: String,
}

/// A yes/no question with a message the caller wrote.
///
/// Separate from [`Keyboard`] rather than a mode of it: they share a panel and
/// nothing else, and a type that was sometimes a grid and sometimes two
/// buttons would have a `text()` that meant nothing half the time.
#[derive(Debug, Clone)]
pub struct Confirm {
    /// The buttons that back out and open help, see [`Self::set_roles`].
    roles: oag_ui::roles::Roles,
    labels: ConfirmLabels,
    /// Which answer the cursor is on.
    yes: bool,
    navs: NavLog,
    /// One line's height and the text scale in the skin's grid, for a screen that sets its own
    /// type size instead of the menus' ([`Self::with_metrics`]).
    metrics: Option<(f32, f32)>,
}

impl Confirm {
    /// The buttons this screen backs out on, from `oag_title::Title::menu_buttons`.
    pub fn set_roles(&mut self, roles: oag_ui::roles::Roles) {
        self.roles = roles;
    }

    /// A question, opened on **no**.
    ///
    /// Ours, and deliberate: everything this is used for so far destroys
    /// something, and a dialog that opens on the destructive answer turns a
    /// stray Cross into a deleted file. A question whose **no** is the one
    /// that loses something opens on yes instead ([`Self::opened_on_yes`]).
    #[must_use]
    pub fn new(labels: ConfirmLabels) -> Self {
        Self {
            roles: oag_ui::roles::Roles::default(),
            labels,
            yes: false,
            navs: NavLog::default(),
            metrics: None,
        }
    }

    /// This dialog with its own line height and text scale (in the skin's grid) in place of the
    /// skin's row pitch and menu scale: the boot notice sets its type for the loading screen's
    /// grid and the title's face, not for a menu page.
    #[must_use]
    pub fn with_metrics(mut self, line: f32, scale: f32) -> Self {
        self.metrics = Some((line, scale));
        self
    }

    fn panel(&self, skin: &Skin) -> Panel {
        let mut panel = Panel::new(skin);
        if let Some((line, scale)) = self.metrics {
            panel.line = line;
            panel.scale = scale;
            panel.body_y = panel.y + line * 1.3;
        }
        panel
    }

    /// A question opened on **yes**, for one whose negative answer is the
    /// destructive one (declining a rejoin gives the seat away).
    #[must_use]
    pub fn opened_on_yes(labels: ConfirmLabels) -> Self {
        Self {
            roles: oag_ui::roles::Roles::default(),
            yes: true,
            ..Self::new(labels)
        }
    }

    /// The sounds the dialog called for since the last call. **Chosen, not
    /// measured**: moving the cursor between the answers plays `LEFTRIGHT`
    /// (`UPDOWN` for up and down), yes plays `ACCEPT` and no or back `DECLINE`,
    /// the pair `ConfirmButton_Update` plays for a confirm and for the back
    /// button. Whether the original's "no" is a button that resolves (and so
    /// plays `ACCEPT`) was not settled; see `menu-sounds.md`.
    #[must_use]
    pub fn take_nav(&mut self) -> Vec<Nav> {
        self.navs.take()
    }

    /// Which answer the cursor is on, for a test and for the draw list.
    #[must_use]
    pub fn on_yes(&self) -> bool {
        self.yes
    }

    /// Consumes a tick of input. See [`Keyboard::update`] on edges.
    pub fn update(&mut self, input: &mut Input) -> Outcome {
        // Both axes move it: two answers side by side answer to left and
        // right, and a player whose thumb goes down on a menu has not asked
        // for nothing to happen - the same argument `Menu::update` makes for
        // up and down on a horizontal strip.
        for (button, dir) in [
            (Button::Left, Dir::Left),
            (Button::Right, Dir::Right),
            (Button::Up, Dir::Up),
            (Button::Down, Dir::Down),
        ] {
            if input.take(button) {
                self.yes.toggle();
                self.navs.push(match dir {
                    Dir::Left | Dir::Right => Nav::Stepped(Some(dir)),
                    Dir::Up | Dir::Down => Nav::Moved(Some(dir)),
                });
            }
        }
        if self.roles.take_back(input) {
            return self.answer(false);
        }
        if input.take(Button::Cross) || input.take(Button::Start) {
            return self.answer(self.yes);
        }
        Outcome::Pending
    }

    /// Consumes a tick of pointer input, on the same terms as
    /// [`Keyboard::pointer`]: hovering an answer moves the cursor onto it, a
    /// click on one is that answer, the secondary button cancels, and a
    /// click anywhere else is ignored.
    ///
    /// Each answer's target is its half of the panel's width on the answer
    /// line - [`Self::answer_rects`], the same two anchors [`Self::draw`]
    /// puts the words at - rather than the word's own extent, which this
    /// module cannot measure and a half-panel band is the more forgiving
    /// target anyway.
    pub fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer, skin: &Skin) -> Outcome {
        if pointer.is_idle() {
            return Outcome::Pending;
        }
        if pointer.back {
            return self.answer(false);
        }
        let Some(at) = pointer.at else {
            return Outcome::Pending;
        };
        let [no, yes] = Self::answer_targets(&self.panel(skin), skin);
        let over = if oag_ui::pointer::contains(yes, at) {
            Some(true)
        } else if oag_ui::pointer::contains(no, at) {
            Some(false)
        } else {
            None
        };
        let Some(is_yes) = over else {
            return Outcome::Pending;
        };
        if (pointer.moved || pointer.clicked) && self.yes != is_yes {
            self.yes = is_yes;
            self.navs.push(Nav::Stepped(None));
        }
        if pointer.clicked {
            return self.answer(is_yes);
        }
        Outcome::Pending
    }

    fn answer(&mut self, yes: bool) -> Outcome {
        if yes {
            self.navs.push(Nav::Accept);
            Outcome::Accepted
        } else {
            self.navs.push(Nav::Decline);
            Outcome::Cancelled
        }
    }

    /// The two answers' targets, no first, as [`Self::draw`] places the
    /// words: each half the panel's text width, one line tall, on the line
    /// two above the panel's bottom.
    #[cfg(test)]
    fn answer_rects(skin: &Skin) -> [[f32; 4]; 2] {
        Self::answer_targets(&Panel::new(skin), skin)
    }

    /// [`Self::answer_rects_in`], grown about the same line while a finger is what spoke last
    /// ([`Skin::touch_rows`]): one line of HD's face is about 3 mm on a phone.
    fn answer_targets(panel: &Panel, skin: &Skin) -> [[f32; 4]; 2] {
        let rects = Self::answer_rects_in(panel);
        if !skin.touch_rows() {
            return rects;
        }
        let height = (skin.space().size.1 * TOUCH_KEY).max(panel.line);
        rects.map(|[x, y, width, line]| [x, y - (height - line) * 0.5, width, height])
    }

    fn answer_rects_in(panel: &Panel) -> [[f32; 4]; 2] {
        let y = panel.bottom() - panel.line * 2.0;
        let half = panel.text_width * 0.5;
        [
            [panel.text_x, y, half, panel.line],
            [panel.text_x + half, y, half, panel.line],
        ]
    }

    /// Where the message is laid out, so a caller can put lines of its own under it.
    #[must_use]
    pub fn body(&self, skin: &Skin) -> Body {
        let panel = self.panel(skin);
        Body {
            x: panel.text_x,
            y: panel.body_y,
            width: panel.text_width,
            line: panel.line,
            scale: panel.scale,
            answers_y: panel.bottom() - panel.line * 2.0,
        }
    }

    /// What this looks like, over whatever is already on screen.
    #[must_use]
    pub fn draw(&self, skin: &Skin) -> Vec<Draw> {
        let panel = self.panel(skin);
        let mut out = panel.frame(&self.labels.title);
        out.push(Draw::Text {
            x: panel.text_x,
            y: panel.body_y,
            scale: panel.scale,
            color: skin.normal(),
            border: None,
            align: Align::Left,
            text: self.labels.message.clone(),
            wrap_width: Some(panel.text_width),
        });
        // **Anchored to the panel's own bottom, not to the message.** The
        // wrap is the renderer's, so this module cannot know how many lines
        // the message came out as - and parking the answers a fixed four
        // lines under it put them *on top of* the built-in-restore sentence,
        // which wraps to five. Caught in a `--menu-page --menu-prompt`
        // capture; the arithmetic had looked fine. Anchoring here gives the
        // message the whole panel to wrap into and puts the answers in the
        // same place on every question, which is better to use as well as
        // being correct.
        let y = panel.bottom() - panel.line * 2.0;
        for (index, (label, is_yes)) in [(&self.labels.no, false), (&self.labels.yes, true)]
            .into_iter()
            .enumerate()
        {
            let x = panel.text_x + index as f32 * panel.text_width * 0.5;
            let selected = is_yes == self.yes;
            if selected {
                // Sized off the label's character count rather than measured:
                // this module has no font, and `menu::draw_list`'s own
                // `measure` closure is threaded in for a *layout* that
                // overlaps when it is wrong. A highlight box a few pixels
                // wide of its word does not. Approximate, deliberately.
                let width = label.chars().count() as f32 * panel.line * 0.6 + panel.line * 0.4;
                out.push(Draw::Fill {
                    rect: [x - 4.0, y, width, panel.line],
                    color: CURSOR,
                });
            }
            out.push(Draw::Text {
                x,
                y: y + panel.line * 0.15,
                scale: panel.scale,
                color: if selected {
                    skin.selected()
                } else {
                    skin.normal()
                },
                border: None,
                align: Align::Left,
                text: label.clone(),
                wrap_width: None,
            });
        }
        out
    }
}

/// A one-line status message over the menus, with no input model of its own.
///
/// **The third shape this module draws, and the only one nothing accepts.**
/// [`Keyboard`] and [`Confirm`] both end in an [`Outcome`] a caller reacts
/// to; this is drawn and nothing else, because the screen it is for is not
/// asking a question, only saying what state the page behind it is already
/// in. The CONTROLS page's own key-capture prompt - `Session::
/// awaiting_binding` in the binary, over a `binding` row's confirm press -
/// is the first caller, and the reason: the raw key that resolves a capture
/// is decided upstream of this crate entirely, by `crate::rebind::decide` in
/// `crates/game/src/app/rebind.rs`, off the shared `Input` before it ever
/// reaches an abstract button - so there is nothing here for a model to
/// consume. `text` arrives already resolved, English or a translation, the
/// same rule [`Keyboard::draw`]'s own doc names for its labels: this module
/// holds no string table of its own.
///
/// Reuses [`SCRIM`] rather than a tint of its own: the point of both is
/// identical - a page the player must not mistake for the one still taking
/// input - so a second colour to keep in step with the first would be a
/// distinction with no difference.
#[must_use]
pub fn message_draw(skin: &Skin, text: &str) -> Vec<Draw> {
    let (width, height) = skin.space().size;
    vec![
        Draw::Fill {
            // Far larger than the screen rather than sized to it - see
            // `Panel::frame`'s own [`Draw::Fill`] for why: `Renderer`
            // letterboxes this list into the window, and a scrim sized to
            // exactly the grid would leave live menu showing in the bars
            // whenever the player's ASPECT setting disagrees with the
            // title's own shape.
            rect: [-4000.0, -4000.0, 8000.0, 8000.0],
            color: SCRIM,
        },
        Draw::Text {
            x: width * 0.5,
            y: height * 0.5 - skin.row_pitch() * 0.5,
            scale: skin.row_scale(),
            color: [1.0, 1.0, 1.0, 1.0],
            border: None,
            align: Align::Centre,
            text: text.to_string(),
            wrap_width: Some(width * 0.9),
        },
    ]
}

/// The AI PILOTS page's own live line under its rows: what `text` (off
/// `crate::pilots::axis_preview_for`) says the axis currently on the
/// `AXIS` row means.
///
/// **Not modal, and not [`message_draw`]'s shape either.** Nothing here asks
/// a question or blocks input - the rows behind it keep taking Cross and the
/// d-pad - so this draws one more [`Draw::Text`] over the page rather than a
/// scrim and a panel.
///
/// **Positioned under whichever row is actually last on screen, not a fixed
/// row count** - [`Menu::scroll`] and [`Menu::visible_rows`] rather than
/// `menu::rows::draw`'s own `pub(super)` internals, because the AI PILOTS
/// page has nine rows and [`Menu::visible_rows`] shows fewer at once on
/// Pulse's own measured pitch. Both are `pub`, so this is a second,
/// independent computation of the same "how many rows are actually drawn"
/// fact `menu::rows::draw` makes for itself, not a shared one reached
/// through a new dependency between two otherwise separate modules -
/// `Menu::visible_rows` is the one number both read, kept correct by
/// whoever drives the menu (see that method's own doc).
///
/// **The same slot `menu::rows::draw`'s own warning/restart message uses,
/// not a tuned position of its own.** [`Skin::message_gap`] and
/// [`Skin::message_scale`] are the two figures `menu::visible_rows` reserves
/// room for under the rows, and this draws exactly one line at that gap and
/// that scale - so a page whose window already leaves room for a note
/// leaves the same room for this. **A first cut placed this a fixed nudge
/// above the row block instead**, tuned against one capture, and it still
/// put the line on top of Pulse's own footer strips (`frame.marks`, drawn on
/// every page regardless of content): the nudge assumed the room to clear
/// was the screen's own edge, and Pulse's footer sits well short of it. The
/// fix was not a better nudge - [`oag_ui::menu::Frame::content_bottom`] answers
/// where the chrome actually starts, `menu::visible_rows`'s own `reserve_note`
/// argument (set by `crate::pilots::page_reserves_axis_preview`) shows one
/// fewer row on a page that needs this line so there is somewhere to put it,
/// and this function stopped needing a position of its own. See
/// `docs/architecture/menus.md`'s "AI PILOTS: the axis preview" section.
///
/// **Chosen, not measured**, on the same footing as [`SCRIM`] and
/// `menu_stage`'s own `PAUSE_OVERLAY`: nothing on either disc has an axis to
/// preview, so there is nothing to recover a position from. Reuses [`NOTE`],
/// the same amber a live remark already draws in [`Keyboard::draw`]'s own
/// note, rather than inventing a second colour.
#[must_use]
pub fn axis_preview_draw(menu: &Menu, skin: &Skin, text: &str) -> Draw {
    let entries = menu.page().entries.len();
    let shown = menu
        .visible_rows()
        .min(entries.saturating_sub(menu.scroll()));
    Draw::Text {
        x: skin.menu_x() - 18.0,
        y: skin.first_row_y() + shown as f32 * skin.row_pitch() + skin.message_gap(),
        scale: skin.row_scale() * skin.message_scale(),
        color: NOTE,
        border: None,
        align: Align::Left,
        text: text.to_string(),
        wrap_width: None,
    }
}

/// One row of the RECORDS page's own per-class table - see
/// `oag_game::records_page`'s own module doc for what draws this and why.
///
/// **Continues the page's own row pitch past its last real entry, rather
/// than the single-line note slot [`axis_preview_draw`] draws in.** `index`
/// is 0-based within the table, not within the page - this reads the same
/// [`Menu::visible_rows`] figure [`axis_preview_draw`] does for "how many
/// real rows are showing" and adds `index` to it, so the table's first line
/// lands exactly where a fourth row would have if the page had one. Drawn at
/// the row's own scale and colour - [`Skin::row_scale`], [`Skin::normal`] -
/// unlike [`axis_preview_draw`]'s smaller, amber note text: this is table
/// content the page is showing, not a live remark about a row above it.
///
/// `color` is the caller's [`Skin::detail_color`].
///
/// Two columns, the same split an ordinary `choice` row draws itself in:
/// [`Skin::menu_x`] for the label, left-aligned, and [`Skin::value_right`]
/// for the time, right-aligned - reused rather than a new pair of x
/// coordinates, so the table lines up with the rows above it without this
/// function knowing anything about the skin's own geometry beyond what a
/// row already reads.
#[must_use]
pub fn record_row_draw(
    menu: &Menu,
    skin: &Skin,
    index: usize,
    label: &str,
    value: &str,
    color: [f32; 4],
) -> [Draw; 2] {
    let entries = menu.page().entries.len();
    let shown = menu
        .visible_rows()
        .min(entries.saturating_sub(menu.scroll()));
    let y = skin.first_row_y() + (shown + index) as f32 * skin.row_pitch();
    [
        Draw::Text {
            x: skin.menu_x(),
            y,
            scale: skin.row_scale(),
            color,
            border: None,
            align: Align::Left,
            text: label.to_string(),
            wrap_width: None,
        },
        Draw::Text {
            x: skin.value_right(),
            y,
            scale: skin.row_scale(),
            color,
            border: None,
            align: Align::Right,
            text: value.to_string(),
            wrap_width: None,
        },
    ]
}

/// A dark band behind the [`record_row_draw`] line `index`, for a page whose lines sit on a
/// backdrop the skin's text colour is not readable over (Omega's is light and its rows are
/// white on black bars; a detail line has no bar of its own).
#[must_use]
pub fn record_row_back(menu: &Menu, skin: &Skin, index: usize) -> Draw {
    let entries = menu.page().entries.len();
    let shown = menu
        .visible_rows()
        .min(entries.saturating_sub(menu.scroll()));
    let pitch = skin.row_pitch();
    let y = skin.first_row_y() + (shown + index) as f32 * pitch;
    Draw::Fill {
        rect: [
            skin.menu_x() - 4.0,
            y,
            skin.value_right() - skin.menu_x() + 8.0,
            pitch * 0.9,
        ],
        color: [0.0, 0.0, 0.0, 0.62],
    }
}

/// What everything outside the panel is dimmed with.
///
/// **Ours, chosen not measured**, on the same footing as `menu_stage`'s own
/// `PAUSE_OVERLAY` and for the same reason: neither PSP title's front-end XML
/// defines a modal dialog to read a tint off, so there is nothing to recover.
/// Darker than the pause overlay, because what is behind this is a menu the
/// player must not mistake for the one still taking input.
const SCRIM: [f32; 4] = [0.0, 0.0, 0.0, 0.72];

/// The panel's own fill. Ours; see [`SCRIM`].
const PANEL: [f32; 4] = [0.04, 0.06, 0.09, 0.985];

/// The box behind the cell or answer the cursor is on. Ours; see
/// [`Keyboard::draw`] for why this exists at all when a menu row has none.
const CURSOR: [f32; 4] = [0.20, 0.42, 0.62, 0.85];

/// A live remark about what has been typed - amber, the same channel
/// `menu::rows`' own `WARNING` uses, and for the same reason: the other
/// colours already mean selected, normal and inert.
const NOTE: [f32; 4] = [1.0, 0.76, 0.25, 1.0];

/// How small a note is drawn, as a multiple of a row's own scale.
const NOTE_SCALE: f32 = 0.66;

/// How many lines of pitch the note is given, wrapped or not.
///
/// **Two lines' worth, always.** The longest note anything currently sets -
/// "%s IS BUILT IN: A FILE OF THAT NAME REPLACES IT" - wraps to two at
/// [`NOTE_SCALE`] on a 480-wide screen, and the gap is reserved whether or
/// not a note is showing so the grid does not jump on the keystroke that
/// makes one appear.
const NOTE_ROOM: f32 = 1.45;

/// The box both prompts are drawn in, and where their text goes inside it.
///
/// Every number is a fraction of the screen the skin is already working in
/// rather than a PSP pixel count, so an HD skin gets a panel of the same
/// shape rather than a PSP-sized one in a corner. **Ours throughout.**
struct Panel {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    text_x: f32,
    text_width: f32,
    /// Where the first line under the title goes.
    body_y: f32,
    /// One line of text, from the skin's own row pitch.
    line: f32,
    scale: f32,
}

impl Panel {
    /// The panel's own bottom edge, which is what anything drawn last has to
    /// stay above - see [`Keyboard::draw`]'s hint line for the frame this got
    /// wrong.
    fn bottom(&self) -> f32 {
        self.y + self.height
    }

    fn new(skin: &Skin) -> Self {
        let (screen_w, screen_h) = skin.space().size;
        let line = skin.row_pitch();
        let (x, y) = (screen_w * 0.08, screen_h * 0.055);
        let (width, height) = (screen_w * 0.84, screen_h * 0.90);
        let pad = screen_w * 0.04;
        Self {
            x,
            y,
            width,
            height,
            text_x: x + pad,
            text_width: width - pad * 2.0,
            body_y: y + line * 1.3,
            line,
            scale: skin.row_scale(),
        }
    }

    /// The scrim, the panel and the title: what both prompts start with.
    fn frame(&self, title: &str) -> Vec<Draw> {
        vec![
            Draw::Fill {
                // Deliberately far larger than the screen: `Renderer` letterboxes
                // this list into the window, and a scrim sized to exactly the
                // grid would leave live menu showing in the bars whenever the
                // player's ASPECT setting disagrees with the title's own shape -
                // the bug `oag_display::space::Space::covering` was written to fix for the
                // pause tint. Overdrawing costs nothing and cannot be wrong.
                rect: [-4000.0, -4000.0, 8000.0, 8000.0],
                color: SCRIM,
            },
            Draw::Fill {
                rect: [self.x, self.y, self.width, self.height],
                color: PANEL,
            },
            Draw::Text {
                x: self.text_x,
                y: self.y + self.line * 0.25,
                scale: self.scale,
                color: [1.0, 1.0, 1.0, 1.0],
                border: None,
                align: Align::Left,
                text: title.to_string(),
                wrap_width: None,
            },
        ]
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod navs;

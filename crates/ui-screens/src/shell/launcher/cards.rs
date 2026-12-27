//! The chooser as cards: one per title, drawn from the title's own system art
//! (`docs/ui/launcher.md`).
//!
//! A card is a view over [`Chooser::rows`]: every row of a title is one of the
//! card's *variants*, each drawn with that image's one picture. The cursor
//! stays a row index, so what picking and a dropped file do
//! is the list's own code. The focused card's shown variant is what the cursor
//! sits on.
//!
//! # The art
//!
//! Pixels live in the sprite sheet the stage builds (the caller's sheet builder), under
//! [`picture_key`] and [`logo_key`]. This module knows only which picture each
//! source has, and a card whose picture is not in the sheet says its name.

use std::collections::BTreeMap;

use oag_hud::sprite::Sheet;
use oag_ui::frontend::{Align, Draw};
use oag_ui::hints::{Entry, Press};
use oag_ui::pointer::Pointer;

use oag_disc::Platform;
use oag_display::space::SCREEN;
use oag_gameplay::input::{Button, Input};

use super::package::Refusal;
use super::route::kit::Ink;
use super::route::{self, CardHit, draw::MARGIN};
use super::{Candidate, Chooser, State, depth, text};

/// The sheet key of `source`'s picture `name`.
#[must_use]
pub fn picture_key(source: &str, name: &str) -> String {
    format!("card:{source}:{name}")
}

/// The sheet key of the logo drawn over that picture.
#[must_use]
pub fn logo_key(source: &str, name: &str) -> String {
    format!("card:{source}:{name}:logo")
}

/// The sheet key of the disc that marks a card with more than one picture.
pub const DISC_KEY: &str = "card:disc";

/// One thing a card can show: a row, and which of its pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// Index into [`Chooser::rows`].
    pub row: usize,
    /// The row's picture, `None` when it has none.
    pub picture: Option<String>,
}

/// One card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// What a remembered picture is filed under: the title's slug, or the file
    /// name of a row that would not open.
    pub key: String,
    /// What the card can show, in the order the disc steps through it.
    pub variants: Vec<Variant>,
}

/// What the cards say, resolved from the project's string table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    choose: String,
    start: String,
    picture: String,
    quit: String,
}

impl Words {
    /// Looks the ids up in `table`, falling back to the id itself so a gap
    /// is seen.
    #[must_use]
    pub fn from_table(table: &oag_ui::language::StringTable) -> Self {
        let say = |id: &str| table.get(id).unwrap_or(id).to_string();
        Self {
            choose: say("OAG_LAUNCHER_CHOOSE"),
            start: say("OAG_LAUNCHER_START"),
            picture: say("OAG_LAUNCHER_PICTURE"),
            quit: say("OAG_LAUNCHER_QUIT"),
        }
    }
}

/// The card mode's own state, beside the list's.
#[derive(Debug)]
pub(super) struct Cards {
    pub(super) words: Words,
    /// Source to the name of its picture, as it was read.
    pictures: BTreeMap<String, String>,
    /// Card key to the variant it shows, remembered and chosen alike.
    shown: BTreeMap<String, String>,
    /// The focused card's index.
    focus: usize,
    /// A choice the player made that nothing has saved yet.
    changed: Option<(String, String)>,
    /// The route look's own: whether it draws, the window and the focus clock.
    pub(super) clock: route::Clock,
}

impl Cards {
    pub(super) fn focus(&self) -> usize {
        self.focus
    }
}

impl Chooser {
    /// Shows cards instead of the list, with each card left where `remembered`
    /// (settings' `[launcher] pictures`) says.
    #[must_use]
    pub fn with_cards(mut self, words: Words, remembered: BTreeMap<String, String>) -> Self {
        self.cards = Some(Cards {
            words,
            pictures: BTreeMap::new(),
            shown: remembered,
            focus: 0,
            changed: None,
            clock: route::Clock::default(),
        });
        let first = self.rows.iter().position(Candidate::is_playable);
        self.follow_row(first.unwrap_or(self.cursor), false);
        // The cursor may sit on a row no card holds (a locked copy listed
        // ahead of the one that plays).
        self.sync();
        self
    }

    /// Whether this chooser draws cards.
    #[must_use]
    pub fn is_cards(&self) -> bool {
        self.cards.is_some()
    }

    /// The cards, in the order they are drawn. Empty in list mode.
    #[must_use]
    pub fn card_list(&self) -> Vec<Card> {
        self.cards
            .as_ref()
            .map_or_else(Vec::new, |cards| build(&self.rows, &cards.pictures))
    }

    /// The focused card's index.
    #[must_use]
    pub fn focused_card(&self) -> usize {
        self.cards.as_ref().map_or(0, |cards| cards.focus)
    }

    /// The variant `card` shows.
    #[must_use]
    pub fn shown_variant(&self, card: &Card) -> usize {
        let Some(cards) = &self.cards else { return 0 };
        shown_index(&self.rows, card, cards.shown.get(&card.key))
    }

    /// The sources whose art is worth reading: those that open. A locked disc's
    /// pictures are ciphertext until its key is in.
    pub fn art_sources(&self) -> impl Iterator<Item = &str> {
        self.rows
            .iter()
            .filter(|row| row.is_playable())
            .map(|row| row.source.as_str())
    }

    /// Records the picture `source` has, once it has been read.
    pub fn set_picture(&mut self, source: &str, name: &str) {
        if let Some(cards) = &mut self.cards {
            cards.pictures.insert(source.to_string(), name.to_string());
        }
        self.sync();
    }

    /// The choice the player made since the last call, as `(card, variant)`, for
    /// the session to save.
    pub fn take_choice(&mut self) -> Option<(String, String)> {
        self.cards.as_mut()?.changed.take()
    }

    /// Puts the cursor on the shown variant of the focused card.
    fn sync(&mut self) {
        let list = self.card_list();
        let Some(cards) = &mut self.cards else { return };
        cards.focus = cards.focus.min(list.len().saturating_sub(1));
        let Some(card) = list.get(cards.focus) else {
            return;
        };
        let at = shown_index(&self.rows, card, cards.shown.get(&card.key));
        self.cursor = card.variants[at].row;
    }

    /// Focuses the card holding `row`. With `show`, the card also switches to
    /// that row (a dropped disc), which is not a choice to remember.
    pub fn follow_row(&mut self, row: usize, show: bool) {
        let list = self.card_list();
        let Some(cards) = &mut self.cards else { return };
        let found = list.iter().enumerate().find_map(|(at, card)| {
            let variant = card.variants.iter().find(|v| v.row == row)?;
            Some((at, card, variant))
        });
        // A row no card holds (a locked copy of a title that already plays)
        // leaves the cursor alone, so the key prompt opens on it.
        let Some((at, card, variant)) = found else {
            return;
        };
        cards.focus = at;
        if show {
            cards
                .shown
                .insert(card.key.clone(), variant_key(&self.rows, variant));
        }
        self.sync();
    }

    /// Steps card `at` to its next variant, which is the player's choice.
    fn cycle(&mut self, at: usize) {
        let list = self.card_list();
        let Some(card) = list.get(at) else { return };
        if card.variants.len() < 2 {
            return;
        }
        let next = (self.shown_variant(card) + 1) % card.variants.len();
        let key = variant_key(&self.rows, &card.variants[next]);
        let Some(cards) = &mut self.cards else { return };
        cards.focus = at;
        cards.shown.insert(card.key.clone(), key.clone());
        cards.changed = Some((card.key.clone(), key));
        self.sync();
    }

    /// Restarts the card look's clocks for whatever changed this tick; `over` is the title
    /// of the screen that is up in the games' place.
    pub fn follow_clock(&mut self, over: Option<String>) {
        let title = over.unwrap_or_else(|| self.headline());
        if let Some(cards) = &mut self.cards {
            cards.clock.follow(cards.focus, title, &cards.shown);
        }
    }

    /// Where each card is clicked: the route look's own layout, else the classic one's.
    fn card_hits(&self) -> Vec<CardHit> {
        if let Some((_, layout)) = self.route_screen() {
            return layout.cards;
        }
        let list = self.card_list();
        layout(list.len(), self.note_lines().len())
            .into_iter()
            .zip(&list)
            .map(|(rect, card)| CardHit {
                rect,
                cycle: (card.variants.len() > 1).then(|| disc_hit(rect)),
            })
            .collect()
    }

    pub(super) fn note_lines(&self) -> Vec<String> {
        notes(self)
    }

    pub(super) fn selectable_card(&self, card: &Card) -> bool {
        card.variants
            .iter()
            .any(|v| self.rows[v.row].is_selectable())
    }

    /// Moves the focus `step` cards, wrapping, stepping over cards that will
    /// not open.
    fn move_focus(&mut self, step: isize) {
        let list = self.card_list();
        let count = list.len();
        let Some(cards) = &self.cards else { return };
        let mut at = cards.focus;
        for _ in 0..count {
            at = at
                .wrapping_add_signed(step)
                .wrapping_add(count)
                .rem_euclid(count);
            if self.selectable_card(&list[at]) {
                self.focus_card(at);
                return;
            }
        }
    }

    /// Moves a row up or down, to the card nearest below or above.
    fn move_row(&mut self, down: bool) -> bool {
        let list = self.card_list();
        let Some(cards) = &self.cards else {
            return false;
        };
        let rects: Vec<[f32; 4]> = self.card_hits().iter().map(|hit| hit.rect).collect();
        let Some(from) = rects.get(cards.focus).copied() else {
            return false;
        };
        let centre = |r: [f32; 4]| r[0] + r[2] / 2.0;
        let target = rects
            .iter()
            .enumerate()
            .filter(|(at, r)| {
                self.selectable_card(&list[*at])
                    && if down {
                        r[1] > from[1] + 1.0
                    } else {
                        r[1] < from[1] - 1.0
                    }
            })
            .min_by(|(_, a), (_, b)| {
                let key =
                    |r: &[f32; 4]| ((r[1] - from[1]).abs(), (centre(*r) - centre(from)).abs());
                let (a, b) = (key(a), key(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
            .map(|(at, _)| at);
        if let Some(at) = target {
            self.focus_card(at);
        }
        target.is_some()
    }

    /// Moves the focus to the first card that opens.
    pub(super) fn focus_first_card(&mut self) {
        let list = self.card_list();
        if let Some(first) = list.iter().position(|card| self.selectable_card(card)) {
            self.focus_card(first);
        }
    }

    fn focus_card(&mut self, at: usize) {
        if let Some(cards) = &mut self.cards {
            cards.focus = at;
        }
        self.sync();
    }

    /// Confirms the focused card: boots it, or starts its indexing.
    fn confirm_card(&mut self) -> Option<String> {
        if self.request_index() {
            return None;
        }
        self.pick()
    }

    /// [`Chooser::update`], in card mode.
    pub(super) fn update_cards(&mut self, input: &mut Input) -> Option<String> {
        if input.take(Button::Right) {
            self.move_focus(1);
        }
        if input.take(Button::Left) {
            self.move_focus(-1);
        }
        if input.take(Button::Down) && !self.move_row(true) {
            self.reach_add_button();
        }
        if input.take(Button::Up) {
            self.move_row(false);
        }
        if input.take(Button::Square) {
            self.cycle(self.focused_card());
        }
        if input.take(Button::Triangle) {
            self.steam_toggle();
        }
        self.steam_tick();
        let confirmed = input.take(Button::Cross) | input.take(Button::Start);
        if confirmed { self.confirm_card() } else { None }
    }

    /// The card that is drawn open, none while the add button has the focus.
    pub(super) fn open_card(&self) -> Option<usize> {
        (self.is_cards() && !self.add_button_focused()).then(|| self.focused_card())
    }

    /// [`Chooser::pointer`], in card mode: hover focuses, a click on the disc
    /// switches the picture, a click anywhere else on a card boots it. On the route only
    /// where the card was `open` before this tick, so a finger, which never hovers, opens
    /// a closed card first.
    pub(super) fn pointer_cards(
        &mut self,
        pointer: &Pointer,
        open: Option<usize>,
    ) -> Option<String> {
        if pointer.scroll != 0 {
            self.move_focus(pointer.scroll.signum() as isize);
        }
        let list = self.card_list();
        let hits = self.card_hits();
        let at = pointer.at?;
        if pointer.clicked
            && let Some(card) = hits
                .iter()
                .position(|hit| hit.cycle.is_some_and(|rect| inside(at, rect)))
        {
            self.focus_card(card);
            self.cycle(card);
            return None;
        }
        let card = hits
            .iter()
            .position(|hit| inside(at, hit.rect))
            .filter(|&i| list.get(i).is_some_and(|c| self.selectable_card(c)))?;
        if pointer.moved || pointer.clicked {
            self.focus_card(card);
        }
        let opens = self.route_screen().is_some() && open != Some(card);
        if pointer.clicked && !opens {
            return self.confirm_card();
        }
        None
    }

    /// The card chooser's draw list.
    pub(super) fn draw_cards(&self, sheet: &Sheet) -> (Vec<Draw>, Vec<depth::Layer>) {
        let mut layers = Vec::new();
        let Some(cards) = &self.cards else {
            return (Vec::new(), layers);
        };
        let list = self.card_list();
        let notes = self.note_lines();
        let rects = layout(list.len(), notes.len());
        let mut ink = Ink::new(sheet, self.art_pixels, self.theme);
        ink.fill(self.ground(), self.theme.background);
        self.page_header(&mut ink);
        let mut out = ink.out;
        let quiet = self.theme.quiet_text;
        out.push(text(MARGIN, 22.0, 1.0, quiet, &cards.words.choose));
        self.draw_steam_message(&mut out);
        let focus = self.depth_focus();
        for (index, (card, rect)) in list.iter().zip(&rects).enumerate() {
            let badge = shares_title(&list, card);
            let start = out.len();
            self.draw_card(
                &mut out,
                sheet,
                card,
                *rect,
                index == cards.focus && !self.add_button_focused(),
                badge,
            );
            depth::push(
                &mut layers,
                start..out.len(),
                depth::CARD * self.depth.item(index, focus),
            );
        }
        for (index, note) in notes.iter().enumerate() {
            out.push(text(
                MARGIN,
                NOTES_BOTTOM - (notes.len() - index) as f32 * NOTE,
                1.0,
                self.theme.error,
                note,
            ));
        }
        self.draw_footer(&mut out, &self.card_hints(cards));
        (out, layers)
    }

    fn draw_card(
        &self,
        out: &mut Vec<Draw>,
        sheet: &Sheet,
        card: &Card,
        rect: [f32; 4],
        focused: bool,
        badge: bool,
    ) {
        let selectable = self.selectable_card(card);
        let variant = &card.variants[self.shown_variant(card)];
        let row = &self.rows[variant.row];
        let [x, y, w, h] = rect;
        if focused && selectable {
            out.push(Draw::Fill {
                rect: [x - 2.0, y - 2.0, w + 4.0, h + 4.0],
                color: self.theme.focus,
            });
        }
        out.push(Draw::Fill {
            rect,
            color: self.theme.picture_back,
        });
        let tint = if focused && selectable {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            self.theme.picture_dim
        };
        let picture = variant
            .picture
            .as_ref()
            .and_then(|name| Some((name, sheet.get(&picture_key(&row.source, name))?)));
        match picture {
            Some((name, placed)) => {
                out.push(Draw::Sprite {
                    rect: contain(rect, placed.width as f32 / placed.height as f32),
                    uv: [
                        placed.x as f32,
                        placed.y as f32,
                        placed.width as f32,
                        placed.height as f32,
                    ],
                    color: tint,
                });
                if let Some(logo) = sheet.get(&logo_key(&row.source, name)) {
                    let width = w * LOGO_WIDTH;
                    let height = width * logo.height as f32 / logo.width as f32;
                    out.push(Draw::Sprite {
                        rect: [x + w * LOGO_LEFT, y + (h - height) / 2.0, width, height],
                        uv: [
                            logo.x as f32,
                            logo.y as f32,
                            logo.width as f32,
                            logo.height as f32,
                        ],
                        color: tint,
                    });
                }
            }
            None => {
                let colour = if !selectable {
                    self.theme.picture_dim
                } else {
                    self.theme.shade_text
                };
                out.push(Draw::Text {
                    x: x + w / 2.0,
                    y: y + h / 2.0 - 8.0,
                    scale: 1.0,
                    color: colour,
                    border: None,
                    align: Align::Centre,
                    text: self.row_title(row),
                    wrap_width: Some(w - 8.0),
                });
            }
        }
        if card.variants.len() > 1 {
            self.draw_disc(out, sheet, rect, focused);
        }
        self.draw_steam_badge(out, rect, row);
        if let Some(label) = self.shared_label(row) {
            let width = label.len() as f32 * BADGE_CHAR + 6.0;
            out.push(Draw::Fill {
                rect: [x + 3.0, y + h - BADGE - 3.0, width, BADGE],
                color: self.theme.shade,
            });
            out.push(text(
                x + 6.0,
                y + h - BADGE - 2.0,
                1.0,
                self.theme.shade_text,
                &label,
            ));
        }
        if badge {
            let label = row.platform.to_string();
            let width = label.len() as f32 * BADGE_CHAR + 6.0;
            out.push(Draw::Fill {
                rect: [x + w - width - 3.0, y + h - BADGE - 3.0, width, BADGE],
                color: self.theme.shade,
            });
            out.push(Draw::Text {
                x: x + w - 6.0,
                y: y + h - BADGE - 2.0,
                scale: 1.0,
                color: self.theme.shade_text,
                border: None,
                align: Align::Right,
                text: label,
                wrap_width: None,
            });
        }
        let colour = if focused && selectable {
            self.theme.text
        } else {
            self.theme.quiet_text
        };
        let counter = (card.variants.len() > 1)
            .then(|| format!("{}/{}", self.shown_variant(card) + 1, card.variants.len()));
        let room = w - counter
            .as_ref()
            .map_or(0.0, |c| (c.len() + 1) as f32 * CAPTION_CHAR);
        out.push(text(
            x,
            y + h + 3.0,
            CAPTION_SCALE,
            colour,
            &caption(row, room),
        ));
        if let Some(counter) = counter {
            out.push(Draw::Text {
                x: x + w,
                y: y + h + 3.0,
                scale: CAPTION_SCALE,
                color: colour,
                border: None,
                align: Align::Right,
                text: counter,
                wrap_width: None,
            });
        }
    }

    fn draw_disc(&self, out: &mut Vec<Draw>, sheet: &Sheet, rect: [f32; 4], focused: bool) {
        let [x, y, w, _] = rect;
        let disc = [x + w - DISC - 3.0, y + 3.0, DISC, DISC];
        out.push(Draw::Fill {
            rect: [disc[0] - 1.0, disc[1] - 1.0, disc[2] + 2.0, disc[3] + 2.0],
            color: self.theme.shade,
        });
        if let Some(placed) = sheet.get(DISC_KEY) {
            out.push(Draw::Sprite {
                rect: disc,
                uv: [
                    placed.x as f32,
                    placed.y as f32,
                    placed.width as f32,
                    placed.height as f32,
                ],
                color: if focused {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    self.theme.picture_dim
                },
            });
        }
    }

    /// The footer: what boots, switches and quits. The switch entry is
    /// there only when the focused card has somewhere to switch to.
    fn card_hints(&self, cards: &Cards) -> Vec<Entry> {
        if self.indexing().is_some() {
            return vec![Entry::new(Some(Press::Escape), self.cancel_word())];
        }
        let mut entries = vec![Entry::button(Button::Cross, &cards.words.start)];
        let list = self.card_list();
        if list.get(cards.focus).is_some_and(|c| c.variants.len() > 1) {
            entries.push(Entry::button(Button::Square, &cards.words.picture).after("   "));
        }
        // A console has no quit entry: its words name none.
        if !cards.words.quit.is_empty() {
            entries.push(Entry::new(Some(Press::Escape), &cards.words.quit).after("   "));
        }
        entries
    }

    /// [`Chooser::hints`], in card mode.
    pub(super) fn card_hint_entries(&self) -> Option<Vec<Entry>> {
        self.cards.as_ref().map(|cards| self.card_hints(cards))
    }
}

/// What a card says under its picture, in `width`: the title and the image
/// shown (its serial, or the file's name without one), or the file name alone
/// for a row that does not open as a title. A title too long to fit is cut, so
/// the image stays readable.
fn caption(row: &Candidate, width: f32) -> String {
    let Some(title) = row.playable() else {
        return fit(&row.name, width);
    };
    let image = row.serial.as_deref().unwrap_or(&row.name);
    let left = width - (image.chars().count() + 2) as f32 * CAPTION_CHAR;
    fit(&format!("{}  {image}", fit(title.name, left)), width)
}

/// `text` cut to `width` with a trailing "..." when it would run past it.
fn fit(text: &str, width: f32) -> String {
    let most = (width / CAPTION_CHAR).max(0.0) as usize;
    if text.chars().count() <= most {
        return text.to_string();
    }
    let kept: String = text.chars().take(most.saturating_sub(3)).collect();
    format!("{}...", kept.trim_end())
}

/// Whether another card is the same title on another platform (Pulse on PSP
/// and on PS2), so each carries its platform in a corner.
pub(super) fn shares_title(list: &[Card], card: &Card) -> bool {
    let title = |key: &str| {
        (!key.starts_with("row:"))
            .then(|| key.split_once(':').map(|(slug, _)| slug.to_string()))
            .flatten()
    };
    let Some(mine) = title(&card.key) else {
        return false;
    };
    list.iter()
        .filter(|other| title(&other.key).as_deref() == Some(mine.as_str()))
        .count()
        > 1
}

/// When the release `row` is came out, for ordering the cards: the title's
/// date for that platform, else its first, else last of all.
fn released(row: &Candidate) -> (u16, u8) {
    row.playable().map_or((u16::MAX, 0), |title| {
        title
            .released
            .iter()
            .find(|(platform, _, _)| *platform == row.platform)
            .or_else(|| title.released.first())
            .map_or((u16::MAX, 0), |&(_, year, month)| (year, month))
    })
}

/// Why each row that will not open will not, for the lines under the cards.
fn notes(launcher: &Chooser) -> Vec<String> {
    let rows = &launcher.rows;
    let mut out = Vec::new();
    for row in rows {
        match &row.state {
            State::Unavailable(why) => out.push(format!("{}: {why}", row.name)),
            State::Refused(Refusal::Encrypted) if has_playable_copy(rows, row) => {}
            State::NeedsIndex { .. } | State::Refused(_) => {
                out.extend(launcher.package_lines(row));
            }
            State::Playable(_) => {}
        }
        if out.len() >= MAX_NOTES {
            break;
        }
    }
    out.truncate(MAX_NOTES);
    out
}

/// Whether a row with the same serial already plays.
fn has_playable_copy(rows: &[Candidate], locked: &Candidate) -> bool {
    locked.serial.is_some()
        && rows
            .iter()
            .any(|row| row.is_playable() && row.serial == locked.serial)
}

/// The cards `rows` make: one per title and platform (Pulse on PSP and on PS2
/// are two cards), oldest release first, then one for each row that does not
/// open as a title.
#[must_use]
pub fn build(rows: &[Candidate], pictures: &BTreeMap<String, String>) -> Vec<Card> {
    let drawn = |row: usize| pictures.contains_key(&rows[row].source);
    let mut titles: Vec<(String, Vec<usize>)> = Vec::new();
    let mut closed: Vec<usize> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        match row.playable() {
            Some(title) => {
                let slug = format!("{}:{}", title.slug(), row.platform);
                match titles.iter_mut().find(|(key, _)| *key == slug) {
                    Some((_, members)) => {
                        // The same pressing twice (an encrypted disc beside its
                        // decrypted copy) is one variant: the one with art.
                        let twin = row.serial.is_some().then(|| {
                            members.iter().position(|&m| {
                                rows[m].serial == row.serial && rows[m].platform == row.platform
                            })
                        });
                        match twin.flatten() {
                            Some(at) if !drawn(members[at]) && drawn(index) => {
                                members[at] = index;
                            }
                            Some(_) => {}
                            None => members.push(index),
                        }
                    }
                    None => titles.push((slug, vec![index])),
                }
            }
            None if matches!(row.state, State::Refused(Refusal::Encrypted))
                && has_playable_copy(rows, row) => {}
            None => closed.push(index),
        }
    }
    let variant = |row: usize| Variant {
        row,
        picture: pictures.get(&rows[row].source).cloned(),
    };
    // A copy whose platform is not known (an extracted install) joins the
    // title's card on a known platform when there is one.
    let mut at = 0;
    while at < titles.len() {
        let unknown = rows[titles[at].1[0]].platform == Platform::Unknown;
        let slug = titles[at].0.split_once(':').map(|(s, _)| s.to_string());
        let home = unknown
            .then(|| {
                titles.iter().position(|(key, members)| {
                    rows[members[0]].platform != Platform::Unknown
                        && key.split_once(':').map(|(s, _)| s) == slug.as_deref()
                })
            })
            .flatten();
        match home {
            Some(home) => {
                let (_, members) = titles.remove(at);
                let home = if home > at { home - 1 } else { home };
                titles[home].1.extend(members);
            }
            None => at += 1,
        }
    }
    titles.sort_by_key(|(_, members)| released(&rows[members[0]]));
    titles
        .into_iter()
        .map(|(key, members)| Card {
            key,
            variants: members.into_iter().map(variant).collect(),
        })
        .chain(closed.into_iter().map(|row| Card {
            key: format!("row:{}", rows[row].name),
            variants: vec![Variant { row, picture: None }],
        }))
        .collect()
}

/// What a variant is remembered as: the pressing's serial (or the file's name)
/// and the picture.
fn variant_key(rows: &[Candidate], variant: &Variant) -> String {
    let row = &rows[variant.row];
    format!(
        "{}:{}",
        row.serial.as_deref().unwrap_or(&row.name),
        variant.picture.as_deref().unwrap_or("none")
    )
}

/// The variant of `card` that `remembered` names. Before the pictures are read a
/// remembered one still finds its pressing, so confirming early boots it. With
/// nothing remembered, the first with a picture.
pub(super) fn shown_index(rows: &[Candidate], card: &Card, remembered: Option<&String>) -> usize {
    if let Some(wanted) = remembered {
        if let Some(at) = card
            .variants
            .iter()
            .position(|v| variant_key(rows, v) == *wanted)
        {
            return at;
        }
        let pressing = wanted.rsplit_once(':').map_or(wanted.as_str(), |(p, _)| p);
        if let Some(at) = card.variants.iter().position(|v| {
            let row = &rows[v.row];
            row.serial.as_deref().unwrap_or(&row.name) == pressing
        }) {
            return at;
        }
    }
    card.variants
        .iter()
        .position(|v| v.picture.is_some())
        .unwrap_or(0)
}

/// Where each of `count` cards goes: the largest 16:9 size that fits, rows
/// centred. `notes` lines are kept free below.
#[must_use]
pub fn layout(count: usize, notes: usize) -> Vec<[f32; 4]> {
    if count == 0 {
        return Vec::new();
    }
    let area_h = AREA_BOTTOM - AREA_TOP - notes as f32 * NOTE;
    let area_w = SCREEN.0 - AREA_SIDE * 2.0;
    let (mut best_w, mut best_cols) = (0.0f32, 1usize);
    for cols in 1..=count {
        let rows = count.div_ceil(cols);
        let across = (area_w - (cols - 1) as f32 * GAP) / cols as f32;
        let down = ((area_h - (rows - 1) as f32 * GAP) / rows as f32 - CAPTION) * ASPECT;
        let width = across.min(down);
        if width > best_w {
            (best_w, best_cols) = (width, cols);
        }
    }
    let (w, h) = (best_w.floor(), (best_w.floor() / ASPECT).floor());
    let rows = count.div_ceil(best_cols);
    let block = rows as f32 * (h + CAPTION) + (rows - 1) as f32 * GAP;
    let top = AREA_TOP + ((area_h - block) / 2.0).max(0.0).floor();
    (0..count)
        .map(|index| {
            let row = index / best_cols;
            let in_row = (count - row * best_cols).min(best_cols);
            let line = in_row as f32 * w + (in_row - 1) as f32 * GAP;
            let left = ((SCREEN.0 - line) / 2.0).floor();
            [
                left + (index % best_cols) as f32 * (w + GAP),
                top + row as f32 * (h + CAPTION + GAP),
                w,
                h,
            ]
        })
        .collect()
}

/// The area a click or tap on the disc covers: larger than the glyph, so a finger
/// finds it.
#[must_use]
pub fn disc_hit(card: [f32; 4]) -> [f32; 4] {
    [card[0] + card[2] - DISC_HIT, card[1], DISC_HIT, DISC_HIT]
}

pub(super) fn inside(at: (f32, f32), rect: [f32; 4]) -> bool {
    at.0 >= rect[0] && at.0 < rect[0] + rect[2] && at.1 >= rect[1] && at.1 < rect[1] + rect[3]
}

/// `aspect` fitted inside `rect`, centred.
fn contain(rect: [f32; 4], aspect: f32) -> [f32; 4] {
    let [x, y, w, h] = rect;
    if aspect > w / h {
        let height = w / aspect;
        [x, y + (h - height) / 2.0, w, height]
    } else {
        let width = h * aspect;
        [x + (w - width) / 2.0, y, width, h]
    }
}

const AREA_TOP: f32 = 40.0;
const AREA_BOTTOM: f32 = 226.0;
const AREA_SIDE: f32 = 12.0;
const NOTES_BOTTOM: f32 = AREA_BOTTOM;
const NOTE: f32 = 11.0;
pub const MAX_NOTES: usize = 4;
const GAP: f32 = 8.0;
const CAPTION: f32 = 12.0;
const ASPECT: f32 = 16.0 / 9.0;
const DISC: f32 = 13.0;
const DISC_HIT: f32 = 24.0;
/// The platform badge's height, and the width a character of the launcher's
/// font takes (badge and captions).
const BADGE: f32 = 11.0;
const BADGE_CHAR: f32 = 6.0;
/// The caption's text scale, and the width a character takes at it.
const CAPTION_SCALE: f32 = 0.75;
const CAPTION_CHAR: f32 = BADGE_CHAR * CAPTION_SCALE;
/// The logo's left edge and width as fractions of the card: over the side of
/// HD's picture the swirl leaves clear.
pub const LOGO_LEFT: f32 = 0.05;
pub const LOGO_WIDTH: f32 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caption_cuts_the_title_and_keeps_the_image() {
        let long = Candidate {
            source: "data/images/ps4".into(),
            name: "ps4".into(),
            platform: Platform::Psp,
            serial: None,
            state: State::Playable(oag_omega::TITLE),
        };
        let chars = |count: f32| count * CAPTION_CHAR;
        assert_eq!(
            caption(&long, chars(40.0)),
            "Wipeout: Omega Collection  ps4"
        );
        assert_eq!(caption(&long, chars(20.0)), "Wipeout: Ome...  ps4");
    }
}

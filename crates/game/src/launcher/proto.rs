//! The prototype card screens (`[launcher] style = "proto-a"` / `"proto-b"`): what a card screen
//! is told ([`View`]), where it puts things ([`Layout`]), and which module draws it. A layout
//! owns its click targets: pointer, up/down, the hint clicks and the add and cancel buttons all
//! read the [`Layout`] the drawing reads.

pub mod a;
pub mod b;
mod face;
mod kit;
pub mod shapes;
mod slab;

use std::collections::BTreeMap;

use oag_display::space::SCREEN;
use oag_hud::sprite::{DecodedImage, Sheet};
use oag_ui::frontend::{Align, Draw};

use super::cards::{self, Card};
use super::{Launcher, build_label};
use crate::settings::launcher::LauncherStyle;

/// Which prototype draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proto {
    A,
    B,
}

impl Proto {
    /// The prototype `style` asks for, `None` for today's look and the list.
    #[must_use]
    pub fn of(style: LauncherStyle) -> Option<Self> {
        match style {
            LauncherStyle::ProtoA => Some(Self::A),
            LauncherStyle::ProtoB => Some(Self::B),
            LauncherStyle::Cards | LauncherStyle::List => None,
        }
    }

    /// Where this prototype puts everything on `view`.
    #[must_use]
    pub fn layout(self, view: &View) -> Layout {
        match self {
            Self::A => a::layout(view),
            Self::B => b::layout(view),
        }
    }

    /// Its draw list, in the 480x272 grid (and beyond it by [`View::extra`] and [`View::side`]).
    #[must_use]
    pub fn draw(self, view: &View, layout: &Layout, sheet: &Sheet) -> Vec<Draw> {
        match self {
            Self::A => a::draw(view, layout, sheet),
            Self::B => b::draw(view, layout, sheet),
        }
    }

    /// Pictures of the prototype's own (say, lettering rasterised from its own SVG, which is
    /// antialiased where [`shapes`] is not), packed with the cards' art. Called on the worker.
    #[must_use]
    pub fn artwork(self) -> Vec<DecodedImage> {
        match self {
            Self::A => a::artwork(),
            Self::B => b::artwork(),
        }
    }
}

/// The sheet key of the figure of the picture at `key`: white where it stands, clear elsewhere.
/// Drawn dark over a light fill it is a print in two inks. Packed only for the prototypes.
#[must_use]
pub fn luma_key(key: &str) -> String {
    format!("{key}:luma")
}

/// The sheet key of the picture at `key` as a halftone, logo included: white dots, whose tint is
/// the ink. Packed only for the prototypes.
#[must_use]
pub fn halftone_key(key: &str) -> String {
    format!("{key}:halftone")
}

/// A card's picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// The art has not been read yet.
    Reading,
    /// The source carries none, or would not decode.
    Missing,
    /// Sheet keys: the picture, and the logo drawn over it where the source has one apart (look
    /// each up, a logo is often absent). [`luma_key`] of `key` is its mask.
    Ready { key: String, logo: String },
}

/// One card, as a screen draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardView {
    /// The title's name, or why the row has none (`WILL NOT OPEN`, indexing progress).
    pub title: String,
    /// The shown image's serial, else its file name.
    pub image: String,
    /// The platform's name.
    pub platform: String,
    /// Whether it was recognised; an unpacked folder's is not.
    pub platform_known: bool,
    /// Another card is the same title on another platform, so the platform must be shown.
    pub platform_badge: bool,
    /// The shown variant, from 0.
    pub variant: usize,
    /// How many variants the card has.
    pub variants: usize,
    /// Whether the focus can be on it: false is a card that cannot open.
    pub selectable: bool,
    pub picture: Picture,
    /// The picture of the image last shown, on the card that changed it last.
    pub before: Option<Picture>,
    /// The `IN STEAM` badge's text when the title is in the library.
    pub in_steam: Option<String>,
}

/// Everything a card screen draws.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The grid, 480x272.
    pub size: (f32, f32),
    /// Rows the window shows above the grid and again below it (a 16:10 window).
    pub extra: f32,
    /// Columns it shows left of the grid and again right of it.
    pub side: f32,
    /// The cards in order.
    pub cards: Vec<CardView>,
    /// The focused card.
    pub focus: usize,
    /// The focused card before this one, for a transition.
    pub previous: usize,
    /// Seconds since the focus last changed, counted in ticks.
    pub seconds: f32,
    /// Seconds since a card last changed its image: [`CardView::before`] fades out by it.
    pub image_seconds: f32,
    /// The focused title (the add button's label while that holds the cursor), what it read
    /// before, and the seconds since it changed.
    pub title: String,
    pub title_before: String,
    pub title_seconds: f32,
    /// Seconds since the first art landed, `None` until it has: the sheet is empty before.
    pub ready_seconds: Option<f32>,
    /// Seconds since the focused game was picked: its picture grows to fill the screen.
    pub leaving: Option<f32>,
    /// The add button holds the keys' cursor, so no card is focused.
    pub add_focused: bool,
    /// `OPENANTIGRAV`.
    pub heading: &'static str,
    /// The line under it (`CHOOSE A TITLE`).
    pub choose: String,
    /// The build's hash and date.
    pub build: String,
    /// Why each card that cannot open cannot, at most four lines.
    pub notes: Vec<String>,
    /// The footer's key hints as one line; draw it at [`Layout::footer`] so the clicks land.
    pub hints: String,
    /// The Steam line at [`Layout::steam`]: a result, else the offer. `true` is a result.
    pub steam: Option<(String, bool)>,
    /// The add button's label, drawn in [`Layout::add`].
    pub add: Option<String>,
    /// The cancel button's label while a `.vpk` is indexed, drawn in [`Layout::cancel`].
    pub cancel: Option<String>,
    /// The note while a file is dragged over the window.
    pub drop_note: Option<String>,
}

impl View {
    /// The whole visible area, `[x, y, width, height]`: what a full-bleed ground fills.
    #[must_use]
    pub fn visible(&self) -> [f32; 4] {
        [
            -self.side,
            -self.extra,
            self.size.0 + 2.0 * self.side,
            self.size.1 + 2.0 * self.extra,
        ]
    }
}

/// One card's click targets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardHit {
    /// Hover focuses, a click boots. Up and down move between cards by these too.
    pub rect: [f32; 4],
    /// Where a click steps the variant (tested first), for a card that has more than one.
    pub cycle: Option<[f32; 4]>,
}

/// Where a key-hint line goes: `Draw::Text`'s `x`, `y`, `align` and `scale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HintLine {
    pub x: f32,
    pub y: f32,
    pub align: Align,
    pub scale: f32,
}

/// Where everything that can be clicked is.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// One per card of [`View::cards`], in order.
    pub cards: Vec<CardHit>,
    /// More areas that act as a card (a big picture of the focused one), as `(card, rect)`.
    pub extra: Vec<(usize, [f32; 4])>,
    pub footer: HintLine,
    pub steam: HintLine,
    /// The add button.
    pub add: [f32; 4],
    /// The cancel button while indexing.
    pub cancel: [f32; 4],
}

/// What the card mode keeps for the prototypes.
#[derive(Debug, Default)]
pub(super) struct Clock {
    pub(super) style: Option<Proto>,
    /// `(extra, side)` of the window, and whether the art has landed.
    pub(super) bands: (f32, f32),
    pub(super) art_read: bool,
    /// When the art first landed.
    landed: Option<u64>,
    /// When a game was picked.
    left: Option<u64>,
    tick: u64,
    changed: u64,
    focus: usize,
    previous: usize,
    shown: BTreeMap<String, String>,
    /// The card that changed its image last, with the image's key before, and when.
    image_before: Option<(String, Option<String>)>,
    image_changed: u64,
    title: String,
    title_before: String,
    title_changed: u64,
}

impl Clock {
    fn since(&self, tick: u64) -> f32 {
        (self.tick - tick) as f32 / 60.0
    }

    pub(super) fn step(&mut self) {
        self.tick += 1;
    }

    /// Restarts the clock of whatever is not what it was: the focus, the title, a shown image.
    pub(super) fn follow(&mut self, focus: usize, title: String, shown: &BTreeMap<String, String>) {
        if focus != self.focus {
            self.previous = self.focus;
            self.focus = focus;
            self.changed = self.tick;
        }
        if title != self.title {
            let before = std::mem::replace(&mut self.title, title);
            // The first title was not another one before.
            self.title_before = if before.is_empty() {
                self.title.clone()
            } else {
                before
            };
            self.title_changed = self.tick;
        }
        if *shown != self.shown {
            let changed = shown.iter().find(|(k, v)| self.shown.get(*k) != Some(*v));
            self.image_before = changed.map(|(k, _)| (k.clone(), self.shown.get(k).cloned()));
            self.image_changed = self.tick;
            self.shown.clone_from(shown);
        }
    }
}

impl Launcher {
    /// The prototype drawing this chooser, `None` for today's cards and the list.
    #[must_use]
    pub fn proto(&self) -> Option<Proto> {
        self.cards.as_ref().and_then(|cards| cards.clock.style)
    }

    /// Draws the cards with `proto` instead of today's look.
    #[must_use]
    pub fn with_proto(mut self, proto: Option<Proto>) -> Self {
        if let Some(cards) = &mut self.cards {
            cards.clock.style = proto;
        }
        self
    }

    /// The window's reach beyond the grid and whether the art has landed, told by the stage.
    pub fn set_stage(&mut self, extra: f32, side: f32, art_read: bool) {
        if let Some(cards) = &mut self.cards {
            cards.clock.bands = (extra, side);
            cards.clock.art_read = art_read;
            if art_read {
                cards.clock.landed.get_or_insert(cards.clock.tick);
            }
        }
    }

    /// The prototype's view and layout, `None` when none draws.
    #[must_use]
    pub fn proto_screen(&self) -> Option<(Proto, View, Layout)> {
        let proto = self.proto()?;
        if self.add_screen() || self.notice().is_some() {
            return None;
        }
        let view = self.view()?;
        let layout = proto.layout(&view);
        Some((proto, view, layout))
    }

    /// Starts the picked game's picture growing, where the prototype does that and has one.
    pub(crate) fn leave(&mut self) -> bool {
        let list = self.card_list();
        let ready = self.proto() == Some(Proto::B)
            && list.get(self.focused_card()).is_some_and(|card| {
                matches!(
                    self.picture_of(card, self.shown_variant(card)),
                    Picture::Ready { .. }
                )
            });
        if let Some(cards) = self.cards.as_mut().filter(|_| ready) {
            cards.clock.left = Some(cards.clock.tick);
        }
        ready
    }

    pub(crate) fn is_leaving(&self) -> bool {
        self.cards
            .as_ref()
            .is_some_and(|cards| cards.clock.left.is_some())
    }

    /// One tick of it: whether the picture fills the screen.
    pub(crate) fn step_leaving(&mut self) -> bool {
        self.cards.as_mut().is_none_or(|cards| {
            cards.clock.step();
            cards
                .clock
                .left
                .is_none_or(|tick| cards.clock.since(tick) >= b::GROW)
        })
    }

    /// The chooser again: the game picked would not boot.
    pub(super) fn stay(&mut self) {
        if let Some(cards) = &mut self.cards {
            cards.clock.left = None;
        }
    }

    /// The picked game's picture where it is now, `alpha` of it.
    pub(crate) fn cover(&self, sheet: &Sheet, alpha: f32) -> Vec<Draw> {
        self.view()
            .map(|view| b::cover(&view, sheet, alpha))
            .unwrap_or_default()
    }

    fn view(&self) -> Option<View> {
        let state = self.cards.as_ref()?;
        let list = self.card_list();
        let cards = list
            .iter()
            .map(|card| self.card_view(&list, card))
            .collect();
        let steam = self.steam_message().map(|text| (text, true)).or_else(|| {
            self.steam_hint()
                .map(|entries| (oag_ui::hints::line_text(&entries), false))
        });
        Some(View {
            size: SCREEN,
            extra: state.clock.bands.0,
            side: state.clock.bands.1,
            cards,
            focus: state.focus(),
            previous: state.clock.previous,
            seconds: state.clock.since(state.clock.changed),
            image_seconds: state.clock.since(state.clock.image_changed),
            title: state.clock.title.clone(),
            title_before: state.clock.title_before.clone(),
            title_seconds: state.clock.since(state.clock.title_changed),
            leaving: state.clock.left.map(|tick| state.clock.since(tick)),
            ready_seconds: state.clock.landed.map(|tick| state.clock.since(tick)),
            add_focused: self.add_button_focused(),
            heading: "OPENANTIGRAV",
            choose: state.words.choose().to_string(),
            build: build_label(),
            notes: self.note_lines(),
            hints: oag_ui::hints::line_text(&self.card_hint_entries().unwrap_or_default()),
            steam,
            add: self.shows_add_button().then(|| self.add_button_label()),
            cancel: self.indexing().map(|_| self.cancel_word()),
            drop_note: self
                .hovering
                .then(|| self.indexes.words.say("OAG_ADD_DROP_NOTE")),
        })
    }

    /// What a prototype's title row says.
    pub(super) fn headline(&self) -> String {
        if self.add_button_focused() {
            return self.add_button_label();
        }
        let list = self.card_list();
        let focus = self.cards.as_ref().map_or(0, |cards| cards.focus());
        list.get(focus).map_or_else(String::new, |card| {
            self.row_title(&self.rows[card.variants[self.shown_variant(card)].row])
        })
    }

    fn picture_of(&self, card: &Card, variant: usize) -> Picture {
        let variant = &card.variants[variant];
        let row = &self.rows[variant.row];
        let art_read = self.cards.as_ref().is_some_and(|c| c.clock.art_read);
        match &variant.picture {
            Some(name) => Picture::Ready {
                key: cards::picture_key(&row.source, name),
                logo: cards::logo_key(&row.source, name),
            },
            None if row.is_playable() && !art_read => Picture::Reading,
            None => Picture::Missing,
        }
    }

    fn card_view(&self, list: &[Card], card: &Card) -> CardView {
        let at = self.shown_variant(card);
        let variant = &card.variants[at];
        let row = &self.rows[variant.row];
        let before = self
            .cards
            .as_ref()
            .and_then(|cards| cards.clock.image_before.as_ref())
            .filter(|(key, _)| *key == card.key)
            .map(|(_, image)| {
                self.picture_of(card, cards::shown_index(&self.rows, card, image.as_ref()))
            });
        CardView {
            title: self.row_title(row),
            image: row.serial.clone().unwrap_or_else(|| row.name.clone()),
            platform: row.platform.to_string(),
            platform_known: row.platform != oag_disc::Platform::Unknown,
            platform_badge: cards::shares_title(list, card),
            variant: at,
            variants: card.variants.len(),
            selectable: self.selectable_card(card),
            picture: self.picture_of(card, at),
            before,
            in_steam: self.steam_badge(row),
        }
    }
}

/// The prototype's screen, or `None` when today's drawing should be used.
#[must_use]
pub(super) fn draw(launcher: &Launcher, sheet: &Sheet) -> Option<Vec<Draw>> {
    let (proto, view, layout) = launcher.proto_screen()?;
    Some(proto.draw(&view, &layout, sheet))
}

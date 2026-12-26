//! The launcher's screens of text and buttons in the cards' look: the same ground, header, title
//! face and margins, with the route coming in under the title and going down to the buttons, each
//! of them a stop on it (`docs/ui/launcher.md`).

use oag_hud::sprite::Sheet;
use oag_ui::frontend::{Align, Draw};

use super::Chooser;
use super::route::draw::{self, MARGIN, TITLE, TITLE_TOP};
use super::route::face;
use super::route::kit::Ink;
use super::theme::Rgba;
use oag_display::space::SCREEN;

/// Where the text and the buttons start, right of the route.
pub const LEFT: f32 = 31.0;
/// Where they end.
pub const RIGHT: f32 = SCREEN.0 - MARGIN;
/// The route's way down, left of them.
const ROUTE: f32 = 18.0;
const TRACK: f32 = 5.0;
/// The stops' size against the cards'.
const STOP: f32 = 0.75;
/// The first line of text under a title, and on a screen without one.
const UNDER_TITLE: f32 = 74.0;
const NO_TITLE: f32 = 44.0;
/// The most letters set as a title: more would be no larger than the text.
pub const TITLE_LETTERS: usize = 36;
/// How far the text follows the title up on a window taller than the grid. Past that it stays
/// about the middle, where a hand holding a phone upright reaches it.
const FOLLOW: f32 = 60.0;

/// The letters a line of text holds at `scale`.
#[must_use]
pub fn columns(scale: f32) -> usize {
    ((RIGHT - LEFT) / (6.0 * scale)) as usize
}

/// A screen being drawn.
#[allow(missing_debug_implementations)]
pub struct Page<'a> {
    ink: Ink<'a>,
    chooser: &'a Chooser,
    /// The lowest stop so far.
    end: f32,
    stops: Vec<([f32; 2], f32, bool)>,
    faults: Vec<f32>,
    /// Where the route comes in.
    entry: f32,
}

impl Chooser {
    /// An empty screen with the header, and `title` where there is one.
    #[must_use]
    pub fn page<'a>(&'a self, sheet: &'a Sheet, title: &str, color: Rgba) -> Page<'a> {
        let (extra, side) = self.bands;
        let mut ink = Ink::new(sheet, self.art_pixels, self.theme);
        let ground = [-side, -extra, SCREEN.0 + 2.0 * side, SCREEN.1 + 2.0 * extra];
        ink.fill(ground, self.theme.background);
        self.page_header(&mut ink);
        let room = [MARGIN, TITLE_TOP - extra, SCREEN.0 - 2.0 * MARGIN, TITLE];
        let (before, turned, shown) = self.title_turn(title);
        let color = [color[0], color[1], color[2], color[3] * shown];
        face::turn(&mut ink, &before, title, room, color, turned);
        let top = self.page_top(!title.is_empty());
        Page {
            ink,
            chooser: self,
            end: top,
            stops: Vec::new(),
            faults: Vec::new(),
            entry: if title.is_empty() {
                top - 14.0
            } else {
                TITLE_TOP + TITLE + 6.0 - extra
            },
        }
    }

    /// The mark, the program's name and the build along the top edge.
    pub(super) fn page_header(&self, ink: &mut Ink) {
        let y = 8.0 - self.bands.0;
        let color = self.theme.text;
        ink.mark([MARGIN, y], color);
        ink.small([MARGIN + 9.0, y], Align::Left, color, "OPENANTIGRAV", 200.0);
        ink.small([RIGHT, y], Align::Right, color, &self.build_text(), 200.0);
    }

    /// Where a page's text starts.
    #[must_use]
    pub fn page_top(&self, titled: bool) -> f32 {
        let top = if titled { UNDER_TITLE } else { NO_TITLE };
        top - self.bands.0.min(FOLLOW)
    }

    /// `out` with the note a file being dragged over the window gets.
    #[must_use]
    pub fn with_drop_note(&self, out: Vec<Draw>, sheet: &Sheet) -> Vec<Draw> {
        if !self.hovering {
            return out;
        }
        let mut ink = Ink::new(sheet, self.art_pixels, self.theme);
        ink.out = out;
        let y = SCREEN.1 + self.bands.0 - 54.0;
        ink.band(
            [MARGIN, y, SCREEN.0 - 2.0 * MARGIN, 32.0],
            &self.indexes.words.say("OAG_ADD_DROP_NOTE"),
        );
        ink.out
    }

    pub(super) fn edges(&self) -> draw::Edges {
        draw::edges(
            self.bands.0,
            self.art_pixels,
            self.build_letters(),
            self.shows_add_button()
                .then(|| self.add_button_label())
                .as_deref(),
        )
    }
}

impl Page<'_> {
    pub fn text(&mut self, at: [f32; 2], scale: f32, color: Rgba, body: &str) {
        self.ink.text(at, scale, Align::Left, color, body);
    }

    /// Marks the line of text at `y` as one that says what is wrong.
    pub fn fault(&mut self, y: f32) {
        self.faults.push(y);
        self.end = self.end.max(y);
    }

    /// A button that is a stop on the route.
    pub fn button(&mut self, rect: [f32; 4], scale: f32, label: &str, focused: bool) {
        self.ink.button(rect, scale, label, focused);
        self.stop(rect[1] + rect[3] / 2.0, STOP, focused);
    }

    /// A button beside others: the signal goes to it when it has the focus.
    pub fn button_apart(&mut self, rect: [f32; 4], scale: f32, label: &str, focused: bool) {
        self.ink.button(rect, scale, label, focused);
        if focused {
            let at = [rect[0], rect[1] + rect[3] / 2.0];
            self.stops.push((at, STOP, true));
        }
    }

    /// A row of a table, `focused` or not: a stop when it can be chosen.
    pub(super) fn row(&mut self, y: f32, high: f32, focused: bool) {
        if focused {
            let color = self.ink.theme.focus;
            let rect = [LEFT - 5.0, y, RIGHT - LEFT + 5.0, high];
            self.ink.tag(rect, 4.0, color);
        }
        self.stop(y + high / 2.0, STOP * 0.8, focused);
    }

    fn stop(&mut self, y: f32, size: f32, focused: bool) {
        self.stops.push(([ROUTE, y], size, focused));
        self.end = self.end.max(y);
    }

    /// How far something is, from 0 to 1, with the signal at its head.
    pub fn progress(&mut self, y: f32, share: f32) {
        let (from, to) = (LEFT + 3.0, RIGHT - 8.0);
        let head = from + (to - from) * share.clamp(0.0, 1.0);
        let theme = self.ink.theme;
        self.ink.line(&[[from, y], [to, y]], TRACK, theme.track);
        self.ink.line(&[[from, y], [head, y]], TRACK, theme.line);
        self.stops.push(([head, y], STOP, true));
    }

    pub(super) fn drawn(&self) -> usize {
        self.ink.out.len()
    }

    /// The route under everything but the ground, its stops over it.
    #[must_use]
    pub fn finish(mut self) -> Vec<Draw> {
        let theme = self.ink.theme;
        let left = -self.chooser.bands.0.max(self.chooser.bands.1) - TRACK;
        let bend = 8.0;
        // With nothing to stop at it runs on through the screen.
        let points = if self.stops.is_empty() && self.faults.is_empty() {
            vec![
                [left, self.entry],
                [SCREEN.0 + self.chooser.bands.1 + TRACK, self.entry],
            ]
        } else {
            vec![
                [left, self.entry],
                [ROUTE - bend, self.entry],
                [ROUTE, self.entry + bend],
                [ROUTE, self.end],
            ]
        };
        self.ink.line(&points, TRACK, theme.line);
        for y in std::mem::take(&mut self.faults) {
            self.ink
                .fill([ROUTE - 5.0, y - 1.5, 10.0, 10.0], theme.background);
            self.ink
                .tag([ROUTE - 4.0, y - 0.5, 8.0, 8.0], 2.5, theme.error);
        }
        for (at, size, focused) in std::mem::take(&mut self.stops) {
            if focused {
                self.ink.signal(at, size);
            } else {
                self.ink.station(at, size);
            }
        }
        self.ink.out
    }
}

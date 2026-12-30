//! The hub as a draw list, on the disc's 960 by 544 grid.

use oag_core::buttons::Button;
use oag_title::pause_menu::options_hub::HubSource;
use oag_ui::frontend::{Align, Draw, Placed, label_under_tile};
use oag_ui::menu::{Entry, Layers, Menu, Value};
use oag_ui::screen::argb_to_rgba;

use super::Hub;
use super::sheets::{Item, Kind, Sheet};
use crate::campaign::draw::{fill_draw, image_draw, text_draw};

/// The page arrows' picture.
pub(super) const ARROW: &str = r"Data\FE\NewImages\Arrow.gtf";
/// The tick, where the disc's `continueButton` stands.
pub(super) const TICK: [f32; 4] = [820.0, 430.0, 120.0, 95.0];
pub(super) const ARROW_BACK: [f32; 4] = [430.0, 440.0, 44.0, 48.0];
pub(super) const ARROW_FORWARD: [f32; 4] = [774.0, 440.0, 44.0, 48.0];
/// The middle of the content column, between the arrows.
const MIDDLE: f32 = 621.0;

/// The click target of the dot standing for page `n` of `len`: as wide as the dots' pitch.
/// On a page with a bar along the bottom the dots are the only way a pointer turns the page.
pub(super) fn dot_rect(sheet: &Sheet, n: usize, len: usize) -> [f32; 4] {
    let y = if over_bar(sheet) { 422.5 } else { 495.0 };
    let x = MIDDLE + (n as f32 - len.saturating_sub(1) as f32 * 0.5) * 20.0;
    [x - 10.0, y - 12.0, 20.0, 24.0]
}

/// Whether the page has a bar where the arrows and the page's name would stand.
fn over_bar(sheet: &Sheet) -> bool {
    sheet.audio || sheet.items.iter().any(|item| item.kind == Kind::Slider)
}
/// The disc's grid.
const GRID: [f32; 2] = [960.0, 544.0];
/// The widest a tile's word is drawn: the tiles' pitch less a gap.
const LABEL_WIDTH: f32 = 116.0;
/// Text scales against the menus' face, and how far the pen stands above a capital at scale 1.
const ROW_SCALE: f32 = 0.5;
const PEN_ABOVE_CAPS: f32 = 10.0;
const CAPS: f32 = 22.0;

pub(super) fn tile_rect(tile: usize) -> [f32; 4] {
    let (column, row) = (tile % 3, tile / 3);
    [
        45.0 + 125.0 * column as f32,
        110.0 + 132.0 * row as f32,
        95.0,
        95.0,
    ]
}

/// The title's colours, as RGBA.
#[derive(Debug, Clone, Copy)]
pub(super) struct HubInk {
    /// `Blue2048`: a tile or a row at rest.
    pub rest: [f32; 4],
    /// `Orange2048`: the chosen and the focused.
    pub cursor: [f32; 4],
    /// `Grey2048`: a control that cannot move, and an unfocused slider's value.
    pub inactive: [f32; 4],
}

/// What [`Hub::draw`] reads besides the tree.
pub struct HubView<'a> {
    /// A string's width at scale 1.
    pub measure: &'a dyn Fn(&str) -> f32,
    /// Whether the pad spoke last: the cursor shows only then.
    pub pad_cursor: bool,
    /// The keys bound to a button, for a binding row.
    pub bound: &'a dyn Fn(Button) -> Vec<&'static str>,
}

impl std::fmt::Debug for HubView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HubView")
            .field("pad_cursor", &self.pad_cursor)
            .finish_non_exhaustive()
    }
}

const WHITE: [f32; 4] = [1.0; 4];

struct Painter<'a, 'v> {
    view: &'a HubView<'v>,
    icons: &'a [(String, Placed)],
    out: Vec<Draw>,
}

impl Painter<'_, '_> {
    fn fill(&mut self, rect: [f32; 4], color: [f32; 4]) {
        self.out.push(Draw::Fill { rect, color });
    }

    /// Text whose capitals are centred on `middle`, shrunk to `limit` wide.
    fn words(&mut self, text: &str, x: f32, middle: f32, scale: f32, align: Align, limit: f32) {
        let wide = (self.view.measure)(text) * scale;
        let scale = if wide > limit {
            scale * limit / wide
        } else {
            scale
        };
        self.out.push(Draw::Text {
            x,
            y: middle - (PEN_ABOVE_CAPS + CAPS * 0.5) * scale,
            scale,
            color: WHITE,
            border: None,
            align,
            text: text.to_string(),
            wrap_width: None,
        });
    }

    /// `src` centred in `rect`, shrunk to `share` of it; `flip` mirrors it.
    fn picture(&mut self, src: &str, rect: [f32; 4], share: f32, flip: bool, color: [f32; 4]) {
        let cut = self.icons.iter().find(|(held, _)| held == src);
        let Some(placed) = cut.map(|(_, placed)| *placed) else {
            return;
        };
        let (w, h) = (placed.width as f32, placed.height as f32);
        let fit = (rect[2] * share / w).min(rect[3] * share / h);
        let (dw, dh) = (w * fit, h * fit);
        let uv = if flip {
            placed.sheet_rect([w, 0.0, -w, h])
        } else {
            placed.sheet_rect([0.0, 0.0, w, h])
        };
        self.out.push(Draw::Sprite {
            rect: [
                rect[0] + (rect[2] - dw) * 0.5,
                rect[1] + (rect[3] - dh) * 0.5,
                dw,
                dh,
            ],
            uv,
            color,
        });
    }
}

/// One picture of the strip.
pub(super) struct Cell {
    /// The index of its value in the row.
    pub value: usize,
    icon: &'static str,
    word: String,
    /// Whether the row is set to it.
    pub held: bool,
}

/// The index of the value of a slider row nearest to `share` of the bar.
pub(super) fn nearest_value(menu: &Menu, item: &Item, share: f32) -> Option<usize> {
    let Entry::Choice { values, .. } = menu.page().entries.get(item.row)? else {
        return None;
    };
    values
        .iter()
        .enumerate()
        .filter_map(|(at, choice)| Some((at, choice.value.parse::<f32>().ok()?)))
        .min_by(|a, b| {
            (a.1 - share * 100.0)
                .abs()
                .total_cmp(&(b.1 - share * 100.0).abs())
        })
        .map(|(at, _)| at)
}

/// The row's value as the menu words it, in the page's capitals. `switch` is off then on.
fn shown(entry: &Entry, switch: &[String; 2]) -> Option<String> {
    if let Entry::Choice {
        values, current, ..
    } = entry
    {
        return values
            .get(*current)
            .map(|choice| choice.label.to_uppercase());
    }
    match entry.value()? {
        Value::Text(text) => Some(text.to_uppercase()),
        Value::Flag(on) => Some(switch[usize::from(on)].to_uppercase()),
    }
}

impl Hub {
    /// The page, over the parked race.
    #[must_use]
    pub fn draw(&self, menu: &Menu, view: &HubView<'_>) -> Layers {
        let layout = &self.screens.chrome;
        let mut chrome = Painter {
            view,
            icons: &self.icons,
            out: Vec::new(),
        };
        if !self.racing {
            // The front end's own screens are white; the veil is for a race behind the page.
            chrome.fill([0.0, 0.0, GRID[0], GRID[1]], WHITE);
        }
        let mut body = Painter {
            view,
            icons: &self.icons,
            out: Vec::new(),
        };
        // The header and its panel stay with the content they back: as chrome they would move
        // to a tall window's top edge and leave the tile words over the bare backdrop.
        for fill in &layout.screen.fills {
            let [_, _, width, height] = fill.rect((GRID[0], GRID[1]));
            if self.racing || width < GRID[0] || height < GRID[1] * 0.5 {
                body.out.push(fill_draw(fill));
            }
        }
        for image in &layout.screen.images {
            if let Some(placed) = self.placed(&image.src) {
                body.out.push(image_draw(image, placed));
            }
        }
        for text in &layout.screen.texts {
            if let Some(content) = text.string.as_deref() {
                body.out.push(text_draw(text, content, layout));
            }
        }
        self.tiles(menu, &mut body);
        for button in &layout.screen.touch_buttons {
            if button.name.as_deref() == Some("continueButton") {
                body.fill(TICK, self.screens.ink.rest);
                if let Some(src) = button.src.as_deref() {
                    body.picture(src, TICK, 0.6, false, argb_to_rgba(button.color));
                }
            }
        }
        let sheets = self.sheets(menu, self.tile);
        if let Some(sheet) = sheets.get(self.sheet) {
            self.content(menu, sheet, &mut body);
            self.page_controls(&sheets, sheet, &mut body);
        }
        Layers {
            chrome: chrome.out,
            body: body.out,
            ..Layers::default()
        }
    }

    fn tiles(&self, menu: &Menu, paint: &mut Painter<'_, '_>) {
        let ink = self.screens.ink;
        for (at, tile) in self.screens.table.tiles.iter().enumerate() {
            let rect = tile_rect(at);
            paint.fill(
                rect,
                if at == self.tile {
                    ink.cursor
                } else {
                    ink.rest
                },
            );
            paint.picture(tile.icon, rect, 0.66, false, WHITE);
            let word = self.screens.words[at]
                .clone()
                .or_else(|| match tile.source {
                    HubSource::Page(id) => menu
                        .definition()
                        .pages
                        .iter()
                        .find(|page| page.id == id)
                        .map(|page| page.title.clone()),
                    HubSource::Setting(key) => menu
                        .definition()
                        .pages
                        .iter()
                        .flat_map(|page| &page.entries)
                        .find(|entry| entry.setting() == Some(key))
                        .map(|entry| entry.label().to_string()),
                });
            if let Some(word) = word {
                let mut label = label_under_tile(rect, word, ink.rest, None, true, None);
                // A long word shrinks before it reaches its neighbour's.
                if let Draw::Text { text, scale, .. } = &mut label {
                    let wide = (paint.view.measure)(text) * *scale;
                    *scale *= (LABEL_WIDTH / wide).min(1.0);
                }
                paint.out.push(label);
            }
        }
    }

    fn content(&self, menu: &Menu, sheet: &Sheet, paint: &mut Painter<'_, '_>) {
        let ink = self.screens.ink;
        let lit = |at: usize| !self.on_tiles && at == self.item && paint.view.pad_cursor;
        let lit: Vec<bool> = (0..sheet.items.len()).map(lit).collect();
        for (at, item) in sheet.items.iter().enumerate() {
            let focused = lit[at];
            let [x, y, w, h] = item.rect;
            let entry = menu.page().entries.get(item.row);
            match item.kind {
                Kind::Slider => {
                    let Some(entry) = entry else { continue };
                    let value = entry
                        .chosen()
                        .and_then(|value| match value {
                            Value::Text(text) => text.parse::<f32>().ok(),
                            Value::Flag(_) => None,
                        })
                        .unwrap_or(0.0);
                    paint.fill(item.rect, ink.rest);
                    paint.fill(
                        [x, y, w * (value / 100.0).clamp(0.0, 1.0), h],
                        if focused { ink.cursor } else { ink.inactive },
                    );
                    let words = format!("{} {value}%", entry.label());
                    paint.words(
                        &words,
                        x + w * 0.5,
                        y + h * 0.5,
                        ROW_SCALE,
                        Align::Centre,
                        w,
                    );
                }
                Kind::Skip => {
                    self.music_button(paint, "Music Skip", &self.screens.skip, focused);
                }
                Kind::Order => {
                    let held = entry.and_then(Entry::chosen);
                    for (which, name) in ["Music Sequential", "Music Random"].iter().enumerate() {
                        let random = which == 1;
                        let on = matches!(&held, Some(Value::Text(v)) if (v == "random") == random);
                        self.music_button(paint, name, &self.screens.orders[which], on);
                    }
                    // The cursor on the pair is a bar under the one held.
                    let at = usize::from(matches!(&held, Some(Value::Text(v)) if v == "random"));
                    if focused
                        && let Some((held, _)) = self
                            .screens
                            .audio_button(["Music Sequential", "Music Random"][at])
                    {
                        paint.fill([held[0], y + h + 2.0, held[2], 4.0], ink.cursor);
                    }
                }
                Kind::Strip => self.strip(menu, item, focused, paint),
                Kind::Row => {
                    if let Some(entry) = entry {
                        let summary = self.summary(menu, entry);
                        let look = RowLook {
                            ink: self.screens.ink,
                            switch: &self.screens.switch,
                            summary,
                            focused,
                        };
                        row(menu, look, item, entry, paint);
                    }
                }
            }
        }
        if self.racing && (sheet.audio || sheet.items.iter().any(|item| item.kind == Kind::Slider))
        {
            self.song_bar(paint);
        }
    }

    /// The strip's row as its pictures, left to right in the title's order.
    pub(super) fn strip_cells(&self, menu: &Menu, item: &Item) -> Vec<Cell> {
        let Some(Entry::Choice {
            values, current, ..
        }) = menu.page().entries.get(item.row)
        else {
            return Vec::new();
        };
        self.screens
            .table
            .strip
            .choices
            .iter()
            .filter_map(|&(value, icon)| {
                let at = values.iter().position(|choice| choice.value == value)?;
                Some(Cell {
                    value: at,
                    icon,
                    word: values[at].label.to_uppercase(),
                    held: at == *current,
                })
            })
            .collect()
    }

    fn strip(&self, menu: &Menu, item: &Item, focused: bool, paint: &mut Painter<'_, '_>) {
        let cells = self.strip_cells(menu, item);
        let [x, y, w, h] = item.rect;
        let wide = w / cells.len().max(1) as f32;
        for (n, cell) in cells.iter().enumerate() {
            let left = x + n as f32 * wide;
            let color = if cell.held {
                self.screens.ink.cursor
            } else {
                self.screens.ink.rest
            };
            paint.fill([left, y, wide, h], color);
            paint.picture(
                cell.icon,
                [left, y + 6.0, wide, h - 50.0],
                0.62,
                false,
                WHITE,
            );
            paint.words(
                &cell.word,
                left + wide * 0.5,
                y + h - 24.0,
                ROW_SCALE,
                Align::Centre,
                wide - 8.0,
            );
            if cell.held && focused {
                paint.fill([left, y + h + 2.0, wide, 4.0], self.screens.ink.cursor);
            }
        }
    }

    /// Which switches of the page a row opens are on, where the title says to show it: the
    /// one's name, or how many of them.
    fn summary(&self, menu: &Menu, entry: &Entry) -> Option<String> {
        let Entry::Submenu { target, .. } = entry else {
            return None;
        };
        let page = &menu.definition().pages[*target];
        let &(_, prefix) = self
            .screens
            .table
            .summaries
            .iter()
            .find(|(id, _)| *id == page.id)?;
        let switches: Vec<(&str, bool)> = page
            .entries
            .iter()
            .filter_map(|entry| {
                entry.setting()?.strip_prefix(prefix)?.strip_prefix('.')?;
                let Entry::Choice {
                    values, current, ..
                } = entry
                else {
                    return None;
                };
                let on = values.get(*current)?.value == "on";
                Some((entry.label(), on))
            })
            .collect();
        let on: Vec<&str> = switches.iter().filter(|s| s.1).map(|s| s.0).collect();
        match on[..] {
            _ if switches.is_empty() => None,
            [only] => Some(only.to_uppercase()),
            _ => Some(format!("{}/{}", on.len(), switches.len())),
        }
    }

    fn music_button(&self, paint: &mut Painter<'_, '_>, name: &str, words: &str, on: bool) {
        let Some((rect, src)) = self.screens.audio_button(name) else {
            return;
        };
        let ink = self.screens.ink;
        paint.fill(rect, if on { ink.cursor } else { ink.rest });
        if let Some(src) = src {
            paint.picture(
                src,
                [rect[0] + 5.0, rect[1] + 10.0, 50.0, 75.0],
                0.9,
                false,
                WHITE,
            );
        }
        paint.words(
            words,
            rect[0] + 108.0,
            rect[1] + rect[3] * 0.5,
            0.4,
            Align::Centre,
            100.0,
        );
    }

    fn song_bar(&self, paint: &mut Painter<'_, '_>) {
        for fill in &self.screens.audio.screen.fills {
            paint.out.push(fill_draw(fill));
        }
        if let Some(song) = &self.song {
            paint.words(song, MIDDLE, 470.0, ROW_SCALE, Align::Centre, 350.0);
        }
    }

    fn page_controls(&self, sheets: &[Sheet], sheet: &Sheet, paint: &mut Painter<'_, '_>) {
        if sheets.len() < 2 && !sheet.opened {
            return;
        }
        let ink = self.screens.ink;
        let over_bar = over_bar(sheet);
        let pages = if sheets.len() < 2 { 0 } else { sheets.len() };
        for n in 0..pages {
            let [x, y, w, h] = dot_rect(sheet, n, pages);
            paint.picture(
                self.screens.table.dot,
                [x + w * 0.5 - 5.0, y + h * 0.5 - 5.0, 10.0, 10.0],
                1.0,
                false,
                if n == self.sheet {
                    ink.cursor
                } else {
                    ink.rest
                },
            );
        }
        if over_bar {
            return;
        }
        if pages > 0 {
            paint.picture(ARROW, ARROW_BACK, 0.7, false, ink.rest);
            paint.picture(ARROW, ARROW_FORWARD, 0.7, true, ink.rest);
        }
        if let Some(name) = &sheet.name {
            paint.out.push(Draw::Text {
                x: MIDDLE,
                y: 455.0 - (PEN_ABOVE_CAPS * 0.6),
                scale: 0.6,
                color: ink.rest,
                border: None,
                align: Align::Centre,
                text: name.clone(),
                wrap_width: None,
            });
        }
    }
}

/// How a row looks beyond its own entry.
struct RowLook<'a> {
    ink: HubInk,
    /// The words for a switch off and on.
    switch: &'a [String; 2],
    /// What stands for a value on a row that opens a page.
    summary: Option<String>,
    focused: bool,
}

/// One setting as a bar: its name on the left, its value on the right.
fn row(menu: &Menu, look: RowLook<'_>, item: &Item, entry: &Entry, paint: &mut Painter<'_, '_>) {
    let RowLook {
        ink,
        switch,
        summary,
        focused,
    } = look;
    let [x, y, w, h] = item.rect;
    let off = menu.is_disabled(entry);
    let color = if focused {
        ink.cursor
    } else if off {
        ink.inactive
    } else {
        ink.rest
    };
    paint.fill(item.rect, color);
    let middle = y + h * 0.5;
    let value = match entry {
        Entry::Binding { button, .. } => {
            let keys = (paint.view.bound)(*button);
            // The list's own word for a button with no key.
            Some(if keys.is_empty() {
                "UNBOUND".to_string()
            } else {
                keys.join(" / ")
            })
        }
        _ => shown(entry, switch).or(summary),
    };
    let taken = value
        .as_ref()
        .map_or(0.0, |v| (paint.view.measure)(v) * ROW_SCALE + 60.0);
    paint.words(
        entry.label(),
        x + 16.0,
        middle,
        ROW_SCALE,
        Align::Left,
        w - 32.0 - taken,
    );
    let Some(value) = value else {
        return;
    };
    if focused && entry.is_adjustable() && !off {
        let wide = ((paint.view.measure)(&value) * ROW_SCALE).min(w * 0.6);
        let right = x + w - 20.0;
        paint.picture(
            ARROW,
            [right - 12.0, y + 13.0, 12.0, h - 26.0],
            1.0,
            true,
            WHITE,
        );
        paint.words(
            &value,
            right - 20.0,
            middle,
            ROW_SCALE,
            Align::Right,
            w * 0.6,
        );
        paint.picture(
            ARROW,
            [right - 40.0 - wide, y + 13.0, 12.0, h - 26.0],
            1.0,
            false,
            WHITE,
        );
    } else {
        paint.words(
            &value,
            x + w - 16.0,
            middle,
            ROW_SCALE,
            Align::Right,
            w * 0.6,
        );
    }
}

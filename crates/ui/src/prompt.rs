//! Substitute button glyphs: PromptFont's, drawn where the disc's own
//! PlayStation glyph would be when the player is not holding a PlayStation pad.
//!
//! # How a string gets another controller's button
//!
//! The disc's strings embed a stand-in codepoint (`ε` in Pulse's "Press ε to
//! continue") and the face draws the PlayStation glyph for it. This module
//! adds, to every atlas that carries a stand-in, one extra cell per
//! (stand-in, substitute glyph) pair. Each extra cell is the substitute
//! scaled into **the disc glyph's own box and advance**, so swapping it in
//! cannot move a line, a centred prompt or a word-wrap. A cell lives under a
//! private-use codepoint ([`sub_char`]); [`Substitution::apply`] rewrites a
//! string's stand-ins to those codepoints just before it is drawn. Nothing
//! else about drawing text changes, and with no substitution active the text
//! is untouched, byte for byte.
//!
//! The art is PromptFont by Shinmera (SIL Open Font Licence, see
//! `licences/PromptFont-OFL.txt`), rasterised by `scripts/gen-prompt-glyphs.py`
//! into `assets/ui/prompts/`. Which glyph stands for which control on which
//! pad is [`glyph_name`]'s table, **chosen, not measured**: PromptFont's own glyph for each
//! control on each family, by the position of the control (the pad layer maps the south
//! button to cross whatever the pad prints on it). A Nintendo pad's south button is `B` and
//! its east one `A`, the reverse of an Xbox pad's; the keyboard family shows the bound key.

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::OnceLock;

use oag_gameplay::input::Button;
use oag_title::prompts::{Prompt, PromptFamily, Prompts, Scope};

use crate::font::{Atlas, Cell};

/// Transparent pixels left between glyphs [`Atlas::push_glyph`] adds.
const PEN_GUTTER: u32 = 2;

/// Where [`Atlas::push_glyph`] puts the next glyph.
#[derive(Debug, Clone, Copy)]
struct Pen {
    x: u32,
    y: u32,
    row: u32,
}

/// The side of one cell in the embedded art, in pixels.
pub const ART_CELL: usize = 48;

const ART: &[u8] = include_bytes!("../../../assets/ui/prompts/promptfont-subset.a8");
const INDEX: &str = include_str!("../../../assets/ui/prompts/promptfont-subset.idx");

/// The code-names in the art, in cell order.
fn names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        INDEX
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1))
            .collect()
    })
}

/// The art cell of the PromptFont glyph called `code_name`
/// (`"xbox-a"`, `"keyboard-enter"`...).
#[must_use]
pub fn art_index(code_name: &str) -> Option<usize> {
    names().iter().position(|name| *name == code_name)
}

/// The alpha of art cell `index`, [`ART_CELL`] squared bytes.
fn art(index: usize) -> &'static [u8] {
    &ART[index * ART_CELL * ART_CELL..(index + 1) * ART_CELL * ART_CELL]
}

/// The private-use codepoint the cell for (`stand_in`'th stand-in of a
/// title's table, art cell `art_index`) is stored under.
#[must_use]
pub fn sub_char(stand_in: usize, art_index: usize) -> char {
    char::from_u32(0xF_0000 + (stand_in * 64 + art_index) as u32).unwrap_or('\u{fffd}')
}

/// The ink's bounding box in an art cell: `(left, top, width, height)`.
fn ink_box(cell: &[u8]) -> (usize, usize, usize, usize) {
    let (mut left, mut top, mut right, mut bottom) = (ART_CELL, ART_CELL, 0, 0);
    for y in 0..ART_CELL {
        for x in 0..ART_CELL {
            if cell[y * ART_CELL + x] != 0 {
                left = left.min(x);
                right = right.max(x + 1);
                top = top.min(y);
                bottom = bottom.max(y + 1);
            }
        }
    }
    if right <= left {
        return (0, 0, ART_CELL, ART_CELL);
    }
    (left, top, right - left, bottom - top)
}

/// Art cell `index` scaled to fit a `width` x `height` box, centred, by area
/// averaging so a 12-pixel cross stays a cross.
fn fitted(index: usize, width: usize, height: usize) -> Vec<u8> {
    let cell = art(index);
    let (left, top, ink_w, ink_h) = ink_box(cell);
    let scale = (width as f32 / ink_w as f32).min(height as f32 / ink_h as f32);
    let out_w = ((ink_w as f32 * scale).round() as usize).clamp(1, width);
    let out_h = ((ink_h as f32 * scale).round() as usize).clamp(1, height);
    let (pad_x, pad_y) = ((width - out_w) / 2, (height - out_h) / 2);
    let mut out = vec![0u8; width * height];
    for oy in 0..out_h {
        for ox in 0..out_w {
            let (x0, x1) = (ox * ink_w / out_w, ((ox + 1) * ink_w).div_ceil(out_w));
            let (y0, y1) = (oy * ink_h / out_h, ((oy + 1) * ink_h).div_ceil(out_h));
            let (mut sum, mut count) = (0u32, 0u32);
            for y in y0..y1.max(y0 + 1) {
                for x in x0..x1.max(x0 + 1) {
                    sum += u32::from(
                        cell[(top + y.min(ink_h - 1)) * ART_CELL + left + x.min(ink_w - 1)],
                    );
                    count += 1;
                }
            }
            out[(pad_y + oy) * width + pad_x + ox] = (sum / count.max(1)) as u8;
        }
    }
    out
}

/// The PromptFont code-name for a key's name as `oag_input::keys` spells it.
fn key_glyph(name: &str) -> String {
    match name {
        "UP" | "DOWN" | "LEFT" | "RIGHT" | "ENTER" | "BACKSPACE" | "SPACE" | "TAB" => {
            format!("keyboard-{}", name.to_ascii_lowercase())
        }
        letter if letter.len() == 1 => format!("keyboard-{}", letter.to_ascii_lowercase()),
        _ => "keyboard-key".to_string(),
    }
}

/// The PromptFont glyph for `prompt` on `family`, by code-name.
///
/// `key` is the name of the key bound to the prompt's button, for the
/// keyboard family; a button with no key bound shows PromptFont's blank key.
#[must_use]
pub fn glyph_name(prompt: Prompt, family: PromptFamily, key: Option<&str>) -> String {
    let fixed = |name: &str| name.to_string();
    match (family, prompt) {
        (PromptFamily::Keyboard, _) => key_glyph(key.unwrap_or("")),
        (_, Prompt::Up) => fixed("dpad-up"),
        (_, Prompt::Down) => fixed("dpad-down"),
        (_, Prompt::Left) => fixed("dpad-left"),
        (_, Prompt::Right) => fixed("dpad-right"),
        (PromptFamily::Playstation, Prompt::Cross) => fixed("sony-a"),
        (PromptFamily::Playstation, Prompt::Circle) => fixed("sony-b"),
        (PromptFamily::Playstation, Prompt::Square) => fixed("sony-x"),
        (PromptFamily::Playstation, Prompt::Triangle) => fixed("sony-y"),
        (PromptFamily::Playstation, Prompt::L) => fixed("sony-left-shoulder"),
        (PromptFamily::Playstation, Prompt::R) => fixed("sony-right-shoulder"),
        (PromptFamily::Xbox, Prompt::Cross) => fixed("xbox-a"),
        (PromptFamily::Xbox, Prompt::Circle) => fixed("xbox-b"),
        (PromptFamily::Xbox, Prompt::Square) => fixed("xbox-x"),
        (PromptFamily::Xbox, Prompt::Triangle) => fixed("xbox-y"),
        (PromptFamily::Xbox, Prompt::L) => fixed("xbox-left-shoulder"),
        (PromptFamily::Xbox, Prompt::R) => fixed("xbox-right-shoulder"),
        // The south button is labelled B, the east one A; PromptFont has no
        // Nintendo-coloured face glyphs, so the lettered discs stand in.
        (PromptFamily::Nintendo, Prompt::Cross) => fixed("xbox-b"),
        (PromptFamily::Nintendo, Prompt::Circle) => fixed("xbox-a"),
        (PromptFamily::Nintendo, Prompt::Square) => fixed("xbox-y"),
        (PromptFamily::Nintendo, Prompt::Triangle) => fixed("xbox-x"),
        (PromptFamily::Nintendo, Prompt::L) => fixed("nintendo-left-shoulder"),
        (PromptFamily::Nintendo, Prompt::R) => fixed("nintendo-right-shoulder"),
    }
}

impl Substitution {
    /// `prompts`' stand-ins drawn as `family`'s glyphs. `shown` answers which control's glyph
    /// stands for the one the disc wrote, and `bound_keys` which keys the keyboard binds to a
    /// button; only the keyboard family reads it.
    #[must_use]
    pub fn of_family(
        prompts: &Prompts,
        family: PromptFamily,
        shown: &dyn Fn(Prompt) -> Prompt,
        bound_keys: &dyn Fn(Button) -> Vec<&'static str>,
    ) -> Self {
        let mut out = Self::reading(prompts);
        for (index, (_, authored)) in prompts.glyphs.iter().enumerate() {
            let prompt = shown(*authored);
            let key = bound_keys(crate::hints::button_of(prompt))
                .into_iter()
                .next();
            let name = glyph_name(prompt, family, key);
            out = out.with(prompts, index, art_index(&name), prompt);
        }
        out
    }
}

impl Atlas {
    /// Where [`Self::push_glyph`] starts: below everything already here.
    fn pen(&self) -> Pen {
        Pen {
            x: 0,
            y: self.height + PEN_GUTTER,
            row: 0,
        }
    }

    /// Appends a glyph of `alpha` (`width` x `height`, row-major) under `ch`.
    ///
    /// For glyphs this build adds beside the disc's own - see
    /// [`crate::prompt`]. Packed left to right in rows with a transparent
    /// gutter, so linear filtering cannot pull a neighbour in; the atlas grows
    /// downward, which leaves every existing cell where it was.
    fn push_glyph(
        &mut self,
        pen: &mut Pen,
        ch: char,
        (width, height): (u32, u32),
        (advance, bearing, ink): (f32, f32, f32),
        alpha: &[u8],
    ) {
        if pen.x + width > self.width {
            pen.y += pen.row + PEN_GUTTER;
            pen.x = 0;
            pen.row = 0;
        }
        let needed = pen.y + height + PEN_GUTTER;
        if needed > self.height {
            self.height = needed;
            Arc::make_mut(&mut self.coverage).resize((self.width * self.height) as usize, 0);
            Arc::make_mut(&mut self.luma).resize((self.width * self.height) as usize, 0);
        }
        for row in 0..height {
            for column in 0..width {
                let at = ((pen.y + row) * self.width + pen.x + column) as usize;
                Arc::make_mut(&mut self.coverage)[at] = alpha[(row * width + column) as usize];
                // An outlined face takes opacity from this plane alone, so its mask must end
                // where the ink does; a one-pass face reads it as colour and stays solid body.
                Arc::make_mut(&mut self.luma)[at] = if self.is_outlined() {
                    alpha[(row * width + column) as usize]
                } else {
                    255
                };
            }
        }
        self.glyphs.insert(
            ch,
            Cell {
                x: pen.x,
                y: pen.y,
                width,
                height,
                advance,
                bearing,
                ink,
                extend: 0,
            },
        );
        pen.x += width + PEN_GUTTER;
        pen.row = pen.row.max(height);
    }

    /// The stand-in cell a face without one gets under [`Scope::Drawn`]: PromptFont's
    /// PlayStation glyph for `prompt`, centred on the face's capitals, in a box the face's own
    /// line high. `None` for a prompt with no art, or a face with no `H` to measure.
    ///
    /// The size against the capitals is **chosen, not measured**.
    fn drawn_stand_in(&self, prompt: Prompt) -> Option<(Cell, Vec<u8>)> {
        let name = match prompt {
            Prompt::Cross => "sony-a",
            Prompt::Circle => "sony-b",
            Prompt::Square => "sony-x",
            Prompt::Triangle => "sony-y",
            _ => return None,
        };
        let art_cell = art_index(name)?;
        let capital = self.cell('H')?;
        let mut rows = (0..capital.height).filter(|row| {
            (0..capital.width).any(|column| {
                let at = (capital.y + row) * self.width + capital.x + column;
                self.coverage[at as usize] > 127
            })
        });
        let top = rows.next()?;
        let bottom = rows.next_back().unwrap_or(top) + 1;
        let size = (((bottom - top) as f32 * 1.4).round() as u32).clamp(1, capital.height);
        let from = ((top + bottom) / 2)
            .saturating_sub(size / 2)
            .min(capital.height - size);
        let glyph = fitted(art_cell, size as usize, size as usize);
        let mut alpha = vec![0u8; (size * capital.height) as usize];
        alpha[(from * size) as usize..((from + size) * size) as usize].copy_from_slice(&glyph);
        let cell = Cell {
            width: size,
            advance: size as f32 + 2.0,
            bearing: 0.0,
            ink: size as f32,
            extend: 0,
            ..capital
        };
        Some((cell, alpha))
    }

    /// This atlas with, for every stand-in `prompts` lists that it has a
    /// glyph for, one extra cell per art glyph at the stand-in's own size.
    ///
    /// A stand-in the atlas lacks gets none, so a face that never carried the
    /// glyph is not given one; under [`Scope::Drawn`] the face is given the stand-in's cell
    /// first (see [`Self::drawn_stand_in`]).
    #[must_use]
    pub fn with_prompts(mut self, prompts: &Prompts) -> Self {
        let mut pen = self.pen();
        for (index, (stand_in, prompt)) in prompts.glyphs.iter().enumerate() {
            // The key as written: the lookup folds case, and a Latin face's capital Epsilon
            // is a letter, not the cross.
            if !self.glyphs.contains_key(stand_in)
                && prompts.scope == Scope::Drawn
                && let Some((cell, alpha)) = self.drawn_stand_in(*prompt)
            {
                self.push_glyph(
                    &mut pen,
                    *stand_in,
                    (cell.width, cell.height),
                    (cell.advance, cell.bearing, cell.ink),
                    &alpha,
                );
            }
            let Some(cell) = self.cell(*stand_in) else {
                continue;
            };
            for art_cell in 0..names().len().min(64) {
                let alpha = fitted(art_cell, cell.width as usize, cell.height as usize);
                self.push_glyph(
                    &mut pen,
                    sub_char(index, art_cell),
                    (cell.width, cell.height),
                    (cell.advance, cell.bearing, cell.ink),
                    &alpha,
                );
            }
        }
        self
    }
}

/// Which art glyph replaces each of a title's stand-ins right now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Substitution {
    /// `(stand-in, replacement)`, the replacement a [`sub_char`].
    pairs: Vec<(char, char)>,
    /// The control each replacement glyph depicts, by stand-in: what [`Self::button_drawn`]
    /// answers for a stand-in this substitution redraws.
    depicted: Vec<(char, Prompt)>,
    scope: Option<Scope>,
    /// The title's table, so the glyphs left as the disc draws them can be read as well.
    table: Option<Prompts>,
}

impl Substitution {
    /// No substitution: every string draws as the disc wrote it.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// Nothing replaced, but `prompts` known: every glyph draws as the disc wrote it and
    /// [`Self::button_drawn`] reads it by the table.
    #[must_use]
    pub fn reading(prompts: &Prompts) -> Self {
        Self {
            scope: Some(prompts.scope),
            table: Some(*prompts),
            ..Self::default()
        }
    }

    /// Replaces stand-in number `index` of `prompts` with art cell
    /// `art_cell`, a glyph that depicts `depicts`. A prompt with no art is left as the disc
    /// draws it.
    #[must_use]
    pub fn with(
        mut self,
        prompts: &Prompts,
        index: usize,
        art_cell: Option<usize>,
        depicts: Prompt,
    ) -> Self {
        self.scope = Some(prompts.scope);
        self.table = Some(*prompts);
        if let (Some((stand_in, _)), Some(art_cell)) = (prompts.glyphs.get(index), art_cell) {
            self.pairs.push((*stand_in, sub_char(index, art_cell)));
            self.depicted.push((*stand_in, depicts));
        }
        self
    }

    /// The disc's own glyphs with the stand-ins for `a` and `b` exchanged: the circle's glyph
    /// where the triangle's was written, and the reverse. Nothing when the table lacks either
    /// ([`Prompts::UNREAD`], a title that has not read its glyphs).
    #[must_use]
    pub fn exchanging(prompts: &Prompts, a: Prompt, b: Prompt) -> Self {
        let all = |wanted: Prompt| {
            prompts
                .glyphs
                .iter()
                .filter(move |(_, prompt)| *prompt == wanted)
                .map(|&(stand_in, _)| stand_in)
                .collect::<Vec<_>>()
        };
        let (of_a, of_b) = (all(a), all(b));
        if of_a.is_empty() || of_b.is_empty() {
            return Self::none();
        }
        // The k-th stand-in of one control is drawn as the k-th of the other, in whichever face
        // it is: a title that has two styles of glyph (Pure's menus and its footers) lists them
        // in the same order, so a style keeps its own.
        let mut pairs = Vec::new();
        let mut depicted = Vec::new();
        for (from, to, shown) in [(&of_a, &of_b, b), (&of_b, &of_a, a)] {
            for (k, &stand_in) in from.iter().enumerate() {
                pairs.push((stand_in, to[k.min(to.len() - 1)]));
                depicted.push((stand_in, shown));
            }
        }
        Self {
            pairs,
            depicted,
            scope: Some(prompts.scope),
            table: Some(*prompts),
        }
    }

    /// The control the glyph drawn for `ch` depicts: the replacement's when this substitution
    /// redraws `ch`, else the disc's own. `None` for a letter, which includes a stand-in in a
    /// face the title's table does not hold glyphs in (`in_buttons_face` is whether the text is
    /// drawn in the title's buttons face, as for [`Self::apply`]).
    #[must_use]
    pub fn button_drawn(&self, ch: char, in_buttons_face: bool) -> Option<Prompt> {
        if self.scope == Some(Scope::ButtonsFace) && !in_buttons_face {
            return None;
        }
        if let Some(&(_, prompt)) = self.depicted.iter().find(|(stand_in, _)| *stand_in == ch) {
            return Some(prompt);
        }
        self.table?.prompt_of(ch)
    }

    /// Whether the title's glyphs are known, so [`Self::button_drawn`] can answer.
    #[must_use]
    pub fn reads_prompts(&self) -> bool {
        self.table.is_some_and(|table| !table.glyphs.is_empty())
    }

    /// Whether this changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.pairs.is_empty()
    }

    /// `text` with its stand-ins swapped. `in_buttons_face` is whether the
    /// text is drawn in the title's buttons face, which a
    /// [`Scope::ButtonsFace`] table requires.
    #[must_use]
    pub fn apply<'a>(&self, text: &'a str, in_buttons_face: bool) -> Cow<'a, str> {
        if self.pairs.is_empty() || (self.scope == Some(Scope::ButtonsFace) && !in_buttons_face) {
            return Cow::Borrowed(text);
        }
        if !text
            .chars()
            .any(|c| self.pairs.iter().any(|(s, _)| *s == c))
        {
            return Cow::Borrowed(text);
        }
        Cow::Owned(
            text.chars()
                .map(|c| {
                    self.pairs
                        .iter()
                        .find(|(stand_in, _)| *stand_in == c)
                        .map_or(c, |&(_, replacement)| replacement)
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests;

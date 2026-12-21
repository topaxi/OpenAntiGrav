//! Prototype B's title lettering: Unbounded ExtraBold (`licences/Unbounded-OFL.txt`), its capitals
//! kept as outlines in `unbounded.txt` and rasterised once per size on the art worker.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use oag_hud::sprite::DecodedImage;
use oag_ui::frontend::Draw;

use super::kit::{self, Ink, Rgba};

/// Capital heights in pixels a letter is kept at: the sheet has no mip levels.
const SIZES: [u32; 3] = [48, 104, 200];
/// How far a cell reaches above the capitals and below the baseline, as shares of their height.
const ABOVE: f32 = 0.1;
const BELOW: f32 = 0.3;
const PAD: f32 = 2.0;
/// The pixels of a grid unit [`SIZES`] is chosen for.
const PIXELS: f32 = 4.0;

struct Glyph {
    advance: f32,
    left: f32,
    right: f32,
    path: &'static str,
}

/// The face, in font units.
struct Face {
    cap: f32,
    space: f32,
    glyphs: BTreeMap<char, Glyph>,
    kerns: BTreeMap<(char, char), f32>,
}

fn face() -> &'static Face {
    static FACE: OnceLock<Face> = OnceLock::new();
    FACE.get_or_init(|| parse(include_str!("unbounded.txt")))
}

fn parse(text: &'static str) -> Face {
    let mut face = Face {
        cap: 1.0,
        space: 0.0,
        glyphs: BTreeMap::new(),
        kerns: BTreeMap::new(),
    };
    let number = |s: Option<&str>| s.and_then(|s| s.parse().ok()).unwrap_or(0.0);
    for line in text.lines() {
        let mut parts = line.splitn(6, ' ');
        match parts.next() {
            Some("cap") => face.cap = number(parts.next()),
            Some("space") => face.space = number(parts.next()),
            Some("glyph") => {
                let letter = parts.next().and_then(|s| s.chars().next());
                let glyph = Glyph {
                    advance: number(parts.next()),
                    left: number(parts.next()),
                    right: number(parts.next()),
                    path: parts.next().unwrap_or(""),
                };
                face.glyphs.extend(letter.map(|letter| (letter, glyph)));
            }
            Some("kern") => {
                let mut pair = parts.next().unwrap_or("").chars();
                if let (Some(a), Some(b)) = (pair.next(), pair.next()) {
                    face.kerns.insert((a, b), number(parts.next()));
                }
            }
            _ => {}
        }
    }
    face
}

fn key(letter: char, size: u32) -> String {
    format!("proto:title:{letter}:{size}")
}

/// A cell's size in pixels at `size`.
fn cell(face: &Face, glyph: &Glyph, size: u32) -> (u32, u32) {
    let size = size as f32;
    (
        ((glyph.right - glyph.left) * size / face.cap + 2.0 * PAD).ceil() as u32,
        ((1.0 + ABOVE + BELOW) * size).ceil() as u32,
    )
}

/// The sheet entries: every letter at every size.
#[must_use]
pub fn artwork() -> Vec<DecodedImage> {
    let face = face();
    let mut out = Vec::new();
    for size in SIZES {
        let scale = size as f32 / face.cap;
        for (&letter, glyph) in &face.glyphs {
            let (width, height) = cell(face, glyph, size);
            let x = PAD - glyph.left * scale;
            let y = (1.0 + ABOVE) * size as f32;
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' fill='#fff'>\
                 <path transform='translate({x} {y}) scale({scale} -{scale})' d='{}'/></svg>",
                glyph.path
            );
            out.extend(kit::raster(key(letter, size), &svg, width, height));
        }
    }
    out
}

/// `text`'s letters, each with where its origin falls, and the whole width: in font units.
fn set_line(text: &str) -> (Vec<(char, f32)>, f32) {
    let face = face();
    let (mut pen, mut last) = (0.0, None);
    let mut line = Vec::new();
    for letter in text
        .chars()
        .map(|c| oag_ui::font::base_letter(c).to_ascii_uppercase())
    {
        let Some(glyph) = face.glyphs.get(&letter) else {
            pen += face.space;
            last = None;
            continue;
        };
        if let Some(last) = last {
            pen += face.kerns.get(&(last, letter)).copied().unwrap_or(0.0);
        }
        // The first letter's ink starts on the margin.
        if line.is_empty() {
            pen -= glyph.left;
        }
        line.push((letter, pen));
        pen += glyph.advance;
        last = Some(letter);
    }
    let end = line
        .last()
        .map_or(0.0, |&(letter, at)| at + face.glyphs[&letter].right);
    (line, end)
}

/// The height of the capitals that sets `text` no higher than `high` and no wider than `wide`.
#[must_use]
pub fn height(text: &str, wide: f32, high: f32) -> f32 {
    high.min(wide * face().cap / set_line(text).1.max(1.0))
}

/// Sets `text` in capitals `high` tall, their top left at `at`. `grown` below 1 has the letters
/// still rising into place, left to right.
pub fn set(ink: &mut Ink, text: &str, at: [f32; 2], high: f32, color: Rgba, grown: f32) {
    let face = face();
    let unit = high / face.cap;
    let size = SIZES
        .into_iter()
        .find(|&s| s as f32 >= high * PIXELS)
        .unwrap_or(SIZES[SIZES.len() - 1]);
    let texel = high / size as f32;
    let (line, end) = set_line(text);
    for (letter, pen) in line {
        let glyph = &face.glyphs[&letter];
        let Some(placed) = ink.sheet.get(&key(letter, size)) else {
            continue;
        };
        let part = (grown * 2.0 - pen / end.max(1.0)).clamp(0.0, 1.0);
        if part <= 0.0 {
            continue;
        }
        let (width, height) = cell(face, glyph, size);
        ink.out.push(Draw::Sprite {
            rect: [
                at[0] + (pen + glyph.left) * unit - PAD * texel,
                at[1] - ABOVE * high + (1.0 - part) * high * 0.3,
                width as f32 * texel,
                height as f32 * texel,
            ],
            uv: kit::whole_uv(placed),
            color: [color[0], color[1], color[2], color[3] * part],
        });
    }
}

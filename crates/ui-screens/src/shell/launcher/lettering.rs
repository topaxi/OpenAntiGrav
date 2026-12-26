//! The title's face as data: its outlines, the cell each letter is drawn in and the drawing
//! itself. The launcher and the crate's `build.rs` both read this file, so it stands alone.

use std::collections::BTreeMap;

use super::icons;

/// The face's outlines, font units.
pub const TEXT: &str = include_str!("route/unbounded.txt");

/// Capital heights in pixels a letter is kept at: the sheet has no mip levels.
pub const SIZES: [u32; 3] = [48, 104, 200];
/// How far a cell reaches above the capitals and below the baseline, as shares of their height.
pub const ABOVE: f32 = 0.1;
pub const BELOW: f32 = 0.3;
pub const PAD: f32 = 2.0;

pub struct Glyph {
    pub advance: f32,
    pub left: f32,
    pub right: f32,
    pub path: &'static str,
}

/// An accent's outline, where it lies over a letter whose origin it shares.
pub struct Mark {
    /// Left, bottom, right and top.
    pub ink: [f32; 4],
    pub path: &'static str,
}

/// The face, in font units.
pub struct Face {
    pub cap: f32,
    pub space: f32,
    pub glyphs: BTreeMap<char, Glyph>,
    pub marks: BTreeMap<&'static str, Mark>,
    /// An accented capital: its letter, its mark, and how far right the mark is moved.
    pub accents: BTreeMap<char, (char, &'static str, f32)>,
    pub kerns: BTreeMap<(char, char), f32>,
}

pub fn parse(text: &'static str) -> Face {
    let mut face = Face {
        cap: 1.0,
        space: 0.0,
        glyphs: BTreeMap::new(),
        marks: BTreeMap::new(),
        accents: BTreeMap::new(),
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
            Some("mark") => {
                let name = parts.next().unwrap_or("");
                let mut ink = [0.0; 4];
                for side in &mut ink[..3] {
                    *side = number(parts.next());
                }
                let (top, path) = parts
                    .next()
                    .and_then(|s| s.split_once(' '))
                    .unwrap_or(("", ""));
                ink[3] = number(Some(top));
                face.marks.insert(name, Mark { ink, path });
            }
            Some("accent") => {
                let mut letter = || parts.next().and_then(|s| s.chars().next());
                if let (Some(whole), Some(bare)) = (letter(), letter()) {
                    let mark = parts.next().unwrap_or("");
                    face.accents
                        .insert(whole, (bare, mark, number(parts.next())));
                }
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

pub fn key(letter: char, size: u32) -> String {
    format!("route:title:{letter}:{size}")
}

pub fn mark_key(mark: &str, size: u32) -> String {
    format!("route:title:{mark}:{size}")
}

/// An accent's cell in pixels at `size`.
pub fn mark_cell(face: &Face, mark: &Mark, size: u32) -> (u32, u32) {
    let scale = size as f32 / face.cap;
    let [left, bottom, right, top] = mark.ink;
    let side = |length: f32| (length * scale + 2.0 * PAD).ceil() as u32;
    (side(right - left), side(top - bottom))
}

/// A cell's size in pixels at `size`.
pub fn cell(face: &Face, glyph: &Glyph, size: u32) -> (u32, u32) {
    let size = size as f32;
    (
        ((glyph.right - glyph.left) * size / face.cap + 2.0 * PAD).ceil() as u32,
        ((1.0 + ABOVE + BELOW) * size).ceil() as u32,
    )
}

/// Every letter and accent at every size for a screen of `pixels` a grid unit: its sheet key, its
/// cell's size and its drawing.
pub fn letters(face: &Face, pixels: f32) -> Vec<(String, u32, u32, String)> {
    let mut out = Vec::new();
    for size in SIZES.map(|size| icons::sized(size, pixels)) {
        let scale = size as f32 / face.cap;
        for (&letter, glyph) in &face.glyphs {
            let (width, height) = cell(face, glyph, size);
            let x = PAD - glyph.left * scale;
            let y = (1.0 + ABOVE) * size as f32;
            let svg = outline(glyph.path, [x, y], scale, (width, height));
            out.push((key(letter, size), width, height, svg));
        }
        for (name, mark) in &face.marks {
            let (width, height) = mark_cell(face, mark, size);
            let at = [PAD - mark.ink[0] * scale, PAD + mark.ink[3] * scale];
            let svg = outline(mark.path, at, scale, (width, height));
            out.push((mark_key(name, size), width, height, svg));
        }
    }
    out
}

/// `path` in white, its origin at `at`.
fn outline(path: &str, [x, y]: [f32; 2], scale: f32, (width, height): (u32, u32)) -> String {
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' fill='#fff'>\
         <path transform='translate({x} {y}) scale({scale} -{scale})' d='{path}'/></svg>"
    )
}

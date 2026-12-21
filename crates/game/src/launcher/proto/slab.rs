//! Prototype A's lettering: every letter is a solid block with slits cut out of it. The block
//! takes any width and height and the slits keep their thickness, so a row of letters fills a
//! row exactly, and a word stacks into a square.

use super::kit::{Corner, Ink, Rect, Rgba};

/// One thing cut out of a letter's block, in shares of the block's width and height.
#[derive(Clone, Copy)]
enum Cut {
    /// `[left, top, right, bottom]`.
    Box([f32; 4]),
    /// A slit across, from `x0` to `x1`, centred on height `y`.
    Across(f32, f32, f32),
    /// A slit down, from `y0` to `y1`, centred on `x`.
    Down(f32, f32, f32),
    /// A slit in from the right edge at height `y`, turning down at `x` to `y1`.
    Elbow(f32, f32, f32),
    /// A corner rounded off, in shares of the block's smaller side.
    Round(Corner, f32),
    /// A corner cut straight, `[across, down]`.
    Slope(Corner, [f32; 2]),
}

use Corner::{BottomLeft, BottomRight, TopLeft, TopRight};
use Cut::{Across, Box as Hole, Down, Elbow, Round, Slope};

/// A letter's width beside its row's others.
fn share(letter: char) -> f32 {
    match letter {
        'I' => 0.46,
        '1' => 0.6,
        'M' | 'W' => 1.3,
        ' ' => 0.45,
        '.' | ':' | ',' | '-' | '\'' => 0.4,
        _ => 1.0,
    }
}

fn cuts(letter: char) -> &'static [Cut] {
    match letter {
        'A' => &[
            Round(TopLeft, 0.42),
            Round(TopRight, 0.42),
            Down(0.5, 0.26, 0.5),
            Down(0.5, 0.72, 1.0),
        ],
        'B' => &[
            Round(TopRight, 0.26),
            Round(BottomRight, 0.26),
            Across(0.34, 0.68, 0.29),
            Across(0.34, 0.68, 0.71),
            Hole([0.9, 0.46, 1.0, 0.54]),
        ],
        'C' => &[
            Round(TopLeft, 0.42),
            Round(BottomLeft, 0.42),
            Hole([0.42, 0.36, 1.0, 0.64]),
        ],
        'D' => &[
            Round(TopRight, 0.5),
            Round(BottomRight, 0.5),
            Down(0.5, 0.25, 0.75),
        ],
        'E' => &[Across(0.4, 1.0, 0.33), Across(0.4, 1.0, 0.67)],
        'F' => &[Across(0.4, 1.0, 0.33), Hole([0.5, 0.66, 1.0, 1.0])],
        'G' => &[
            Round(TopLeft, 0.42),
            Round(BottomLeft, 0.42),
            Elbow(0.42, 0.33, 0.7),
        ],
        'H' => &[Down(0.5, 0.0, 0.36), Down(0.5, 0.64, 1.0)],
        'J' => &[Hole([0.0, 0.0, 0.46, 0.56]), Round(BottomLeft, 0.42)],
        'K' => &[
            Down(0.5, 0.0, 0.34),
            Down(0.5, 0.66, 1.0),
            Hole([0.82, 0.42, 1.0, 0.58]),
        ],
        'L' => &[Hole([0.5, 0.0, 1.0, 0.66])],
        'M' => &[
            Round(TopLeft, 0.2),
            Round(TopRight, 0.2),
            Down(0.34, 0.3, 1.0),
            Down(0.66, 0.3, 1.0),
        ],
        'N' => &[Down(0.36, 0.34, 1.0), Down(0.64, 0.0, 0.66)],
        'O' | '0' => &[
            Round(TopLeft, 0.42),
            Round(TopRight, 0.42),
            Round(BottomRight, 0.42),
            Round(BottomLeft, 0.42),
            Down(0.5, 0.26, 0.74),
        ],
        'P' => &[
            Round(TopRight, 0.42),
            Across(0.38, 0.68, 0.32),
            Hole([0.5, 0.66, 1.0, 1.0]),
        ],
        'Q' => &[
            Round(TopLeft, 0.42),
            Round(TopRight, 0.42),
            Round(BottomLeft, 0.42),
            Down(0.5, 0.26, 0.6),
            Down(0.66, 0.78, 1.0),
        ],
        'R' => &[
            Round(TopRight, 0.42),
            Across(0.38, 0.68, 0.32),
            Down(0.5, 0.66, 1.0),
            Hole([0.88, 0.53, 1.0, 0.62]),
        ],
        'S' | '5' => &[
            Round(TopLeft, 0.3),
            Round(BottomRight, 0.3),
            Across(0.42, 1.0, 0.33),
            Across(0.0, 0.58, 0.67),
        ],
        'T' => &[Hole([0.0, 0.36, 0.28, 1.0]), Hole([0.72, 0.36, 1.0, 1.0])],
        'U' => &[
            Round(BottomLeft, 0.42),
            Round(BottomRight, 0.42),
            Down(0.5, 0.0, 0.72),
        ],
        'V' => &[
            Slope(BottomLeft, [0.38, 0.5]),
            Slope(BottomRight, [0.38, 0.5]),
            Down(0.5, 0.0, 0.6),
        ],
        'W' => &[
            Round(BottomLeft, 0.2),
            Round(BottomRight, 0.2),
            Down(0.34, 0.0, 0.7),
            Down(0.66, 0.0, 0.7),
        ],
        'X' => &[
            Down(0.5, 0.0, 0.34),
            Down(0.5, 0.66, 1.0),
            Hole([0.0, 0.42, 0.18, 0.58]),
            Hole([0.82, 0.42, 1.0, 0.58]),
        ],
        'Y' => &[
            Down(0.5, 0.0, 0.42),
            Hole([0.0, 0.62, 0.28, 1.0]),
            Hole([0.72, 0.62, 1.0, 1.0]),
        ],
        'Z' => &[Across(0.0, 0.58, 0.33), Across(0.42, 1.0, 0.67)],
        '2' => &[
            Round(TopRight, 0.42),
            Across(0.0, 0.58, 0.33),
            Across(0.42, 1.0, 0.67),
        ],
        '1' => &[Hole([0.0, 0.3, 0.3, 1.0])],
        '3' => &[
            Round(TopRight, 0.26),
            Round(BottomRight, 0.26),
            Across(0.0, 0.6, 0.33),
            Across(0.0, 0.6, 0.67),
        ],
        '4' => &[Down(0.5, 0.0, 0.42), Hole([0.0, 0.7, 0.5, 1.0])],
        '6' => &[
            Round(TopLeft, 0.42),
            Round(BottomRight, 0.26),
            Across(0.42, 1.0, 0.33),
            Across(0.36, 0.66, 0.69),
        ],
        '7' => &[Hole([0.0, 0.36, 0.46, 1.0])],
        '8' => &[
            Round(TopLeft, 0.26),
            Round(TopRight, 0.26),
            Round(BottomRight, 0.26),
            Round(BottomLeft, 0.26),
            Across(0.33, 0.67, 0.3),
            Across(0.33, 0.67, 0.7),
        ],
        '9' => &[
            Round(TopLeft, 0.26),
            Round(BottomRight, 0.42),
            Across(0.34, 0.64, 0.31),
            Across(0.0, 0.58, 0.67),
        ],
        ',' => &[Hole([0.0, 0.0, 1.0, 0.68]), Hole([0.0, 0.86, 0.5, 1.0])],
        '.' => &[Hole([0.0, 0.0, 1.0, 0.72])],
        ':' => &[Hole([0.0, 0.0, 1.0, 0.2]), Hole([0.0, 0.42, 1.0, 0.72])],
        '-' => &[Hole([0.0, 0.0, 1.0, 0.4]), Hole([0.0, 0.64, 1.0, 1.0])],
        '\'' => &[Hole([0.0, 0.34, 1.0, 1.0])],
        _ => &[],
    }
}

/// The block's colour and the colour behind it, which the slits show.
#[derive(Clone, Copy)]
pub struct Inks {
    pub block: Rgba,
    pub ground: Rgba,
}

/// Sets `word` so its letters fill `rect` edge to edge.
pub fn row(ink: &mut Ink, word: &str, rect: Rect, inks: Inks) {
    let letters: Vec<char> = word.chars().filter_map(plain).collect();
    if letters.is_empty() || rect[3] <= 0.0 {
        return;
    }
    let [x, y, w, h] = rect;
    let shares: f32 = letters.iter().map(|&c| share(c)).sum();
    let each = w / shares;
    let slit = (each.min(h) * 0.13).clamp(0.55, 5.0);
    let gap = slit * 0.8;
    let each = (w - gap * (letters.len() - 1) as f32) / shares;
    let mut pen = x;
    for letter in letters {
        let wide = each * share(letter);
        if letter != ' ' {
            draw(ink, letter, [pen, y, wide, h], slit, inks);
        }
        pen += wide + gap;
    }
}

/// The letter `c` is set with: capitals, and none for what the face has no block for.
fn plain(c: char) -> Option<char> {
    let c = oag_ui::font::base_letter(c).to_ascii_uppercase();
    (c.is_ascii_alphanumeric() || " .,:-'".contains(c)).then_some(c)
}

fn draw(ink: &mut Ink, letter: char, rect: Rect, slit: f32, inks: Inks) {
    let [x, y, w, h] = rect;
    let small = w.min(h);
    ink.fill(rect, inks.block);
    for &cut in cuts(letter) {
        match cut {
            Hole([l, t, r, b]) => ink.fill(
                [x + w * l, y + h * t, w * (r - l), h * (b - t)],
                inks.ground,
            ),
            Across(from, to, at) => ink.fill(
                [x + w * from, y + h * at - slit / 2.0, w * (to - from), slit],
                inks.ground,
            ),
            Down(at, from, to) => ink.fill(
                [x + w * at - slit / 2.0, y + h * from, slit, h * (to - from)],
                inks.ground,
            ),
            Elbow(from, at, to) => {
                let top = y + h * at - slit / 2.0;
                ink.fill([x + w * from, top, w * (1.0 - from), slit], inks.ground);
                ink.fill([x + w * from, top, slit, y + h * to - top], inks.ground);
            }
            Round(corner, radius) => {
                ink.round(rect, corner, [small * radius; 2], inks.ground);
            }
            Slope(corner, [across, down]) => {
                ink.slope(rect, corner, [w * across, h * down], inks.ground);
            }
        }
    }
}

/// `word` broken into `rows` rows of about equal width, wherever that falls.
#[must_use]
pub fn stack(word: &str, rows: usize) -> Vec<String> {
    let letters: Vec<char> = word
        .chars()
        .filter_map(plain)
        .filter(|&c| c != ' ')
        .collect();
    let rows = rows.clamp(1, letters.len().max(1));
    (0..rows)
        .map(|row| {
            // The longer rows come first, so an odd word is broken PUL/SE.
            let at = |r: usize| (letters.len() * r).div_ceil(rows);
            letters[at(row)..at(row + 1)].iter().collect()
        })
        .collect()
}

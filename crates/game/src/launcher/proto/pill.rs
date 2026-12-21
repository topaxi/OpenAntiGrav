//! Prototype B's lettering: every letter is five capsules stacked on a dot grid. Dots that touch
//! in a row run together, so a stem is a column of dots and a bar is one long pill.

use super::kit::{Ink, Rgba};

const ROWS: usize = 5;
/// A dot's size beside the distance between dots: a little over, so a column of them holds.
const THICK: f32 = 1.1;

fn glyph(letter: char) -> [&'static str; ROWS] {
    match letter {
        'A' => [".##.", "#..#", "####", "#..#", "#..#"],
        'B' => ["###.", "#..#", "###.", "#..#", "###."],
        'C' => [".###", "#...", "#...", "#...", ".###"],
        'D' => ["###.", "#..#", "#..#", "#..#", "###."],
        'E' => ["####", "#...", "###.", "#...", "####"],
        'F' => ["####", "#...", "###.", "#...", "#..."],
        'G' => [".###", "#...", "#.##", "#..#", ".###"],
        'H' => ["#..#", "#..#", "####", "#..#", "#..#"],
        'I' => ["#", "#", "#", "#", "#"],
        'J' => ["...#", "...#", "...#", "#..#", ".##."],
        'K' => ["#..#", "#.#.", "##..", "#.#.", "#..#"],
        'L' => ["#...", "#...", "#...", "#...", "####"],
        'M' => ["####.", "#.#.#", "#.#.#", "#.#.#", "#.#.#"],
        'N' => ["###.", "#..#", "#..#", "#..#", "#..#"],
        'O' | '0' => [".##.", "#..#", "#..#", "#..#", ".##."],
        'P' => ["###.", "#..#", "###.", "#...", "#..."],
        'Q' => [".##.", "#..#", "#..#", "#.#.", ".#.#"],
        'R' => ["###.", "#..#", "###.", "#.#.", "#..#"],
        'S' | '5' => ["####", "#...", "####", "...#", "####"],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#..#", "#..#", "#..#", "#..#", ".##."],
        'V' => ["#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["#.#.#", "#.#.#", "#.#.#", "#.#.#", ".####"],
        'X' => ["#...#", ".#.#.", "..#..", ".#.#.", "#...#"],
        'Y' => ["#...#", ".#.#.", "..#..", "..#..", "..#.."],
        'Z' => ["####", "..#.", ".#..", "#...", "####"],
        '1' => [".#", "##", ".#", ".#", ".#"],
        '2' => ["###.", "...#", ".##.", "#...", "####"],
        '3' => ["###.", "...#", ".##.", "...#", "###."],
        '4' => ["#..#", "#..#", "####", "...#", "...#"],
        '6' => [".###", "#...", "###.", "#..#", ".##."],
        '7' => ["####", "...#", "..#.", ".#..", ".#.."],
        '8' => [".##.", "#..#", ".##.", "#..#", ".##."],
        '9' => [".##.", "#..#", ".###", "...#", "###."],
        ',' => ["..", "..", "..", ".#", "#."],
        '.' => [".", ".", ".", ".", "#"],
        ':' => [".", "#", ".", "#", "."],
        '-' => ["..", "..", "##", "..", ".."],
        '\'' => ["#", "#", ".", ".", "."],
        '+' => ["...", ".#.", "###", ".#.", "..."],
        '/' => ["..#", "..#", ".#.", "#..", "#.."],
        _ => ["..", "..", "..", "..", ".."],
    }
}

fn letters(text: &str) -> impl Iterator<Item = [&'static str; ROWS]> {
    text.chars()
        .map(|c| glyph(oag_ui::font::base_letter(c).to_ascii_uppercase()))
}

/// How many dots wide `text` is.
#[must_use]
pub fn dots(text: &str) -> f32 {
    let wide: usize = letters(text).map(|g| g[0].len() + 1).sum();
    wide.saturating_sub(1) as f32
}

/// The distance between dots that sets `text` as high as `high` and no wider than `wide`.
#[must_use]
pub fn pitch(text: &str, wide: f32, high: f32) -> f32 {
    (high / (ROWS as f32 + THICK - 1.0)).min(wide / (dots(text) + THICK - 1.0).max(1.0))
}

/// Sets `text` with its top left at `at`. `grown` below 1 has every pill still short of its
/// length, left to right.
pub fn set(ink: &mut Ink, text: &str, at: [f32; 2], pitch: f32, color: Rgba, grown: f32) {
    let across = dots(text).max(1.0);
    let thick = pitch * THICK;
    let mut pen = 0;
    for rows in letters(text) {
        let part = (grown * 2.0 - pen as f32 / across).clamp(0.0, 1.0);
        for (r, row) in rows.iter().enumerate() {
            let y = at[1] + r as f32 * pitch;
            let mut start = None;
            for (c, dot) in row.bytes().chain(*b".").enumerate() {
                match (dot, start) {
                    (b'#', None) => start = Some(c),
                    (b'.', Some(from)) => {
                        start = None;
                        if part > 0.0 {
                            let x = at[0] + (pen + from) as f32 * pitch;
                            let long = (c - from - 1) as f32 * pitch * part;
                            ink.pill([x, y, long + thick, thick], color);
                        }
                    }
                    _ => {}
                }
            }
        }
        pen += rows[0].len() + 1;
    }
}

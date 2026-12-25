//! The title's lettering: Unbounded ExtraBold (`licences/Unbounded-OFL.txt`), its capitals
//! kept as outlines in `unbounded.txt` and rasterised once per size on the art worker.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use oag_hud::sprite::DecodedImage;
use oag_ui::frontend::Draw;

use super::kit::{self, Ink, Rect, Rgba, mix};

/// Capital heights in pixels a letter is kept at: the sheet has no mip levels.
const SIZES: [u32; 3] = [48, 104, 200];
/// How far a cell reaches above the capitals and below the baseline, as shares of their height.
const ABOVE: f32 = 0.1;
const BELOW: f32 = 0.3;
const PAD: f32 = 2.0;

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
    format!("route:title:{letter}:{size}")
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
pub fn artwork(pixels: f32) -> Vec<DecodedImage> {
    fields();
    let face = face();
    let mut out = Vec::new();
    for size in SIZES.map(|size| super::sized(size, pixels)) {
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

/// A letter in its place, in grid units: where its origin is on the baseline, and how high its
/// capitals are.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    letter: char,
    x: f32,
    base: f32,
    high: f32,
}

/// `text` set in `room`, word by word: as high as the room or as its width allows, centred on the
/// room's height.
fn place(text: &str, [left, top, wide, tall]: Rect) -> Vec<Vec<Slot>> {
    let face = face();
    let (mut pen, mut last, mut end) = (0.0, None, 0.0);
    let mut words: Vec<Vec<(char, f32)>> = vec![Vec::new()];
    for letter in text
        .chars()
        .map(|c| oag_ui::font::base_letter(c).to_ascii_uppercase())
    {
        let Some(glyph) = face.glyphs.get(&letter) else {
            pen += face.space;
            last = None;
            words.push(Vec::new());
            continue;
        };
        if let Some(last) = last {
            pen += face.kerns.get(&(last, letter)).copied().unwrap_or(0.0);
        }
        // The first letter's ink starts on the margin.
        if words.len() == 1 && words[0].is_empty() {
            pen -= glyph.left;
        }
        if let Some(word) = words.last_mut() {
            word.push((letter, pen));
        }
        end = pen + glyph.right;
        pen += glyph.advance;
        last = Some(letter);
    }
    let high = tall.min(wide * face.cap / f32::max(end, 1.0));
    let unit = high / face.cap;
    let slot = |(letter, pen): (char, f32)| Slot {
        letter,
        x: left + pen * unit,
        base: top + (tall + high) / 2.0,
        high,
    };
    words
        .into_iter()
        .map(|word| word.into_iter().map(slot).collect())
        .collect()
}

/// Draws the title in `room` on its way from `from` to `to`, `turned` of it done. The whole line
/// scales as one, letters on their way in or out included. The letters of a word are matched by
/// their place in it: one that stays the same keeps it, any other turns into the letter that
/// takes its place, and the rest of the word follows the last one matched.
pub fn turn(ink: &mut Ink, from: &str, to: &str, room: Rect, color: Rgba, turned: f32) {
    let after = place(to, room);
    if turned >= 1.0 || from == to {
        for &slot in after.iter().flatten() {
            still(ink, slot, color);
        }
        return;
    }
    let t = turned * turned * (3.0 - 2.0 * turned);
    let before = place(from, room);
    let [left, top, _, tall] = room;
    let height = |words: &[Vec<Slot>]| words.iter().flatten().next().map_or(tall, |s| s.high);
    let high = mix(height(&before), height(&after), t);
    // Where a letter stands in its own line, whatever that line's size.
    let stands = |slot: Slot| (slot.x - left) / slot.high;
    let slot = |letter, stands: f32| Slot {
        letter,
        x: left + stands * high,
        base: top + (tall + high) / 2.0,
        high,
    };
    let faint = |share: f32| [color[0], color[1], color[2], color[3] * share];
    // How far the last matched letter still is from where it goes, and is from where it was.
    let (mut ahead, mut behind) = (0.0, 0.0);
    let letters = |words: &[Vec<Slot>], w: usize| words.get(w).cloned().unwrap_or_default();
    for w in 0..before.len().max(after.len()) {
        let (old, new) = (letters(&before, w), letters(&after, w));
        for i in 0..old.len().max(new.len()) {
            match (old.get(i).copied(), new.get(i).copied()) {
                (Some(a), Some(b)) => {
                    let now = mix(stands(a), stands(b), t);
                    (ahead, behind) = (now - stands(b), now - stands(a));
                    if a.letter == b.letter {
                        still(ink, slot(b.letter, now), color);
                    } else {
                        let shapes = (Some(a.letter), Some(b.letter));
                        morph(ink, slot(b.letter, now), shapes, color, t);
                    }
                }
                (Some(a), None) => {
                    let gone = (t * 2.0).min(1.0);
                    let at = slot(a.letter, stands(a) + behind);
                    morph(ink, at, (Some(a.letter), None), faint(1.0 - gone), gone);
                }
                (None, Some(b)) => {
                    // After the old ones have made room.
                    let here = (t * 2.0 - 1.0).max(0.0);
                    let at = slot(b.letter, stands(b) + ahead);
                    morph(ink, at, (None, Some(b.letter)), faint(here), here);
                }
                (None, None) => {}
            }
        }
    }
}

/// A letter at rest: its picture off the sheet.
fn still(ink: &mut Ink, slot: Slot, color: Rgba) {
    let face = face();
    let glyph = &face.glyphs[&slot.letter];
    let sizes = SIZES.map(|s| super::sized(s, ink.pixels));
    let size = sizes
        .into_iter()
        .find(|&s| s as f32 >= slot.high * ink.pixels)
        .unwrap_or(sizes[sizes.len() - 1]);
    let Some(placed) = ink.sheet.get(&key(slot.letter, size)) else {
        return;
    };
    let texel = slot.high / size as f32;
    let (width, height) = cell(face, glyph, size);
    ink.out.push(Draw::Sprite {
        rect: [
            slot.x + glyph.left * slot.high / face.cap - PAD * texel,
            slot.base - (1.0 + ABOVE) * slot.high,
            width as f32 * texel,
            height as f32 * texel,
        ],
        uv: kit::whole_uv(placed),
        color,
    });
}

/// How far apart a [`Field`]'s samples are, as a share of the capitals' height.
const STEP: f32 = 0.025;
/// A field's samples across and down: wide enough for the widest letter, from [`ABOVE`] to
/// [`BELOW`].
const ACROSS: usize = 76;
const DOWN: usize = 57;
/// Where a field starts left of the letter's origin.
const LEFT: f32 = -0.1;
/// The rows a letter is drawn in while it turns: about a pixel each on a 1080p screen.
const ROWS: usize = 184;
const ROW: f32 = (1.0 + ABOVE + BELOW) / ROWS as f32;
/// How far inside the thickest stroke lies: what a letter is thinned by to be gone.
const DEEP: f32 = 0.24;

/// How deep inside a letter each sample is, negative outside: two letters' fields mixed are a
/// shape between the two.
type Field = [[f32; ACROSS]];

/// Every letter's field in one block, so that [`release`] gives it all back: rows of each letter
/// after the other's.
struct Fields {
    rows: Vec<[f32; ACROSS]>,
    letters: BTreeMap<char, usize>,
}

impl Fields {
    fn get(&self, letter: char) -> Option<&Field> {
        let first = *self.letters.get(&letter)?;
        self.rows.get(first..first + DOWN)
    }
}

static FIELDS: Mutex<Option<Arc<Fields>>> = Mutex::new(None);

/// Every letter's field, worked out once until [`release`]. [`artwork`] asks first, on the art
/// worker.
fn fields() -> Arc<Fields> {
    let mut kept = FIELDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.get_or_insert_with(|| {
        let face = face();
        let mut rows = Vec::with_capacity(face.glyphs.len() * DOWN);
        let mut letters = BTreeMap::new();
        for (&letter, glyph) in &face.glyphs {
            letters.insert(letter, rows.len());
            rows.extend(field(glyph.path, face.cap));
        }
        Arc::new(Fields { rows, letters })
    })
    .clone()
}

/// Lets the fields go, over a megabyte: a port that leaves the chooser for a race has no other
/// use for them.
pub fn release() {
    FIELDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
}

fn field(path: &str, cap: f32) -> Vec<[f32; ACROSS]> {
    let edges: Vec<_> = edges(path)
        .into_iter()
        .map(|edge| edge.map(|[x, y]| [x / cap, y / cap]))
        .collect();
    (0..DOWN)
        .map(|row| {
            let y = 1.0 + ABOVE - row as f32 * STEP;
            std::array::from_fn(|column| depth(&edges, [LEFT + column as f32 * STEP, y]))
        })
        .collect()
}

/// How far `at` is from the nearest edge, negative where the outline does not wind around it.
fn depth(edges: &[[[f32; 2]; 2]], [x, y]: [f32; 2]) -> f32 {
    let (mut nearest, mut wound) = (f32::MAX, 0);
    for &[[ax, ay], [bx, by]] in edges {
        let (dx, dy) = (bx - ax, by - ay);
        let along = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9);
        let along = along.clamp(0.0, 1.0);
        let (off_x, off_y) = (ax + dx * along - x, ay + dy * along - y);
        nearest = nearest.min(off_x * off_x + off_y * off_y);
        if (ay <= y) != (by <= y) && ax + dx * (y - ay) / dy > x {
            wound += if by > ay { 1 } else { -1 };
        }
    }
    // One root a sample, not one an edge: a console has no fast `hypot`.
    let nearest = nearest.sqrt();
    if wound == 0 { -nearest } else { nearest }
}

/// A path's commands, each with its numbers.
fn commands(path: &str) -> Vec<(char, Vec<f32>)> {
    let starts: Vec<usize> = path
        .char_indices()
        .filter(|(_, c)| c.is_ascii_uppercase())
        .map(|(at, _)| at)
        .chain([path.len()])
        .collect();
    starts
        .windows(2)
        .map(|pair| {
            let numbers = path[pair[0] + 1..pair[1]].replace('-', " -");
            let command = path[pair[0]..].chars().next().unwrap_or('Z');
            let numbers = numbers.split_whitespace().flat_map(str::parse).collect();
            (command, numbers)
        })
        .collect()
}

/// An outline's edges, its curves cut into short ones. Reads what `unbounded.txt` uses: absolute
/// `M`, `L`, `H`, `V`, `Q` and `Z`.
fn edges(path: &str) -> Vec<[[f32; 2]; 2]> {
    let mut edges = Vec::new();
    let (mut first, mut at) = ([0.0; 2], [0.0; 2]);
    for (command, n) in commands(path) {
        match command {
            'M' => {
                for (i, to) in n.as_chunks::<2>().0.iter().enumerate() {
                    if i == 0 {
                        first = *to;
                    } else {
                        edges.push([at, *to]);
                    }
                    at = *to;
                }
            }
            'L' => {
                for to in n.as_chunks::<2>().0 {
                    edges.push([at, *to]);
                    at = *to;
                }
            }
            'H' | 'V' => {
                for &value in &n {
                    let to = if command == 'H' {
                        [value, at[1]]
                    } else {
                        [at[0], value]
                    };
                    edges.push([at, to]);
                    at = to;
                }
            }
            'Q' => {
                for &[cx, cy, x, y] in n.as_chunks::<4>().0 {
                    let from = at;
                    for step in 1..=8 {
                        let t = step as f32 / 8.0;
                        let curve = |a, c, b| mix(mix(a, c, t), mix(c, b, t), t);
                        let to = [curve(from[0], cx, x), curve(from[1], cy, y)];
                        edges.push([at, to]);
                        at = to;
                    }
                }
            }
            _ => {
                edges.push([at, first]);
                at = first;
            }
        }
    }
    edges
}

/// The stretches of ink in one row of samples, as shares of the capitals' height.
fn spans(row: &[f32; ACROSS]) -> Vec<[f32; 2]> {
    let mut spans = Vec::new();
    let mut start = None;
    for (i, pair) in row.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        if (a > 0.0) == (b > 0.0) {
            continue;
        }
        let x = LEFT + (i as f32 + a / (a - b)) * STEP;
        match start.take() {
            None => start = Some(x),
            Some(from) => spans.push([from, x]),
        }
    }
    spans
}

/// Draws a shape `t` of the way from one letter to another, `None` for no letter at all: a letter
/// thins away to nothing and grows from it.
fn morph(ink: &mut Ink, slot: Slot, shapes: (Option<char>, Option<char>), color: Rgba, t: f32) {
    let fields = fields();
    let field = |letter: Option<char>| letter.and_then(|c| fields.get(c));
    let (a, b) = (field(shapes.0), field(shapes.1));
    let sample = |row: usize, column: usize| match (a, b) {
        (Some(a), Some(b)) => mix(a[row][column], b[row][column], t),
        (Some(a), None) => a[row][column] - DEEP * t,
        (None, Some(b)) => b[row][column] - DEEP * (1.0 - t),
        (None, None) => -1.0,
    };
    for r in 0..ROWS {
        let down = (r as f32 + 0.5) * ROW / STEP;
        let above = (down as usize).min(DOWN - 2);
        let part = down - above as f32;
        let row = std::array::from_fn(|c| mix(sample(above, c), sample(above + 1, c), part));
        for [left, right] in spans(&row) {
            let rect = [
                slot.x + left * slot.high,
                slot.base - (1.0 + ABOVE - r as f32 * ROW) * slot.high,
                (right - left) * slot.high,
                ROW * slot.high,
            ];
            ink.fill(rect, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Rect = [12.0, 22.0, 456.0, 32.5];

    #[test]
    fn a_shared_word_keeps_every_letter_in_place() {
        let pure = place("WIPEOUT PURE", ROOM);
        for title in ["WIPEOUT PULSE", "WIPEOUT HD", "WIPEOUT 2048"] {
            assert_eq!(place(title, ROOM)[0], pure[0], "{title}");
        }
        assert_eq!(place("WIPEOUT PULSE", ROOM)[1][..2], pure[1][..2]);
    }

    #[test]
    fn a_field_reads_back_as_its_letter() {
        let middle =
            |letter: char| spans(&fields().get(letter).expect("a letter")[DOWN / 2 - 4]).len();
        assert_eq!((middle('I'), middle('O'), middle('U')), (1, 2, 2));
        // The cap height's stem, between the outline's own edges.
        let glyph = &face().glyphs[&'I'];
        let [left, right] = spans(&fields().get('I').expect("I")[DOWN / 2])[0];
        assert!((left - glyph.left / face().cap).abs() < 0.01);
        assert!((right - glyph.right / face().cap).abs() < 0.01);
    }

    #[test]
    fn a_letter_thinned_all_the_way_is_gone() {
        let fields = fields();
        for &letter in fields.letters.keys() {
            let field = fields.get(letter).expect("its own letter");
            let deepest = field.iter().flatten().copied().fold(0.0, f32::max);
            assert!((0.01..=DEEP).contains(&deepest), "{letter}: {deepest}");
        }
    }
}

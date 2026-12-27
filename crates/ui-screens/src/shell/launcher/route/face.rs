//! The title's lettering: Unbounded ExtraBold (`licences/Unbounded-OFL.txt`), its capitals
//! kept as outlines in `unbounded.txt` and rasterised once per size on the art worker. A letter
//! turning into another reads distance fields, worked out apart ([`prepare`], [`warm`]); until
//! they are there the new title stands at once.

use std::sync::{Mutex, OnceLock};

use oag_hud::sprite::DecodedImage;
use oag_ui::frontend::Draw;

use super::super::lettering::{
    self, ABOVE, BELOW, Face, PAD, SIZES, cell, key, mark_cell, mark_key,
};
use super::kit::{self, Ink, Rect, Rgba, mix};

fn face() -> &'static Face {
    static FACE: OnceLock<Face> = OnceLock::new();
    FACE.get_or_init(|| lettering::parse(lettering::TEXT))
}

/// The sheet entries: every letter and accent at every size.
#[must_use]
pub fn artwork(pixels: f32) -> Vec<DecodedImage> {
    lettering::letters(face(), pixels)
        .into_iter()
        .filter_map(|(key, width, height, svg)| kit::raster(key, &svg, width, height))
        .collect()
}

/// The letter under an accent, and the accent.
fn bare(letter: char) -> (char, Option<(&'static str, f32)>) {
    match face().accents.get(&letter) {
        Some(&(bare, mark, along)) => (bare, Some((mark, along))),
        None => (letter, None),
    }
}

/// The letter `whole` stands as: one the face lacks shows that one is missing; anything else it
/// lacks is a gap.
fn shown(whole: char) -> char {
    let known = face().glyphs.contains_key(&bare(whole).0) || !whole.is_alphanumeric();
    if known { whole } else { '?' }
}

/// How far accents may reach out of the title's room, above it and below: clear of the header
/// and of the line under the title.
const SPARE_ABOVE: f32 = 5.0;
const SPARE_BELOW: f32 = 1.5;

/// The baseline and the capitals' height of a line in `room` that is `high` without accents: an
/// accented one is as much smaller as its accents need.
fn seat(text: &str, [_, top, _, tall]: Rect, high: f32) -> (f32, f32) {
    let face = face();
    let (mut over, mut under) = (0.0f32, 0.0f32);
    for letter in text.chars().flat_map(char::to_uppercase) {
        if let Some(mark) = bare(letter).1.and_then(|(mark, _)| face.marks.get(mark)) {
            over = over.max(mark.ink[3] / face.cap - 1.0);
            under = under.max(-mark.ink[1] / face.cap);
        }
    }
    if over + under == 0.0 {
        return (top + (tall + high) / 2.0, high);
    }
    let (first, last) = (top - SPARE_ABOVE, top + tall + SPARE_BELOW);
    let high = high.min((last - first) / (1.0 + over + under));
    let base = (top + (tall + high) / 2.0)
        .min(last - under * high)
        .max(first + (1.0 + over) * high);
    (base, high)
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
    for whole in text.chars().flat_map(char::to_uppercase) {
        let whole = shown(whole);
        let letter = bare(whole).0;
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
            word.push((whole, pen));
        }
        end = pen + glyph.right;
        pen += glyph.advance;
        last = Some(letter);
    }
    let high = tall.min(wide * face.cap / f32::max(end, 1.0));
    let (base, high) = seat(text, [left, top, wide, tall], high);
    let unit = high / face.cap;
    let slot = |(letter, pen): (char, f32)| Slot {
        letter,
        x: left + pen * unit,
        base,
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
    // Never waits: the art worker holds the fields while it works them out.
    let kept = (turned < 1.0 && from != to)
        .then(|| FIELDS.try_lock().ok())
        .flatten();
    let fields = kept.as_ref().and_then(|kept| kept.as_ref());
    let Some(fields) = fields.filter(|f| f.ready(from) && f.ready(to)) else {
        for &slot in after.iter().flatten() {
            still(ink, slot, color);
        }
        return;
    };
    let t = turned * turned * (3.0 - 2.0 * turned);
    let before = place(from, room);
    let [left, top, _, tall] = room;
    let height = |words: &[Vec<Slot>]| words.iter().flatten().next().map_or(tall, |s| s.high);
    let high = mix(height(&before), height(&after), t);
    let level = |words: &[Vec<Slot>]| {
        let first = words.iter().flatten().next();
        first.map_or(top + tall, |s| s.base)
    };
    let base = mix(level(&before), level(&after), t);
    // Where a letter stands in its own line, whatever that line's size.
    let stands = |slot: Slot| (slot.x - left) / slot.high;
    let slot = |letter, stands: f32| Slot {
        letter,
        x: left + stands * high,
        base,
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
                        morph(ink, fields, slot(b.letter, now), shapes, color, t);
                    }
                }
                (Some(a), None) => {
                    let gone = (t * 2.0).min(1.0);
                    let at = slot(a.letter, stands(a) + behind);
                    morph(
                        ink,
                        fields,
                        at,
                        (Some(a.letter), None),
                        faint(1.0 - gone),
                        gone,
                    );
                }
                (None, Some(b)) => {
                    // After the old ones have made room.
                    let here = (t * 2.0 - 1.0).max(0.0);
                    let at = slot(b.letter, stands(b) + ahead);
                    morph(ink, fields, at, (None, Some(b.letter)), faint(here), here);
                }
                (None, None) => {}
            }
        }
    }
}

/// The size on the sheet a letter `high` grid units high is drawn from.
fn sheet_size(ink: &Ink, high: f32) -> u32 {
    let sizes = SIZES.map(|s| super::sized(s, ink.pixels));
    sizes
        .into_iter()
        .find(|&s| s as f32 >= high * ink.pixels)
        .unwrap_or(sizes[sizes.len() - 1])
}

/// The accent of the letter in `slot`, off the sheet.
fn accent(ink: &mut Ink, slot: Slot, color: Rgba) {
    let face = face();
    let Some((name, along)) = bare(slot.letter).1 else {
        return;
    };
    let size = sheet_size(ink, slot.high);
    let (Some(mark), Some(placed)) = (face.marks.get(name), ink.sheet.get(&mark_key(name, size)))
    else {
        return;
    };
    let texel = slot.high / size as f32;
    let unit = slot.high / face.cap;
    let (width, height) = mark_cell(face, mark, size);
    ink.out.push(Draw::Sprite {
        rect: [
            slot.x + (along + mark.ink[0]) * unit - PAD * texel,
            slot.base - mark.ink[3] * unit - PAD * texel,
            width as f32 * texel,
            height as f32 * texel,
        ],
        uv: kit::whole_uv(placed),
        color,
    });
}

/// A letter at rest: its picture off the sheet.
fn still(ink: &mut Ink, slot: Slot, color: Rgba) {
    accent(ink, slot, color);
    let face = face();
    let letter = bare(slot.letter).0;
    let glyph = &face.glyphs[&letter];
    let size = sheet_size(ink, slot.high);
    let Some(placed) = ink.sheet.get(&key(letter, size)) else {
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
/// The most rows a letter is drawn in while it turns: about a pixel each on a 1080p screen.
const ROWS: usize = 184;
/// How far inside the thickest stroke lies: what a letter is thinned by to be gone.
const DEEP: f32 = 0.24;

/// How deep inside a letter each sample is, negative outside: two letters' fields mixed are a
/// shape between the two.
type Field = [[f32; ACROSS]];

/// The fields of the letters asked for in one block, so that [`release`] gives it all back:
/// [`DOWN`] rows of each letter of `order` after the other's, filled front to back.
struct Fields {
    rows: Vec<[f32; ACROSS]>,
    order: Vec<char>,
}

impl Fields {
    fn get(&self, letter: char) -> Option<&Field> {
        let first = self.order.iter().position(|&c| c == letter)? * DOWN;
        self.rows.get(first..first + DOWN)
    }

    /// Whether every letter of `text` that has an outline has its field.
    fn ready(&self, text: &str) -> bool {
        letters_of(text).all(|c| self.get(c).is_some())
    }
}

static FIELDS: Mutex<Option<Fields>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Fields>> {
    FIELDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The letters of `text` the face has an outline for.
fn letters_of(text: &str) -> impl Iterator<Item = char> {
    let face = face();
    text.chars()
        .flat_map(char::to_uppercase)
        .map(|c| bare(shown(c)).0)
        .filter(move |c| face.glyphs.contains_key(c))
}

/// Every letter's field, worked out once until [`release`].
pub fn prepare() {
    let all: String = face().glyphs.keys().collect();
    warm(&[&all], usize::MAX);
}

/// Works out up to `rows` more rows of the fields the letters of `titles` need, and says whether
/// they are all there. A console asks between two pictures.
pub fn warm(titles: &[&str], rows: usize) -> bool {
    let face = face();
    let mut kept = lock();
    let fields = kept.get_or_insert_with(|| Fields {
        rows: Vec::new(),
        order: Vec::new(),
    });
    let mut new: Vec<char> = titles.iter().flat_map(|title| letters_of(title)).collect();
    new.sort_unstable();
    new.dedup();
    new.retain(|c| !fields.order.contains(c));
    fields.order.append(&mut new);
    let wanted = fields.order.len() * DOWN;
    fields.rows.reserve_exact(wanted - fields.rows.len());
    let mut left = rows;
    while left > 0 && fields.rows.len() < wanted {
        let letter = fields.order[fields.rows.len() / DOWN];
        let first = fields.rows.len() % DOWN;
        let many = left.min(DOWN - first);
        let glyph = &face.glyphs[&letter];
        fields
            .rows
            .extend(field(glyph.path, face.cap, first..first + many));
        left -= many;
    }
    fields.rows.len() == wanted
}

/// Lets the fields go (17 KiB a letter): a port that leaves the chooser for a race has no other
/// use for them.
pub fn release() {
    lock().take();
}

fn field(path: &str, cap: f32, rows: std::ops::Range<usize>) -> Vec<[f32; ACROSS]> {
    let edges: Vec<_> = edges(path)
        .into_iter()
        .map(|edge| edge.map(|[x, y]| [x / cap, y / cap]))
        .collect();
    rows.map(|row| {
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

/// The rows a turning letter with capitals `high` screen pixels high is drawn in: one a pixel, up
/// to [`ROWS`]. More of them than pixels cost a console its frame and show nothing.
fn rows(high: f32) -> usize {
    (((1.0 + ABOVE + BELOW) * high).ceil() as usize).clamp(1, ROWS)
}

/// Draws a shape `t` of the way from one letter to another, `None` for no letter at all: a letter
/// thins away to nothing and grows from it. Accents fade.
fn morph(
    ink: &mut Ink,
    fields: &Fields,
    slot: Slot,
    shapes: (Option<char>, Option<char>),
    color: Rgba,
    t: f32,
) {
    for (letter, share) in [(shapes.0, 1.0 - t), (shapes.1, t)] {
        let faint = [color[0], color[1], color[2], color[3] * share];
        if let Some(letter) = letter {
            accent(ink, Slot { letter, ..slot }, faint);
        }
    }
    let field = |letter: Option<char>| letter.and_then(|c| fields.get(bare(c).0));
    let (a, b) = (field(shapes.0), field(shapes.1));
    let sample = |row: usize, column: usize| match (a, b) {
        (Some(a), Some(b)) => mix(a[row][column], b[row][column], t),
        (Some(a), None) => a[row][column] - DEEP * t,
        (None, Some(b)) => b[row][column] - DEEP * (1.0 - t),
        (None, None) => -1.0,
    };
    let rows = rows(slot.high * ink.pixels);
    let tall = (1.0 + ABOVE + BELOW) / rows as f32;
    for r in 0..rows {
        let down = (r as f32 + 0.5) * tall / STEP;
        let above = (down as usize).min(DOWN - 2);
        let part = down - above as f32;
        let row = std::array::from_fn(|c| mix(sample(above, c), sample(above + 1, c), part));
        for [left, right] in spans(&row) {
            let rect = [
                slot.x + left * slot.high,
                slot.base - (1.0 + ABOVE - r as f32 * tall) * slot.high,
                (right - left) * slot.high,
                tall * slot.high,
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
        prepare();
        let kept = lock();
        let fields = kept.as_ref().expect("prepared");
        let middle =
            |letter: char| spans(&fields.get(letter).expect("a letter")[DOWN / 2 - 4]).len();
        assert_eq!((middle('I'), middle('O'), middle('U')), (1, 2, 2));
        // The cap height's stem, between the outline's own edges.
        let glyph = &face().glyphs[&'I'];
        let [left, right] = spans(&fields.get('I').expect("I")[DOWN / 2])[0];
        assert!((left - glyph.left / face().cap).abs() < 0.01);
        assert!((right - glyph.right / face().cap).abs() < 0.01);
    }

    #[test]
    fn a_turning_letter_has_a_row_a_pixel() {
        assert_eq!(rows(0.0), 1);
        assert_eq!(rows(1000.0), ROWS);
        let high = 30.0;
        let many = rows(high);
        assert!(
            many as f32 >= (1.0 + ABOVE + BELOW) * high && many < ROWS / 3,
            "{many}"
        );
    }

    #[test]
    fn a_letter_thinned_all_the_way_is_gone() {
        prepare();
        let kept = lock();
        let fields = kept.as_ref().expect("prepared");
        for &letter in &fields.order {
            let field = fields.get(letter).expect("its own letter");
            let deepest = field.iter().flatten().copied().fold(0.0, f32::max);
            assert!((0.01..=DEEP).contains(&deepest), "{letter}: {deepest}");
        }
    }

    #[test]
    fn a_few_rows_at_a_time_make_the_same_fields_for_the_titles_letters_alone() {
        release();
        let titles = ["WIPEOUT PURE", "WIPEOUT PULSE"];
        let mut steps = 0;
        while !warm(&titles, 5) {
            steps += 1;
        }
        assert!(steps > 1);
        let kept = lock();
        let fields = kept.as_ref().expect("warmed");
        assert_eq!(fields.order.len(), "EILOPRSTUW".len());
        assert!(fields.ready(titles[0]) && fields.ready(titles[1]));
        assert!(fields.get('A').is_none());
        let face = face();
        let whole = field(face.glyphs[&'U'].path, face.cap, 0..DOWN);
        assert_eq!(fields.get('U').expect("U"), &whole[..]);
    }

    #[test]
    fn a_title_turns_only_once_its_letters_are_there() {
        release();
        let sheet = oag_hud::sprite::Sheet::default();
        let drawn = |turned| {
            let mut ink = Ink::new(&sheet, 1.0, crate::shell::launcher::theme::LIGHT);
            turn(
                &mut ink,
                "WIPEOUT PURE",
                "WIPEOUT PULSE",
                ROOM,
                [1.0; 4],
                turned,
            );
            ink.out
        };
        assert_eq!(drawn(0.5), drawn(1.0));
        while !warm(&["WIPEOUT PURE", "WIPEOUT PULSE"], DOWN) {}
        assert_ne!(drawn(0.5), drawn(1.0));
    }

    #[test]
    fn a_title_is_drawn_while_the_fields_are_being_worked_out() {
        let (done, drawn) = std::sync::mpsc::channel();
        let held = lock();
        let picture = std::thread::spawn(move || {
            let sheet = oag_hud::sprite::Sheet::default();
            let mut ink = Ink::new(&sheet, 1.0, crate::shell::launcher::theme::LIGHT);
            turn(
                &mut ink,
                "WIPEOUT PURE",
                "WIPEOUT PULSE",
                ROOM,
                [1.0; 4],
                0.5,
            );
            done.send(()).expect("the test waits");
        });
        let waited = drawn.recv_timeout(std::time::Duration::from_secs(20));
        drop(held);
        picture.join().expect("the picture");
        waited.expect("turn waited for the fields");
    }

    /// The sprites of `title` at rest, each with its place, off a sheet with the lettering alone.
    fn drawn(title: &str) -> Vec<Rect> {
        let sheet = oag_hud::sprite::Sheet::build_with(&[], artwork(1.0), &mut Vec::new());
        let mut ink = Ink::new(&sheet, 1.0, super::super::super::theme::LIGHT);
        turn(&mut ink, title, title, ROOM, [1.0; 4], 1.0);
        ink.out
            .iter()
            .map(|draw| match draw {
                Draw::Sprite { rect, .. } => *rect,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    /// Every accented capital of the four languages is its letter with a mark over or under it,
    /// and neither reaches the header or the line under the title.
    #[test]
    fn an_accented_capital_keeps_its_mark() {
        let accented = "ÄÖÜÉÈÊËÀÂÇÃÕÁÍÓÚÎÏÔÛÙŸ";
        for letter in accented.chars() {
            let (base, mark) = bare(letter);
            assert!(mark.is_some() && base.is_ascii_uppercase(), "{letter}");
            for title in [letter.to_string(), letter.to_lowercase().to_string()] {
                let [mark, body] = drawn(&title)[..] else {
                    panic!("{letter} is a letter and a mark");
                };
                let middle = |[_, y, _, h]: Rect| y + h / 2.0;
                if letter == 'Ç' {
                    assert!(middle(mark) > middle(body) + body[3] / 4.0, "{letter}");
                } else {
                    assert!(middle(mark) < middle(body) - body[3] / 4.0, "{letter}");
                }
                let texel = PAD * 32.5 / 48.0;
                assert!(
                    mark[1] + texel >= ROOM[1] - SPARE_ABOVE - 0.01,
                    "{letter}: {mark:?}"
                );
                let floor = ROOM[1] + ROOM[3] + SPARE_BELOW;
                assert!(
                    mark[1] + mark[3] - texel <= floor + 1.0,
                    "{letter}: {mark:?}"
                );
            }
        }
        for whole in "ÆØŒ[]".chars() {
            assert_eq!(drawn(&whole.to_string()).len(), 1, "{whole}");
        }
    }

    #[test]
    fn a_letter_the_face_lacks_shows_as_missing() {
        let letters = |title: &str| -> String {
            let words = place(title, ROOM);
            words.iter().flatten().map(|slot| slot.letter).collect()
        };
        assert_eq!(letters("Łódź"), "?ÓD?");
        assert_eq!(letters("night_run"), "NIGHTRUN");
    }
}

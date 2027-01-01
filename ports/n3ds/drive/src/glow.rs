//! The HUD's glow stamps (`oag_hud::boost_smear`) without a bloom chain: the speed bar's
//! under a speed pad's boost and the energy bar's after an absorbed pickup.
//!
//! The original's bloom over flat rectangles can be worked out on the processor: a bright pass
//! of the bar's colour times the stamp's mask at 240 by 136, the 11 tap blur each way with
//! each tap cut to a byte, and the composite's strength (`oag_display::bloom`, which `oag_post`
//! shares; that crate links the GPU library and cannot be used here). The result is laid
//! out as a mesh with a vertex on each texel centre, to be added over the picture. The scene
//! showing through the bar is left out: the bar's own colour at its alpha is what glows.

use oag_display::bloom::{
    BLOOM_HEIGHT, BLOOM_WIDTH, BLUR_RADIUS, BLUR_WEIGHTS, COMPOSITE_STRENGTH,
};
use oag_hud::Frame;
use oag_hud::sprite::Sheet;
use oag_ui::frontend::Draw;

const BUFFER: (f32, f32) = (BLOOM_WIDTH as f32, BLOOM_HEIGHT as f32);
/// The blur's distinct weights, and which of them each of its 11 taps has.
const LEVELS: [u32; 5] = [
    BLUR_WEIGHTS[0] as u32,
    BLUR_WEIGHTS[1] as u32,
    BLUR_WEIGHTS[2] as u32,
    BLUR_WEIGHTS[3] as u32,
    BLUR_WEIGHTS[4] as u32,
];
const TAPS: [usize; BLUR_WEIGHTS.len()] = {
    let mut taps = [0; BLUR_WEIGHTS.len()];
    let mut i = 0;
    while i < BLUR_WEIGHTS.len() {
        let weight = BLUR_WEIGHTS[i] as u32;
        let mut level = 0;
        while LEVELS[level] != weight {
            level += 1;
        }
        taps[i] = level;
        i += 1;
    }
    taps
};
const REACH: i32 = BLUR_RADIUS;
const STRENGTH: u32 = COMPOSITE_STRENGTH as u32;

/// A node that adds nothing.
pub const BLACK: [u8; 4] = [0, 0, 0, 0xff];

/// The glow as a grid of nodes: a colour where a column and a row cross, blended between by
/// two triangles a quad, split from its top left. A quad of four [`BLACK`] nodes is not drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// The columns' places in the HUD's grid.
    pub columns: Vec<f32>,
    rows: Vec<f32>,
    colors: Vec<[u8; 4]>,
}

impl Mesh {
    /// Each row's place in the HUD's grid and its nodes' colours, from the top.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = (&f32, &[[u8; 4]])> {
        self.rows
            .iter()
            .zip(self.colors.chunks_exact(self.columns.len().max(1)))
    }
}

/// A flat rectangle that glows: its place in the HUD's grid, and its colour in bytes, the
/// stamp's mask and the coverage folded in.
#[derive(Debug, Clone, Copy)]
pub struct Lit {
    pub rect: [f32; 4],
    pub color: [f32; 3],
}

/// The sheet's mean colour over `uv` (sheet pixels), each texel weighted by its alpha, and
/// the mean alpha.
fn mean(sheet: &Texels<impl Fn(usize, usize) -> [u8; 4]>, uv: [f32; 4]) -> [f32; 4] {
    let [u, v, wide, high] = uv;
    let at = |value: f32, size: u32| (value.max(0.0).round() as u32).min(size) as usize;
    let (from_x, from_y) = (at(u, sheet.width), at(v, sheet.height));
    let (to_x, to_y) = (at(u + wide, sheet.width), at(v + high, sheet.height));
    let (mut sum, mut alpha) = ([0_u32; 3], 0_u32);
    for y in from_y..to_y {
        for x in from_x..to_x {
            let p = (sheet.at)(x, y);
            let a = u32::from(p[3]);
            for c in 0..3 {
                sum[c] += u32::from(p[c]) * a;
            }
            alpha += a;
        }
    }
    let count = (to_x - from_x) * (to_y - from_y);
    if alpha == 0 {
        return [0.0; 4];
    }
    let color = |c: usize| sum[c] as f32 / alpha as f32;
    [
        color(0),
        color(1),
        color(2),
        alpha as f32 / (255 * count) as f32,
    ]
}

/// What glows in `frame`: each stamp's rectangle in the colour of the sprites drawn on it.
fn lit(frame: &Frame, sheet: &Texels<impl Fn(usize, usize) -> [u8; 4]>) -> Vec<Lit> {
    let mut lit = Vec::new();
    // A boost's copies share their picture: each is read off the sheet once.
    let mut means: Vec<([f32; 4], [f32; 4])> = Vec::new();
    for stamp in frame.glow.iter().filter(|stamp| stamp.value > 0) {
        // The copies of a boost lie over one another, each at its share of the alpha.
        let (mut color, mut alpha) = ([0.0; 3], 0.0_f32);
        for draw in &frame.sprites {
            let Draw::Sprite {
                rect,
                uv,
                color: tint,
            } = draw
            else {
                continue;
            };
            if (rect[0] - stamp.rect[0]).abs() > 2.0 || (rect[1] - stamp.rect[1]).abs() > 2.0 {
                continue;
            }
            if (rect[2] - stamp.rect[2]).abs() > 2.0 {
                continue;
            }
            let known = means.iter().find(|(of, _)| of == uv).map(|(_, m)| *m);
            let [r, g, b, a] = known.unwrap_or_else(|| {
                let read = mean(sheet, *uv);
                means.push((*uv, read));
                read
            });
            let a = a * tint[3];
            for (into, from) in color
                .iter_mut()
                .zip([r * tint[0], g * tint[1], b * tint[2]])
            {
                *into = from * a + *into * (1.0 - a);
            }
            alpha = a + alpha * (1.0 - a);
        }
        if alpha <= 0.0 {
            continue;
        }
        let mask = f32::from(stamp.value) / 255.0;
        lit.push(Lit {
            rect: stamp.rect,
            color: color.map(|c| c * mask),
        });
    }
    lit
}

/// A texel's three bytes in one word, ten bits apart.
fn packed([r, g, b]: [u32; 3]) -> u32 {
    r | g << 10 | b << 20
}

fn unpacked(texel: u32) -> [u32; 3] {
    [texel & 1023, texel >> 10 & 1023, texel >> 20]
}

/// What each byte adds under each weight.
static SHARES: [[u32; 5]; 256] = {
    let mut shares = [[0; 5]; 256];
    let mut at = 0;
    while at < 256 * 5 {
        shares[at / 5][at % 5] = (at as u32 / 5 * (LEVELS[at % 5] + 1)) >> 8;
        at += 1;
    }
    shares
};

/// What a texel adds under each weight, packed likewise: a tap's byte is at most 64, so the
/// 11 of a pass cannot carry into the next channel.
fn shares(texel: u32) -> [u32; 5] {
    let [r, g, b] = unpacked(texel).map(|c| &SHARES[c as usize & 255]);
    std::array::from_fn(|level| packed([r[level], g[level], b[level]]))
}

/// Which texels of an axis are alike: each one's class, counted up at every change, so that
/// alike texels are neighbours.
struct Classes {
    of: Vec<usize>,
    /// Each class's first texel.
    first: Vec<usize>,
}

impl Classes {
    fn new(count: usize, same: impl Fn(usize) -> bool) -> Self {
        let (mut of, mut first) = (Vec::with_capacity(count), Vec::new());
        for at in 0..count {
            if at == 0 || !same(at) {
                first.push(at);
            }
            of.push(first.len() - 1);
        }
        Self { of, first }
    }

    /// The classes a blur along the axis leaves: a texel is as the one before where both
    /// see the same class under all their taps.
    fn blurred(&self) -> Self {
        let last = self.of.len() - 1;
        let reach = REACH as usize;
        Self::new(self.of.len(), |at| {
            self.of[at.saturating_sub(reach + 1)] == self.of[(at + reach).min(last)]
        })
    }

    fn count(&self) -> usize {
        self.first.len()
    }
}

/// One pass along a line of `classes`, whose shares are `line`. `each` takes a result for
/// each of the `blurred` classes, `texels` is room to work in. The buffer's margin is clear,
/// so a tap past its end adds nothing.
fn pass(
    classes: &Classes,
    blurred: &Classes,
    line: &[[u32; 5]],
    texels: &mut Vec<[u32; 5]>,
    mut each: impl FnMut(usize, u32),
) {
    texels.clear();
    texels.extend(classes.of.iter().map(|&class| line[class]));
    for (into, &at) in blurred.first.iter().enumerate() {
        let taps = at
            .checked_sub(REACH as usize)
            .and_then(|from| texels[from..].first_chunk::<{ TAPS.len() }>());
        let sum = taps.map_or(0, |taps| {
            taps.iter()
                .zip(TAPS)
                .fold(0, |sum, (shares, level)| sum + shares[level])
        });
        // Only a channel past a byte has either of these bits.
        const PAST: u32 = 0x300 | 0x300 << 10 | 0x300 << 20;
        each(
            into,
            match sum & PAST {
                0 => sum,
                _ => packed(unpacked(sum).map(|c| c.min(255))),
            },
        );
    }
}

/// The lines of the buffer a mesh needs: those where the picture is not a straight
/// continuation of both neighbours.
fn kept(count: usize, same: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    (0..count)
        .filter(|&i| i == 0 || i + 1 == count || !(same(i, i - 1) && same(i, i + 1)))
        .collect()
}

/// The glow of `frame`, to be added over a HUD laid on a grid of `grid` units.
#[must_use]
pub fn mesh(frame: &Frame, sheet: &Sheet, grid: (f32, f32)) -> Mesh {
    let row = sheet.width as usize;
    let at = |x: usize, y: usize| {
        let p = &sheet.rgba[(y * row + x) * 4..][..4];
        [p[0], p[1], p[2], p[3]]
    };
    let texels = Texels {
        width: sheet.width,
        height: sheet.height,
        at,
    };
    mesh_of(frame, &texels, grid)
}

/// [`mesh`] for a sheet whose pixels do not lie row after row.
#[must_use]
pub fn mesh_of(
    frame: &Frame,
    sheet: &Texels<impl Fn(usize, usize) -> [u8; 4]>,
    grid: (f32, f32),
) -> Mesh {
    spread(&lit(frame, sheet), grid)
}

/// A HUD sheet's size and how one of its RGBA8888 texels is read.
pub struct Texels<F: Fn(usize, usize) -> [u8; 4]> {
    pub width: u32,
    pub height: u32,
    pub at: F,
}

/// [`mesh`] for rectangles already coloured.
///
/// The rectangles leave the buffer few different columns and rows, and the blur few more, so
/// both passes work on one texel for each of those.
#[must_use]
pub fn spread(lit: &[Lit], grid: (f32, f32)) -> Mesh {
    if lit.is_empty() {
        return Mesh::default();
    }
    let texel = (grid.0 / BUFFER.0, grid.1 / BUFFER.1);
    let edge = |of: fn(&Lit) -> f32, pick: fn(f32, f32) -> f32| {
        lit.iter().map(of).reduce(pick).unwrap_or_default()
    };
    // The buffer's part the glow can reach, with the blur's own width clear around it.
    let pad = 2 * REACH + 1;
    let left = (edge(|l| l.rect[0], f32::min) / texel.0).floor() as i32 - pad;
    let top = (edge(|l| l.rect[1], f32::min) / texel.1).floor() as i32 - pad;
    let right = (edge(|l| l.rect[0] + l.rect[2], f32::max) / texel.0).ceil() as i32 + pad;
    let bottom = (edge(|l| l.rect[1] + l.rect[3], f32::max) / texel.1).ceil() as i32 + pad;
    let (wide, high) = ((right - left) as usize, (bottom - top) as usize);
    // Each rectangle's share of every column, then of every row.
    let covered = |first: i32, count: usize, size: f32, side: fn(&Lit) -> (f32, f32)| {
        let mut shares = vec![0.0_f32; lit.len() * count];
        for (l, shares) in lit.iter().zip(shares.chunks_exact_mut(count)) {
            let (from, length) = side(l);
            let to = from + length;
            let start = ((from / size).floor() as i32 - first) as usize;
            for (index, share) in shares.iter_mut().enumerate().skip(start) {
                let at = (first + index as i32) as f32 * size;
                // Comparisons: `min` and `max` are calls on this processor.
                if at >= to {
                    break;
                }
                let end = if at + size < to { at + size } else { to };
                let begin = if at > from { at } else { from };
                if end > begin {
                    *share = (end - begin) / size;
                }
            }
        }
        shares
    };
    let across = covered(left, wide, texel.0, |l| (l.rect[0], l.rect[2]));
    let down = covered(top, high, texel.1, |l| (l.rect[1], l.rect[3]));
    let alike = |shares: &[f32], count: usize| {
        Classes::new(count, |at| {
            shares.chunks_exact(count).all(|l| l[at] == l[at - 1])
        })
    };
    let (columns, rows) = (alike(&across, wide), alike(&down, high));
    let (columns_out, rows_out) = (columns.blurred(), rows.blurred());

    // The first pass, a column of the result after another so that the second runs along it.
    let mut line = Vec::with_capacity(columns.count().max(rows.count()));
    let mut texels = Vec::with_capacity(wide.max(high));
    let mut half = vec![0; columns_out.count() * rows.count()];
    for (row, &y) in rows.first.iter().enumerate() {
        line.clear();
        line.extend(columns.first.iter().map(|&x| {
            let mut color = [0.0_f32; 3];
            for (at, l) in lit.iter().enumerate() {
                let part = down[at * high + y] * across[at * wide + x];
                // Most of a bar's texels are wholly covered.
                if part >= 1.0 {
                    color = l.color;
                } else if part > 0.0 {
                    for (into, from) in color.iter_mut().zip(l.color) {
                        *into += (from - *into) * part;
                    }
                }
            }
            shares(packed(color.map(|c| c.clamp(0.0, 255.0) as u32)))
        }));
        pass(
            &columns,
            &columns_out,
            &line,
            &mut texels,
            |column, texel| {
                half[column * rows.count() + row] = texel;
            },
        );
    }
    // What is added, column after column.
    let high_out = rows_out.count();
    let mut added = vec![0; columns_out.count() * high_out];
    for (from, into) in half
        .chunks_exact(rows.count())
        .zip(added.chunks_exact_mut(high_out))
    {
        line.clear();
        line.extend(from.iter().map(|&texel| shares(texel)));
        pass(&rows, &rows_out, &line, &mut texels, |row, texel| {
            into[row] = packed(unpacked(texel).map(|c| c * STRENGTH / 255));
        });
    }

    let same_column = |a: usize, b: usize| {
        let (a, b) = (columns_out.of[a], columns_out.of[b]);
        a == b || added[a * high_out..][..high_out] == added[b * high_out..][..high_out]
    };
    let same_row = |a: usize, b: usize| {
        let (a, b) = (rows_out.of[a], rows_out.of[b]);
        a == b
            || added
                .chunks_exact(high_out)
                .all(|column| column[a] == column[b])
    };
    let (columns, rows) = (kept(wide, same_column), kept(high, same_row));
    let mut colors = Vec::with_capacity(columns.len() * rows.len());
    for &row in &rows {
        colors.extend(columns.iter().map(|&column| {
            let texel = added[columns_out.of[column] * high_out + rows_out.of[row]];
            let [r, g, b] = unpacked(texel).map(|c| c as u8);
            [r, g, b, 0xff]
        }));
    }
    let places = |lines: &[usize], first: i32, size: f32| {
        lines
            .iter()
            .map(|&line| ((first + line as i32) as f32 + 0.5) * size)
            .collect()
    };
    Mesh {
        columns: places(&columns, left, texel.0),
        rows: places(&rows, top, texel.1),
        colors,
    }
}

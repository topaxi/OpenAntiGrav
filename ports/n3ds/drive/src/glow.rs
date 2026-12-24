//! The HUD's glow stamps (`oag_hud::boost_smear`) without a bloom chain: the speed bar's
//! under a speed pad's boost and the energy bar's after an absorbed pickup.
//!
//! The original's bloom over flat rectangles can be worked out on the processor: a bright pass
//! of the bar's colour times the stamp's mask at 240 by 136, the 11 tap blur each way with
//! each tap cut to a byte, and the composite's strength (`oag_post::bloom`, whose constants
//! these are; that crate links the GPU library and cannot be used here). The result is laid
//! out as a mesh with a vertex on each texel centre, to be added over the picture. The scene
//! showing through the bar is left out: the bar's own colour at its alpha is what glows.

use oag_hud::Frame;
use oag_hud::sprite::Sheet;
use oag_ui::frontend::Draw;

const BUFFER: (f32, f32) = (240.0, 136.0);
/// The blur's distinct weights, and which of them each of its 11 taps has: 20, 30, 40, 50,
/// 64, 64, 64, 50, 40, 30, 20.
const LEVELS: [u32; 5] = [20, 30, 40, 50, 64];
const TAPS: [usize; 11] = [0, 1, 2, 3, 4, 4, 4, 3, 2, 1, 0];
const REACH: i32 = 5;
const STRENGTH: u32 = 0xaf;

/// One corner of the mesh: a place in the HUD's grid and the colour added there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub at: [f32; 2],
    pub color: [u8; 3],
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
fn mean(sheet: &Sheet, uv: [f32; 4]) -> [f32; 4] {
    let [u, v, wide, high] = uv;
    let at = |value: f32, size: u32| (value.max(0.0).round() as u32).min(size) as usize;
    let (from_x, from_y) = (at(u, sheet.width), at(v, sheet.height));
    let (to_x, to_y) = (at(u + wide, sheet.width), at(v + high, sheet.height));
    let (mut sum, mut alpha) = ([0_u32; 3], 0_u32);
    for y in from_y..to_y {
        let row = y * sheet.width as usize;
        for p in sheet.rgba[(row + from_x) * 4..(row + to_x) * 4].chunks_exact(4) {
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
fn lit(frame: &Frame, sheet: &Sheet) -> Vec<Lit> {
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

/// What a texel adds under each weight, packed likewise: a tap's byte is at most 64, so the
/// 11 of a pass cannot carry into the next channel.
fn shares(texel: u32) -> [u32; 5] {
    let texel = unpacked(texel);
    LEVELS.map(|weight| {
        let tap = |c: usize| (texel[c] * (weight + 1)) >> 8;
        packed([tap(0), tap(1), tap(2)])
    })
}

/// One pass along a line: `into` takes a result a texel of `line`, whose margin is clear, so
/// no tap that matters falls outside it.
fn pass(line: &[[u32; 5]], into: &mut [u32]) {
    let reach = REACH as usize;
    for (into, window) in into.iter_mut().skip(reach).zip(line.windows(TAPS.len())) {
        let sum = window
            .iter()
            .zip(TAPS)
            .fold(0, |sum, (shares, level)| sum + shares[level]);
        *into = packed(unpacked(sum).map(|c| c.min(255)));
    }
}

/// The pass across a `wide` buffer. The flat rows of a bar repeat, so a row equal to the
/// one above takes its result.
fn across(from: &[u32], wide: usize) -> Vec<u32> {
    let mut to = vec![0; from.len()];
    let mut line = vec![[0; 5]; wide];
    for row in 0..from.len() / wide {
        let at = row * wide;
        if row > 0 && from[at..at + wide] == from[at - wide..at] {
            to.copy_within(at - wide..at, at);
            continue;
        }
        for (into, texel) in line.iter_mut().zip(&from[at..at + wide]) {
            *into = shares(*texel);
        }
        pass(&line, &mut to[at..at + wide]);
    }
    to
}

/// The pass down the same buffer, a repeated column taking its neighbour's result likewise.
fn down(from: &[u32], wide: usize) -> Vec<u32> {
    let mut to = vec![0; from.len()];
    let high = from.len() / wide;
    let mut line = vec![[0; 5]; high];
    let mut result = vec![0; high];
    for column in 0..wide {
        let repeats = column > 0
            && (0..high).all(|row| from[row * wide + column] == from[row * wide + column - 1]);
        if !repeats {
            for (row, into) in line.iter_mut().enumerate() {
                *into = shares(from[row * wide + column]);
            }
            result.fill(0);
            pass(&line, &mut result);
        }
        for (row, texel) in result.iter().enumerate() {
            to[row * wide + column] = *texel;
        }
    }
    to
}

/// The lines of the buffer a mesh needs: those where the picture is not a straight
/// continuation of both neighbours.
fn kept(count: usize, same: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    (0..count)
        .filter(|&i| i == 0 || i + 1 == count || !(same(i, i - 1) && same(i, i + 1)))
        .collect()
}

/// The triangles, three corners each, that add `frame`'s glow over a HUD laid on a grid of
/// `grid` units.
#[must_use]
pub fn mesh(frame: &Frame, sheet: &Sheet, grid: (f32, f32)) -> Vec<Corner> {
    spread(&lit(frame, sheet), grid)
}

/// [`mesh`] for rectangles already coloured.
#[must_use]
pub fn spread(lit: &[Lit], grid: (f32, f32)) -> Vec<Corner> {
    if lit.is_empty() {
        return Vec::new();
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
    let mut bright = vec![[0.0_f32; 3]; wide * high];
    let mut columns = Vec::with_capacity(wide);
    for l in lit {
        let [x, y, w, h] = l.rect;
        // The share of each texel from `first` on that `from .. from + length` covers, and
        // where it begins: nothing outside is visited.
        let covered = |first: i32, count: usize, size: f32, from: f32, length: f32| {
            let start = ((from / size).floor() as i32 - first).clamp(0, count as i32) as usize;
            let end =
                (((from + length) / size).ceil() as i32 - first).clamp(0, count as i32) as usize;
            let share = move |index: usize| {
                let at = (first + index as i32) as f32 * size;
                ((at + size).min(from + length) - at.max(from)).max(0.0) / size
            };
            (start, (start..end).map(share))
        };
        let (start, shares) = covered(left, wide, texel.0, x, w);
        columns.clear();
        columns.extend(shares);
        let (top_row, rows) = covered(top, high, texel.1, y, h);
        for (row, down) in (top_row..).zip(rows) {
            let into = &mut bright[row * wide + start..][..columns.len()];
            for (into, across) in into.iter_mut().zip(&columns) {
                let part = down * across;
                // Most of a bar's texels are wholly covered.
                if part >= 1.0 {
                    *into = l.color;
                    continue;
                }
                for c in 0..3 {
                    into[c] += (l.color[c] - into[c]) * part;
                }
            }
        }
    }
    let bytes: Vec<u32> = bright
        .iter()
        .map(|t| packed(t.map(|c| c.clamp(0.0, 255.0) as u32)))
        .collect();
    let blurred = down(&across(&bytes, wide), wide);
    let added: Vec<[u8; 3]> = blurred
        .iter()
        .map(|t| unpacked(*t).map(|c| (c * STRENGTH / 255) as u8))
        .collect();
    let columns = kept(wide, |a, b| {
        (0..high).all(|row| added[row * wide + a] == added[row * wide + b])
    });
    let rows = kept(high, |a, b| {
        added[a * wide..][..wide] == added[b * wide..][..wide]
    });
    let corner = |column: usize, row: usize| Corner {
        at: [
            ((left + column as i32) as f32 + 0.5) * texel.0,
            ((top + row as i32) as f32 + 0.5) * texel.1,
        ],
        color: added[row * wide + column],
    };
    let mut corners = Vec::new();
    for down in rows.windows(2) {
        for across in columns.windows(2) {
            let quad = [
                corner(across[0], down[0]),
                corner(across[1], down[0]),
                corner(across[1], down[1]),
                corner(across[0], down[1]),
            ];
            if quad.iter().all(|c| c.color == [0; 3]) {
                continue;
            }
            corners.extend([quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
        }
    }
    corners
}

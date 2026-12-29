//! A pipe's jet: the circuit authors a flat ribbon from the mouth, which this replaces with a
//! round tube along the same line, drops torn off it and a splash at its foot. Built once at
//! load; the vertex shader moves all of it from the clock alone.

use super::live::{DROP, PUFF, Thrown, share, throw};
use super::{FallVertex, Falls};
use crate::mesh::Model;

/// `FallVertex::kind` of a jet's tube.
pub const TUBE: f32 = 9.0;

/// Rows along a jet and segments round it.
const ROWS: usize = 96;
const SEGMENTS: usize = 24;
/// Vertices nearer than this in height are one row of the authored ribbon.
const SAME_ROW: f32 = 0.6;
/// How far a jet's water falls on past the authored ribbon's end while it fades.
const TAIL: f32 = 10.0;

/// One row of an authored ribbon.
struct Row {
    centre: [f32; 3],
    half: f32,
    across: [f32; 3],
    /// Each vertex of the row and its colour: the ribbon's light and shade run across it.
    points: Vec<([f32; 3], [f32; 4])>,
}

impl Row {
    /// The colour at the row's end towards `side`.
    fn end(&self, side: [f32; 3]) -> [f32; 4] {
        self.points
            .iter()
            .max_by(|a, b| dot(a.0, side).total_cmp(&dot(b.0, side)))
            .map_or([1.0; 4], |p| p.1)
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn add(a: [f32; 3], b: [f32; 3], scale: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i] * scale)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let length = dot(a, a).sqrt().max(1e-6);
    a.map(|v| v / length)
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A jet at one height: its centre, half width and the colours of its two sides.
type Sample = ([f32; 3], f32, [[f32; 4]; 2]);

/// The separate ribbons of one draw: the model's vertex indices joined by its triangles.
fn pieces(model: &Model, indices: &[u32]) -> Vec<Vec<u32>> {
    let key = |i: u32| {
        model.vertices[i as usize]
            .position
            .map(|v| (v * 10.0).round() as i64)
    };
    let mut ids = std::collections::BTreeMap::new();
    let mut members: Vec<u32> = Vec::new();
    let mut parent: Vec<usize> = Vec::new();
    let mut corners = Vec::with_capacity(indices.len());
    for &i in indices {
        let id = *ids.entry(key(i)).or_insert_with(|| {
            members.push(i);
            parent.push(parent.len());
            parent.len() - 1
        });
        corners.push(id);
    }
    fn root(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    for t in corners.as_chunks::<3>().0 {
        // A strip's joining triangles have no area, and join ribbons that stand apart.
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            continue;
        }
        let a = root(&mut parent, t[0]);
        for &other in &t[1..] {
            let b = root(&mut parent, other);
            parent[b] = a;
        }
    }
    let mut out: std::collections::BTreeMap<usize, Vec<u32>> = Default::default();
    for (id, &i) in members.iter().enumerate() {
        out.entry(root(&mut parent, id)).or_default().push(i);
    }
    out.into_values().collect()
}

/// The ribbon's rows from the mouth down.
fn rows(model: &Model, piece: &[u32]) -> Vec<Row> {
    let mut sorted: Vec<u32> = piece.to_vec();
    let height = |i: u32| model.vertices[i as usize].position[1];
    sorted.sort_by(|&a, &b| height(b).total_cmp(&height(a)));
    let mut groups: Vec<Vec<u32>> = Vec::new();
    for i in sorted {
        match groups.last_mut() {
            Some(group) if height(group[0]) - height(i) < SAME_ROW => group.push(i),
            _ => groups.push(vec![i]),
        }
    }
    groups
        .into_iter()
        .filter(|group| group.len() > 1)
        .map(|group| {
            let at = |i: u32| model.vertices[i as usize].position;
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for &i in &group {
                let v = &model.vertices[i as usize];
                for a in 0..3 {
                    low[a] = low[a].min(v.position[a]);
                    high[a] = high[a].max(v.position[a]);
                }
            }
            let centre = std::array::from_fn(|a| (low[a] + high[a]) * 0.5);
            // The vertex farthest out gives the row's direction.
            let farthest = group
                .iter()
                .map(|&i| {
                    let off = sub(at(i), centre);
                    [off[0], 0.0, off[2]]
                })
                .max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)))
                .unwrap_or([1.0, 0.0, 0.0]);
            Row {
                centre,
                half: dot(farthest, farthest).sqrt(),
                across: unit(farthest),
                points: group
                    .iter()
                    .map(|&i| (at(i), model.vertices[i as usize].colour))
                    .collect(),
            }
        })
        .collect()
}

/// Whether every ribbon of a draw has the two rows a jet is built between.
pub fn buildable(model: &Model, indices: &[u32]) -> bool {
    let pieces = pieces(model, indices);
    !pieces.is_empty() && pieces.iter().all(|piece| rows(model, piece).len() >= 2)
}

/// Appends the jets of one authored draw to `falls`: a tube for each of its ribbons, then what
/// the jets throw.
pub fn jets(falls: &mut Falls, model: &Model, indices: &[u32], mean: f32) {
    for (number, piece) in pieces(model, indices).iter().enumerate() {
        let rows = rows(model, piece);
        if rows.len() >= 2 {
            jet(falls, &rows, number, mean);
        }
    }
}

fn jet(falls: &mut Falls, rows: &[Row], number: usize, mean: f32) {
    let top = rows[0].centre;
    let bottom = rows[rows.len() - 1].centre;
    // The way the jet leaves the wall.
    let out = unit([bottom[0] - top[0], 0.0, bottom[2] - top[2]]);
    let mut right = unit([-out[2], 0.0, out[0]]);
    if dot(right, rows[rows.len() / 2].across) < 0.0 {
        right = right.map(|v| -v);
    }
    // Sampled evenly in height, so the tube is as fine at the foot as at the mouth.
    let at_height = |y: f32| -> Sample {
        let next = rows
            .iter()
            .position(|r| r.centre[1] <= y)
            .unwrap_or(rows.len() - 1)
            .max(1);
        let (a, b) = (&rows[next - 1], &rows[next]);
        let t = ((a.centre[1] - y) / (a.centre[1] - b.centre[1]).max(1e-3)).clamp(0.0, 1.0);
        (
            add(a.centre, sub(b.centre, a.centre), t),
            a.half + (b.half - a.half) * t,
            [right.map(|v| -v), right].map(|side| {
                let (from, to) = (a.end(side), b.end(side));
                std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t)
            }),
        )
    };
    // Past the ribbon's end the water goes on the way its last quarter went.
    let end = at_height(bottom[1]);
    let above = at_height(bottom[1] + (top[1] - bottom[1]) * 0.25);
    let lean = sub(end.0, above.0).map(|v| v / (above.0[1] - end.0[1]).max(1e-3));
    let foot = bottom[1] - TAIL;
    let line: Vec<Sample> = (0..ROWS)
        .map(|row| {
            let y = top[1] + (foot - top[1]) * row as f32 / (ROWS - 1) as f32;
            if y >= bottom[1] {
                at_height(y)
            } else {
                (add(end.0, lean, bottom[1] - y), end.1, end.2)
            }
        })
        .collect();
    let mouth = rows[0].half.max(rows[1].half) * 0.82;
    let base = falls.vertices.len() as u32;
    for row in 0..ROWS {
        let (centre, half, sides) = line[row];
        let before = line[row.saturating_sub(1)].0;
        let after = line[(row + 1).min(ROWS - 1)].0;
        let along = unit(sub(after, before));
        let mut outward = unit(cross(right, along));
        if dot(outward, out) < 0.0 {
            outward = outward.map(|v| -v);
        }
        let radius = (half * 0.78).max(mouth * 0.8);
        // The ribbon is the back of the jet, not its middle.
        // It leaves from the lower part of the mouth, so the grate shows over it.
        let low = (1.0 - row as f32 / 12.0).max(0.0) * mouth * 0.28;
        let centre = add(add(centre, outward, radius * 0.35), [0.0, -1.0, 0.0], low);
        for segment in 0..=SEGMENTS {
            // Counted from the back, where the pattern's seam is out of sight.
            let turn = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            let (sin, cos) = turn.sin_cos();
            let normal = add(outward.map(|v| v * -cos), right, sin);
            let across = sin * 0.5 + 0.5;
            falls.vertices.push(FallVertex {
                position: add(centre, normal, radius),
                colour: std::array::from_fn(|i| sides[0][i] + (sides[1][i] - sides[0][i]) * across),
                texcoord: [segment as f32 / SEGMENTS as f32, 0.0],
                flow: [0.0; 2],
                span: [top[1] - centre[1], centre[1] - foot],
                kind: TUBE,
                mean,
                style: number as f32,
                normal,
                frame: [turn * mouth + number as f32 * 23.0, radius, number as f32],
                axis: [right[0], right[2]],
                edges: [1e3; 2],
            });
        }
    }
    let ring = SEGMENTS as u32 + 1;
    // The back of the tube first and its front last: the pass blends in order, and the wall
    // keeps the eye on the front side.
    let half = SEGMENTS as u32 / 2;
    for pair in 0..half {
        for segment in [pair, SEGMENTS as u32 - 1 - pair] {
            for row in 0..ROWS as u32 - 1 {
                let a = base + row * ring + segment;
                let (b, c) = (a + 1, a + ring);
                falls.indices.extend([a, b, c, c, b, c + 1]);
            }
        }
    }
    spray(falls, base, &line, right, out, number);
}

/// The drops torn off a jet's lower part and the splash at its foot.
fn spray(
    falls: &mut Falls,
    base: u32,
    line: &[Sample],
    right: [f32; 3],
    out: [f32; 3],
    number: usize,
) {
    let mut like = falls.vertices[base as usize];
    // Below the brightness that makes a rock's spray surge.
    like.mean = 0.3;
    let key = number * 300;
    for at in 0..140 {
        let which = key + at;
        let row = ((0.42 + 0.56 * share(which, 3)) * (line.len() - 1) as f32) as usize;
        let (centre, half, sides) = line[row];
        let side = share(which, 4) * 2.0 - 1.0;
        let from = add(add(centre, right, side * half), out, half * 0.6);
        like.colour = sides[usize::from(side > 0.0)];
        let thrown = Thrown {
            kind: DROP,
            at: from,
            across: 0.0,
            velocity: [
                side * 2.5 * share(which, 5),
                -18.0 - 22.0 * share(which, 6),
                1.0 + 2.0 * share(which, 7),
            ],
            life: 0.25 + 0.35 * share(which, 8),
            size: 0.12 + 0.3 * share(which, 9),
            phase: share(which, 10),
            out: 0.0,
        };
        throw(falls, &like, &thrown);
    }
    // A wide thin mist about the foot, at many heights so it makes no row.
    let (foot, half, sides) = line[line.len() - 1];
    like.colour = sides[1];
    like.mean = -0.2;
    for at in 0..10 {
        let which = key + 200 + at;
        let side = share(which, 3) * 2.0 - 1.0;
        let from = add(
            add(foot, right, side * half * 2.6),
            [0.0, 1.0, 0.0],
            14.0 * share(which, 4) - 3.0,
        );
        let thrown = Thrown {
            kind: PUFF,
            at: from,
            across: 0.0,
            velocity: [
                side * 4.0,
                -1.0 + 4.0 * share(which, 5),
                -2.0 + 5.0 * share(which, 6),
            ],
            life: 1.2 + 1.4 * share(which, 7),
            size: 3.0 + 3.0 * share(which, 8),
            phase: share(which, 9),
            out: half,
        };
        throw(falls, &like, &thrown);
    }
}

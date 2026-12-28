//! A fall that runs into no water gets a mesh of its own over the authored sheet, fine enough
//! to be pushed about in time, and the drops and mist that leave it. Built once at load; the
//! vertex shader moves all of it from the clock alone.

use std::collections::{BTreeMap, BTreeSet};

use super::shape::Rock;
use super::{FallVertex, Falls};

/// `FallVertex::kind` of the fine sheet, of a thrown drop and of a puff of mist.
pub const SHEET: f32 = 6.0;
pub const DROP: f32 = 7.0;
pub const PUFF: f32 = 8.0;

/// The longest edge the fine sheet keeps, in world units.
const EDGE: f32 = 3.5;

/// An even, repeatable spread: value `which` of the `at`th thrown thing, `0..1`.
pub(super) fn share(at: usize, which: usize) -> f32 {
    let mut n = (at as u32 * 8 + which as u32 + 1).wrapping_mul(0x9e37_79b9);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    ((n ^ (n >> 15)) >> 8) as f32 / 16_777_216.0
}

fn between(a: &FallVertex, b: &FallVertex) -> FallVertex {
    let mid = |x: f32, y: f32| (x + y) * 0.5;
    let mut out = *a;
    out.position = std::array::from_fn(|i| mid(a.position[i], b.position[i]));
    out.colour = std::array::from_fn(|i| mid(a.colour[i], b.colour[i]));
    out.texcoord = std::array::from_fn(|i| mid(a.texcoord[i], b.texcoord[i]));
    out.span = std::array::from_fn(|i| mid(a.span[i], b.span[i]));
    out.normal = std::array::from_fn(|i| mid(a.normal[i], b.normal[i]));
    out.frame = std::array::from_fn(|i| mid(a.frame[i], b.frame[i]));
    out.edges = std::array::from_fn(|i| mid(a.edges[i], b.edges[i]));
    out
}

fn long(a: &FallVertex, b: &FallVertex) -> bool {
    let d: [f32; 3] = std::array::from_fn(|i| a.position[i] - b.position[i]);
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > EDGE * EDGE
}

/// Splits the triangles of `falls.indices[start..]` until no edge is longer than [`EDGE`].
/// Both triangles on an edge see the same length, so no crack opens between them.
fn refine(falls: &mut Falls, start: usize) {
    let mut triangles: Vec<[u32; 3]> = falls.indices[start..].as_chunks::<3>().0.to_vec();
    let mut middles: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for _ in 0..10 {
        let mut next = Vec::with_capacity(triangles.len() * 2);
        let mut split = false;
        for t in &triangles {
            let mids: [Option<u32>; 3] = std::array::from_fn(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let (va, vb) = (falls.vertices[a as usize], falls.vertices[b as usize]);
                long(&va, &vb).then(|| {
                    *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        falls.vertices.push(between(&va, &vb));
                        falls.vertices.len() as u32 - 1
                    })
                })
            });
            let count = mids.iter().flatten().count();
            split |= count > 0;
            match count {
                0 => next.push(*t),
                3 => {
                    let [a, b, c] = *t;
                    let [ab, bc, ca] = mids.map(|m| m.unwrap_or(a));
                    next.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
                }
                1 => {
                    let k = mids.iter().position(Option::is_some).unwrap_or(0);
                    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    let m = mids[k].unwrap_or(a);
                    next.extend([[a, m, c], [m, b, c]]);
                }
                _ => {
                    // The edge that stays whole is `c a`.
                    let k = mids.iter().position(Option::is_none).unwrap_or(0);
                    let (c, a, b) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    let ab = mids[(k + 1) % 3].unwrap_or(a);
                    let bc = mids[(k + 2) % 3].unwrap_or(b);
                    next.extend([[ab, b, bc], [a, ab, bc], [a, bc, c]]);
                }
            }
        }
        triangles = next;
        if !split {
            break;
        }
    }
    falls.indices.truncate(start);
    falls.indices.extend(triangles.into_iter().flatten());
}

/// One drop or puff: where it leaves from, its velocity across, up and out of the fall, and
/// how long it lives.
pub(super) struct Thrown {
    pub kind: f32,
    pub at: [f32; 3],
    pub across: f32,
    pub velocity: [f32; 3],
    pub life: f32,
    pub size: f32,
    pub phase: f32,
    pub out: f32,
}

pub(super) fn throw(falls: &mut Falls, like: &FallVertex, thrown: &Thrown) {
    let base = falls.vertices.len() as u32;
    for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
        let mut v = *like;
        v.position = thrown.at;
        v.texcoord = corner;
        v.span = [thrown.size, thrown.phase];
        v.kind = thrown.kind;
        v.normal = thrown.velocity;
        v.frame = [thrown.across, thrown.life, thrown.out];
        falls.vertices.push(v);
    }
    falls.indices.extend([0, 1, 2, 2, 1, 3].map(|i| base + i));
}

/// The vertex of the fine sheet nearest `(across, y)`.
fn nearest(falls: &Falls, sheet: &BTreeSet<u32>, across: f32, y: f32) -> FallVertex {
    let off = |v: &FallVertex| (v.frame[0] - across).powi(2) + (v.position[1] - y).powi(2);
    let best = sheet
        .iter()
        .map(|&i| falls.vertices[i as usize])
        .min_by(|a, b| off(a).total_cmp(&off(b)));
    best.unwrap_or_else(|| falls.vertices[0])
}

/// Makes the wall in `falls.indices[start..]` fine and adds what it throws: spray off the lip,
/// water piled up and thrown aside at each rock, and splashes at the foot.
pub fn wall(falls: &mut Falls, start: usize, rocks: &[Rock], lip: f32, foot: f32) {
    refine(falls, start);
    let sheet: BTreeSet<u32> = falls.indices[start..].iter().copied().collect();
    let (mut left, mut right) = (f32::MAX, f32::MIN);
    for &i in &sheet {
        let v = &mut falls.vertices[i as usize];
        v.kind = SHEET;
        left = left.min(v.frame[0]);
        right = right.max(v.frame[0]);
    }
    let width = right - left;
    for at in 0..420 {
        let across = left + share(at, 3) * width;
        let from = nearest(falls, &sheet, across, lip);
        let thrown = Thrown {
            kind: DROP,
            at: from.position,
            across,
            velocity: [
                (share(at, 4) - 0.5) * 5.0,
                1.0 + 5.0 * share(at, 5),
                3.0 + 7.0 * share(at, 6),
            ],
            life: 0.6 + 0.7 * share(at, 7),
            size: 0.12 + 0.28 * share(at, 8),
            phase: share(at, 9),
            out: 0.5,
        };
        throw(falls, &from, &thrown);
    }
    for (number, rock) in rocks.iter().filter(|r| r[2] > 0.0).enumerate() {
        let [middle, drop, half, tall] = *rock;
        let top = lip - drop + tall;
        for at in 0..260 {
            let side = if at % 2 == 0 { 1.0 } else { -1.0 };
            let across = middle + side * half * (0.4 + 0.8 * share(at, 3));
            let y = top - share(at, 4) * share(at, 5) * tall;
            let mut from = nearest(falls, &sheet, across, y);
            // Which side of which rock, which the shader times its surges by.
            let key = number * 2 + usize::from(side > 0.0);
            from.mean = key as f32 + 1.0;
            let reach = 0.55 + 0.9 * share(key, 60);
            let thrown = Thrown {
                kind: DROP,
                at: [from.position[0], y, from.position[2]],
                across,
                velocity: [
                    side * (3.0 + 17.0 * share(at, 6)) * reach,
                    2.0 + 16.0 * share(at, 7),
                    4.0 + 8.0 * share(at, 8),
                ],
                life: 0.5 + 0.6 * share(at, 9),
                size: 0.15 + 0.45 * share(at, 10),
                phase: share(at, 11),
                out: 5.0,
            };
            throw(falls, &from, &thrown);
        }
        for at in 0..26 {
            let side = share(at, 3) * 2.0 - 1.0;
            let across = middle + side * half * 1.3;
            let y = top + 1.0 - side.abs() * side.abs() * tall * 0.9;
            let mut from = nearest(falls, &sheet, across, y);
            // Which side of which rock, which the shader times its surges by.
            let key = number * 2 + usize::from(side > 0.0);
            from.mean = key as f32 + 1.0;
            let reach = 0.55 + 0.9 * share(key, 60);
            let thrown = Thrown {
                kind: PUFF,
                at: [from.position[0], y, from.position[2]],
                across,
                velocity: [side * 5.0 * reach, 2.0 + 4.0 * share(at, 4), 2.0],
                life: 0.7 + 0.5 * share(at, 5),
                size: 2.2 + 2.6 * share(at, 6),
                phase: share(at, 7),
                out: 9.5,
            };
            throw(falls, &from, &thrown);
        }
    }
    for at in 0..420 {
        let across = left + share(at, 3) * width;
        let from = nearest(falls, &sheet, across, foot);
        let thrown = Thrown {
            kind: DROP,
            at: [from.position[0], foot, from.position[2]],
            across,
            velocity: [
                (share(at, 4) - 0.5) * 14.0,
                8.0 + 16.0 * share(at, 5),
                4.0 + 8.0 * share(at, 6),
            ],
            life: 0.6 + 0.6 * share(at, 7),
            size: 0.15 + 0.45 * share(at, 8),
            phase: share(at, 9),
            out: 2.0,
        };
        throw(falls, &from, &thrown);
    }
    // The bank of spray over the lower edge.
    for at in 0..110 {
        let across = left + (at as f32 + share(at, 40)) / 110.0 * width;
        let mut from = nearest(falls, &sheet, across, foot);
        from.mean = -1.0;
        let thrown = Thrown {
            kind: PUFF,
            at: [
                from.position[0],
                foot - 1.0 + 9.0 * share(at, 47),
                from.position[2],
            ],
            across,
            velocity: [
                (share(at, 41) - 0.5) * 6.0,
                2.0 + 5.0 * share(at, 42),
                1.0 + 3.0 * share(at, 43),
            ],
            life: 1.0 + 1.4 * share(at, 44),
            size: 4.0 + 5.0 * share(at, 45),
            phase: share(at, 46),
            out: 10.0 + 4.0 * share(at, 48),
        };
        throw(falls, &from, &thrown);
    }
}

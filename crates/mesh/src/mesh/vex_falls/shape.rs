//! What the falls pass needs to shade a sheet as water and the authored triangles do not
//! carry: smooth normals, where each vertex lies across its fall, how fast the water runs, and
//! the rocks that stand through it. Read off the geometry alone, so any fall has it.

use super::{FallVertex, Model};

/// The most rocks a sheet's water is split by.
pub const ROCKS: usize = 4;

/// Vertices closer than this are one, for normals and for which triangles are connected.
const WELD: f32 = 0.25;

/// A rock in a fall's own plane: across, drop below the lip, half width, half height.
pub type Rock = [f32; 4];

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let length = dot(a, a).sqrt();
    if length > 1.0e-6 {
        a.map(|v| v / length)
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn root(parent: &mut [usize], mut at: usize) -> usize {
    while parent[at] != at {
        parent[at] = parent[parent[at]];
        at = parent[at];
    }
    at
}

/// The vertices of one connected piece of a sheet, and its frame.
struct Piece {
    members: Vec<usize>,
    /// The horizontal direction across the water.
    across: [f32; 2],
    /// The horizontal direction the water faces.
    facing: [f32; 2],
}

/// Fills `normal`, `frame` of the vertices from `from` on, whose triangles are `indices`, and
/// returns the frames' pieces for [`rocks`].
///
/// A `wall` is given its horizontal direction and middle, so that all its pieces share one
/// coordinate across and no seam shows between them.
pub fn frame(
    vertices: &mut [FallVertex],
    from: usize,
    indices: &[u32],
    wall: Option<([f32; 2], f32, f32)>,
) -> Vec<Frame> {
    let count = vertices.len() - from;
    let key = |p: [f32; 3]| p.map(|v| (v / WELD).round() as i64);
    let mut welded = std::collections::BTreeMap::new();
    let ids: Vec<usize> = vertices[from..]
        .iter()
        .enumerate()
        .map(|(at, v)| *welded.entry(key(v.position)).or_insert(at))
        .collect();
    let mut parent: Vec<usize> = (0..count).collect();
    let mut normals = vec![[0.0f32; 3]; count];
    let mut reference = vec![[0.0f32; 3]; count];
    let faces: Vec<([usize; 3], [f32; 3])> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let corner = [0, 1, 2].map(|k| ids[t[k] as usize - from]);
            let p = corner.map(|c| vertices[from + c].position);
            (corner, cross(sub(p[1], p[0]), sub(p[2], p[0])))
        })
        .collect();
    for (corner, _) in &faces {
        let a = root(&mut parent, corner[0]);
        for &other in &corner[1..] {
            let b = root(&mut parent, other);
            parent[b] = a;
        }
    }
    // The sheets are drawn from both sides, so a face's winding says nothing: each piece's
    // faces are turned to agree with its largest.
    for (corner, normal) in &faces {
        let piece = root(&mut parent, corner[0]);
        let flat = [normal[0], 0.0, normal[2]];
        if dot(flat, flat) > dot(reference[piece], reference[piece]) {
            reference[piece] = flat;
        }
    }
    let mut sums = vec![[0.0f32; 3]; count];
    for (corner, normal) in &faces {
        let piece = root(&mut parent, corner[0]);
        let turn = if dot(*normal, reference[piece]) < 0.0 {
            -1.0
        } else {
            1.0
        };
        for a in 0..3 {
            sums[piece][a] += normal[a] * turn;
        }
        for &c in corner {
            for a in 0..3 {
                normals[c][a] += normal[a] * turn;
            }
        }
    }
    let mut pieces: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (at, &id) in ids.iter().enumerate() {
        let piece = root(&mut parent, id);
        pieces.entry(piece).or_default().push(at);
    }
    let pieces: Vec<Piece> = pieces
        .into_iter()
        .map(|(piece, members)| {
            let n = unit([sums[piece][0], 0.0, sums[piece][2]]);
            Piece {
                members,
                across: [-n[2], n[0]],
                facing: [n[0], n[2]],
            }
        })
        .collect();
    let mut frames = Vec::new();
    for piece in &pieces {
        let along = wall.map_or(piece.across, |(axis, ..)| axis);
        let of = |v: &FallVertex| v.position[0] * along[0] + v.position[2] * along[1];
        let at: Vec<(usize, f32, f32)> = piece
            .members
            .iter()
            .map(|&m| {
                let v = &vertices[from + m];
                (m, of(v), v.position[1])
            })
            .collect();
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        for &(_, a, y) in &at {
            (low, high) = (low.min(y), high.max(y));
            (left, right) = (left.min(a), right.max(a));
        }
        let height = (high - low).max(1.0);
        // The authored scroll in world units: how far down the sheet one texture unit reaches.
        let (mut lowest, mut highest) = ((0.0, f32::MAX), (0.0, f32::MIN));
        for &(m, _, y) in &at {
            let v = vertices[from + m].texcoord[1];
            if y < lowest.1 {
                lowest = (v, y);
            }
            if y > highest.1 {
                highest = (v, y);
            }
        }
        let spread = (lowest.0 - highest.0).abs().max(0.05);
        let flow = vertices[from + piece.members[0]].flow;
        let speed = ((flow[0].abs() + flow[1].abs()) * height / spread).clamp(18.0, 90.0);
        let (middle, reach) =
            wall.map_or(((left + right) * 0.5, (right - left) * 0.5), |w| (w.1, w.2));
        // The triangles whose outline bounds this piece: a wall's pieces share one.
        let mine: std::collections::BTreeSet<usize> =
            piece.members.iter().map(|&m| from + m).collect();
        let outline: Vec<[[f32; 2]; 3]> = indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| wall.is_some() || mine.contains(&(t[0] as usize)))
            .map(|t| {
                t.map(|i| {
                    let v = &vertices[i as usize];
                    [of(v), v.position[1]]
                })
            })
            .collect();
        for &(m, a, y) in &at {
            let inside = y.clamp(low + 0.05, (high - 0.05).max(low + 0.05));
            let (start, end) = span_at(&outline, inside).unwrap_or((left, right));
            // The width where this vertex is, so a sheet that tapers keeps its own edge.
            let (mut lo, mut hi) = (a, a);
            for &(_, b, z) in &at {
                if (z - y).abs() <= height / 10.0 {
                    (lo, hi) = (lo.min(b), hi.max(b));
                }
            }
            let (centre, half) = if wall.is_some() {
                (middle, reach)
            } else if hi - lo > (right - left) * 0.35 {
                ((lo + hi) * 0.5, (hi - lo) * 0.5)
            } else {
                (middle, reach)
            };
            let v = &mut vertices[from + m];
            v.frame = [a - centre, half.max(1.0), speed];
            v.axis = along;
            v.edges = [a - start, end - a];
        }
        let top = high;
        frames.push(Frame {
            across: along,
            facing: piece.facing,
            middle,
            half: reach,
            top,
            bottom: low,
            depth: at
                .iter()
                .map(|&(m, ..)| {
                    let p = vertices[from + m].position;
                    p[0] * piece.facing[0] + p[2] * piece.facing[1]
                })
                .collect(),
            points: at.iter().map(|&(_, a, y)| [a, y]).collect(),
        });
    }
    for at in 0..count {
        vertices[from + at].normal = unit(normals[ids[at]]);
    }
    frames
}

/// The sheet's leftmost and rightmost points at height `y`.
fn span_at(triangles: &[[[f32; 2]; 3]], y: f32) -> Option<(f32, f32)> {
    let mut span: Option<(f32, f32)> = None;
    for t in triangles {
        for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if (p[1] - y) * (q[1] - y) > 0.0 || p[1] == q[1] {
                continue;
            }
            let a = p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]);
            let (lo, hi) = span.unwrap_or((a, a));
            span = Some((lo.min(a), hi.max(a)));
        }
    }
    span
}

/// One piece's plane, for finding what stands through it.
#[derive(Debug)]
pub struct Frame {
    across: [f32; 2],
    facing: [f32; 2],
    middle: f32,
    half: f32,
    top: f32,
    bottom: f32,
    depth: Vec<f32>,
    points: Vec<[f32; 2]>,
}

impl Frame {
    /// The sheet's distance along its facing near `(a, y)`.
    fn depth_at(&self, a: f32, y: f32) -> f32 {
        let (mut sum, mut weight) = (0.0, 0.0);
        for (p, &d) in self.points.iter().zip(&self.depth) {
            let w = 1.0 / ((p[0] - a).powi(2) + (p[1] - y).powi(2) + 1.0).powi(2);
            sum += d * w;
            weight += w;
        }
        sum / weight.max(1.0e-12)
    }
}

/// The boxes, in a wide fall's plane, of the opaque geometry standing through it. Drops are
/// measured from `lip`, as the sheets' are.
pub fn rocks(model: &Model, frames: &[Frame], lip: f32) -> [Rock; ROCKS] {
    let mut found: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for frame in frames {
        if frame.half < 25.0 {
            continue;
        }
        for draw in &model.draws {
            for &i in &model.indices[draw.range.start as usize..draw.range.end as usize] {
                let p = model.vertices[i as usize].position;
                let a = p[0] * frame.across[0] + p[2] * frame.across[1];
                let inside = (a - frame.middle).abs() < frame.half * 0.9;
                let height = frame.top - frame.bottom;
                if !inside || p[1] > frame.top - 2.0 || p[1] < frame.bottom + height * 0.05 {
                    continue;
                }
                let out = p[0] * frame.facing[0] + p[2] * frame.facing[1] - frame.depth_at(a, p[1]);
                if !(1.5..18.0).contains(&out.abs()) {
                    continue;
                }
                let q = [a - frame.middle, lip - p[1]];
                let near = found
                    .iter()
                    .position(|(lo, hi)| (0..2).all(|k| q[k] > lo[k] - 9.0 && q[k] < hi[k] + 9.0));
                match near {
                    Some(at) => {
                        let (lo, hi) = &mut found[at];
                        for k in 0..2 {
                            lo[k] = lo[k].min(q[k]);
                            hi[k] = hi[k].max(q[k]);
                        }
                    }
                    None => found.push((q, q)),
                }
            }
        }
    }
    // A rock is a lump; what reaches across the fall is the cliff behind it.
    found.retain(|(lo, hi)| {
        let size = [hi[0] - lo[0], hi[1] - lo[1]];
        size[0] > 2.0 && size[1] > 2.0 && size[0] < 45.0 && size[1] < 60.0
    });
    found.sort_by(|a, b| {
        let area = |(lo, hi): &([f32; 2], [f32; 2])| (hi[0] - lo[0]) * (hi[1] - lo[1]);
        area(b).total_cmp(&area(a))
    });
    let mut out = [[0.0; 4]; ROCKS];
    for (rock, (lo, hi)) in out.iter_mut().zip(found) {
        *rock = [
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (hi[0] - lo[0]) * 0.5,
            (hi[1] - lo[1]) * 0.5,
        ];
    }
    out
}

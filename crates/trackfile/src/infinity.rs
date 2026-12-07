//! A figure-eight circuit whose crossing is a vertical loop, built from
//! arithmetic alone so the same track comes out on every platform.
//!
//! The loop is sunk: its circle is centred on grade, its lowest point a radius below it,
//! and the entry and exit ramp down into it, so the flat pass crosses at ground level through
//! the middle of the circle.
//!
//! The base curve is a lemniscate in the ground plane. Its two passes through
//! the crossing meet at a right angle. One pass stays flat; the other is cut
//! at the crossing and replaced by a full vertical loop that drifts sideways
//! while it turns (a helix), so its entry and exit strips stand either side
//! of the loop and the flat pass runs underneath its highest part.
//! The loop's floor is `mag_floor` collision, so the host's magstrip hold
//! applies there (`oag_physics::maglock`).

use oag_vex::collision::{
    CollisionGeometry, CollisionMesh, CollisionNode, HEADER_WORD, SurfaceKind,
};
use oag_vex::track::{AiTrack, Junction, Path, SHORT_POINT_VERSION, SplinePoint, StartPosition};

use crate::Track;

/// The two grid columns sit 20 apart (`oag_gameplay::spawn::GRID_COLUMN_OFFSET`) either side of
/// the start slot's centre; wider would put the flat pass's walls in the loop's path at grade.
const HALF_WIDTH: f32 = 24.0;
const WALL_HEIGHT: f32 = 12.0;
/// Lemniscate scale: the half-width of the whole figure.
const SCALE: f32 = 1500.0;
const SPACING: f32 = 36.0;
const LOOP_RADIUS: f32 = 170.0;
/// Forward drift per radian of loop, so the track overhangs itself.
const LOOP_DRIFT: f32 = 80.0;
/// Sideways drift of the entry and exit strips from the loop's axis.
const LOOP_SIDE: f32 = 60.0;
/// Arc length on either side of the crossing that the loop and its lead-in replace.
const WINDOW: f32 = 920.0;

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add_scaled(a: V3, d: V3, s: f32) -> V3 {
    [a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: V3) -> V3 {
    let l = dot(v, v).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The share of a ramp that curves over its crest; the rest curves into the loop.
const CREST: f32 = 0.8;

/// A ramp's drop, 0 to 1 over `t` in 0..1, level at both ends: a long gentle crest, so a
/// craft at speed stays on the ground over it, then a short steep bottom, where the
/// curve presses a craft into the floor instead of lifting it off.
fn ramp(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= CREST {
        t * t / CREST
    } else {
        1.0 - (1.0 - t) * (1.0 - t) / (1.0 - CREST)
    }
}

/// One centre-line sample: where, and whether it lies on the loop.
struct Sample {
    pos: V3,
    on_loop: bool,
}

/// The lemniscate sampled densely, with the arc length at each sample.
fn lemniscate() -> (Vec<V3>, Vec<f32>) {
    let steps = 20_000;
    let mut pts = Vec::with_capacity(steps);
    let mut arc = Vec::with_capacity(steps);
    let mut run = 0.0;
    for i in 0..steps {
        let t = std::f32::consts::TAU * i as f32 / steps as f32;
        let (s, c) = (t.sin(), t.cos());
        let k = 1.0 + s * s;
        let p = [SCALE * c / k, 0.0, SCALE * s * c / k];
        if let Some(prev) = pts.last() {
            let d = sub(p, *prev);
            run += dot(d, d).sqrt();
        }
        pts.push(p);
        arc.push(run);
    }
    (pts, arc)
}

fn centre_line() -> Vec<Sample> {
    let (dense, arc) = lemniscate();
    let n = dense.len();
    let total = arc[n - 1] + {
        let d = sub(dense[0], dense[n - 1]);
        dot(d, d).sqrt()
    };
    // The second pass through the origin, t = 3 pi / 2.
    let crossing = n * 3 / 4;
    let at = |s: f32| -> V3 {
        let s = s.rem_euclid(total);
        let i = arc.partition_point(|a| *a <= s).clamp(1, n - 1);
        let (a, b) = (arc[i - 1], arc[i]);
        let f = if b > a { (s - a) / (b - a) } else { 0.0 };
        add_scaled(dense[i - 1], sub(dense[i], dense[i - 1]), f)
    };
    let centre = at(arc[crossing]);
    let ahead = at(arc[crossing] + 20.0);
    let behind = at(arc[crossing] - 20.0);
    let d = unit(sub(ahead, behind));
    let side = unit(cross(d, [0.0, 1.0, 0.0]));

    let loop_len = std::f32::consts::TAU;
    let half_run = LOOP_DRIFT * std::f32::consts::PI;
    let mut samples = Vec::new();

    // Outside the window: the lemniscate itself.
    let s0 = arc[crossing];
    let outside = total - 2.0 * WINDOW;
    let n_out = (outside / SPACING).ceil() as usize;
    // Walk the start of the window round to its end.
    for k in 0..n_out {
        let s = s0 + WINDOW + outside * k as f32 / n_out as f32;
        samples.push(Sample {
            pos: at(s),
            on_loop: false,
        });
    }
    // Lead-in, the loop, lead-out, laid along the crossing's own heading.
    let lead = WINDOW - half_run;
    let lead_steps = (lead / SPACING).ceil() as usize;
    let from_centre = |x: f32, y: f32, off: f32| -> V3 {
        let mut p = add_scaled(centre, d, x);
        p[1] += y;
        add_scaled(p, side, off)
    };
    // The lead-in leaves the lemniscate's own sample so there is no step.
    for k in 0..lead_steps {
        let f = k as f32 / lead_steps as f32;
        let base = at(s0 - WINDOW + lead * f);
        let off = -LOOP_SIDE * smooth(f);
        let mut pos = add_scaled(base, side, off);
        pos[1] -= LOOP_RADIUS * ramp(f);
        samples.push(Sample {
            pos,
            on_loop: false,
        });
    }
    let loop_steps = ((loop_len * LOOP_RADIUS + half_run * 2.0) / SPACING).ceil() as usize;
    for k in 0..loop_steps {
        let phi = loop_len * k as f32 / loop_steps as f32;
        let x = LOOP_RADIUS * phi.sin() + LOOP_DRIFT * phi - half_run;
        let y = -LOOP_RADIUS * phi.cos();
        let off = -LOOP_SIDE + 2.0 * LOOP_SIDE * smooth(phi / loop_len);
        samples.push(Sample {
            pos: from_centre(x, y, off),
            on_loop: true,
        });
    }
    for k in 0..lead_steps {
        let f = k as f32 / lead_steps as f32;
        let base = at(s0 + half_run + lead * f);
        let off = LOOP_SIDE * (1.0 - smooth(f));
        let mut pos = add_scaled(base, side, off);
        pos[1] -= LOOP_RADIUS * ramp(1.0 - f);
        samples.push(Sample {
            pos,
            on_loop: false,
        });
    }
    samples
}

/// The figure-eight track.
#[must_use]
pub fn track() -> Track {
    let ring = centre_line();
    let n = ring.len();
    let pos: Vec<V3> = ring.iter().map(|s| s.pos).collect();
    let forward: Vec<V3> = (0..n)
        .map(|i| unit(sub(pos[(i + 1) % n], pos[(i + n - 1) % n])))
        .collect();

    // The loop's lateral axis is the crossing's side vector; elsewhere the
    // right-hand vector comes from the ground-plane heading.
    let loop_axis = {
        let first = ring.iter().position(|s| s.on_loop).unwrap_or(0);
        let f = forward[first];
        unit(cross(f, [0.0, 1.0, 0.0]))
    };
    let right: Vec<V3> = (0..n)
        .map(|i| {
            let f = forward[i];
            let axis = if ring[i].on_loop {
                loop_axis
            } else {
                cross(f, [0.0, 1.0, 0.0])
            };
            let r = sub(
                axis,
                [
                    f[0] * dot(axis, f),
                    f[1] * dot(axis, f),
                    f[2] * dot(axis, f),
                ],
            );
            unit(r)
        })
        .collect();
    let up: Vec<V3> = (0..n).map(|i| unit(cross(right[i], forward[i]))).collect();

    let gaps: Vec<f32> = (0..n)
        .map(|i| {
            let d = sub(pos[(i + 1) % n], pos[i]);
            dot(d, d).sqrt()
        })
        .collect();
    let total: f32 = gaps.iter().sum();
    let mut run = 0.0;
    let points: Vec<SplinePoint> = (0..n)
        .map(|i| {
            let progress = run / total;
            run += gaps[i];
            SplinePoint {
                pos: pos[i],
                tangent: forward[i],
                down: [-up[i][0], -up[i][1], -up[i][2]],
                lateral: right[i],
                progress,
                half_width_left: HALF_WIDTH,
                half_width_right: HALF_WIDTH,
                ai_bound_left: -HALF_WIDTH * 0.6,
                ai_bound_right: HALF_WIDTH * 0.6,
                racing_line: 0.0,
                section_id: 0xff,
                flags: 0,
                light_scale: [255; 4],
                unk_0x5c: None,
                unk_0x5d: None,
                unk_0x66: None,
                cage: [0; 8],
            }
        })
        .collect();
    let max_spacing = gaps.iter().copied().fold(0.0f32, f32::max);

    let edge = |i: usize, side: f32, lift: f32| {
        add_scaled(add_scaled(pos[i], right[i], side * HALF_WIDTH), up[i], lift)
    };
    let (mut floor, mut mag, mut walls) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let j = (i + 1) % n;
        let quad = [
            edge(i, -1.0, 0.0),
            edge(i, 1.0, 0.0),
            edge(j, -1.0, 0.0),
            edge(j, 1.0, 0.0),
        ];
        if ring[i].on_loop || ring[j].on_loop {
            mag.push(quad);
        } else {
            floor.push(quad);
        }
        walls.push([
            edge(i, -1.0, 0.0),
            edge(j, -1.0, 0.0),
            edge(i, -1.0, WALL_HEIGHT),
            edge(j, -1.0, WALL_HEIGHT),
        ]);
        walls.push([
            edge(j, 1.0, 0.0),
            edge(i, 1.0, 0.0),
            edge(j, 1.0, WALL_HEIGHT),
            edge(i, 1.0, WALL_HEIGHT),
        ]);
    }
    let mesh = |quads: Vec<[V3; 4]>| {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for q in quads {
            let k = vertices.len() as u16;
            vertices.extend(q);
            triangles.push([k, k + 1, k + 2]);
            triangles.push([k + 1, k + 3, k + 2]);
        }
        CollisionMesh {
            vertex_scalars: vec![1.0; vertices.len()],
            vertices,
            triangles,
            chunks: Vec::new(),
        }
    };
    // A mesh holds u16 indices: split a node's quads into meshes of at most 16 000.
    let node = |kind, name: &str, index, quads: Vec<[V3; 4]>| CollisionNode {
        kind,
        node_index: index,
        name: Some(name.to_string()),
        geometry: CollisionGeometry {
            version: HEADER_WORD,
            meshes: quads.chunks(15_000).map(|c| mesh(c.to_vec())).collect(),
        },
    };
    let nodes = vec![
        node(SurfaceKind::Floor, "infinity floor", 0, floor),
        node(SurfaceKind::MagFloor, "infinity loop", 1, mag),
        node(SurfaceKind::Wall, "infinity wall", 2, walls),
    ];

    // Start a little before the far end of the right lobe, heading along it.
    let start_at = (0..n)
        .filter(|i| !ring[*i].on_loop)
        .max_by(|a, b| pos[*a][0].total_cmp(&pos[*b][0]))
        .unwrap_or(0);
    let f = unit([forward[start_at][0], 0.0, forward[start_at][2]]);
    Track {
        id: "infinity".to_string(),
        title: "Infinity".to_string(),
        host: None,
        titles: Vec::new(),
        ai: AiTrack {
            version: SHORT_POINT_VERSION,
            paths: vec![Path {
                points,
                max_spacing,
                entry: Some(0),
                exit: Some(0),
            }],
            junctions: vec![Junction {
                prev: [Some(0), None],
                next: [Some(0), None],
            }],
        },
        start: StartPosition {
            // Half a grid column right of the centre line, so the two columns straddle it.
            position: add_scaled(pos[start_at], cross(f, [0.0, 1.0, 0.0]), 10.0),
            left: cross([0.0, 1.0, 0.0], f),
            up: [0.0, 1.0, 0.0],
            forward: f,
        },
        nodes,
        speedup_pads: Vec::new(),
        weapon_pads: Vec::new(),
        props: crate::props::Props::new(),
        channels: Vec::new(),
        speedup_pad_props: Vec::new(),
        weapon_pad_props: Vec::new(),
        path_props: Vec::new(),
        triggers: Vec::new(),
        art: None,
        loading: None,
        notes: vec![
            "authored by this project: a figure-eight with a vertical loop at its crossing"
                .to_string(),
        ],
    }
}

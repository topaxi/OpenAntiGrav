//! Measures where a track file's road has no floor (a gap a craft jumps), and its speed pads,
//! along each spline path.
//!
//! `cargo run -p oag-trackfile --example track_gaps -- <manifest.track.toml>`
//!
//! A point has floor when a ray from 20 above it along its own down meets a `Floor` or
//! `MagFloor` collision triangle within 40. Per gap: its length along the path, the drop
//! from take-off to landing, the path's pitch at both lips, and the highest point of the
//! path over the gap against the straight line between the lips. Per path: its length and
//! every speed pad's distance along it with its box size. Road widths are printed beside
//! each so the numbers read as proportions (`docs/formats/track-file.md`,
//! "Measuring a track's gaps and pads").

use std::error::Error;

use oag_vex::collision::SurfaceKind;

type V = [f32; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}

/// Distance along `dir` from `from` to the triangle, if the ray meets it within `max`.
fn ray_triangle(from: V, dir: V, t: [V; 3], max: f32) -> Option<f32> {
    let e1 = sub(t[1], t[0]);
    let e2 = sub(t[2], t[0]);
    let p = cross(dir, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = sub(from, t[0]);
    let u = dot(s, p) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(dir, q) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let d = dot(e2, q) / det;
    (0.0..=max).contains(&d).then_some(d)
}

/// How many points of the neighbouring paths are walked on either side.
const PAD_POINTS: usize = 60;
/// How many points either side of a gap its profile prints.
const PROFILE: usize = 15;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let manifest = args
        .first()
        .ok_or("usage: track_gaps <manifest.track.toml>")?;
    let mut track = oag_trackfile::read(std::path::Path::new(manifest))?.track;
    track.stand_still();
    let floor: Vec<[V; 3]> = track
        .nodes
        .iter()
        .filter(|n| matches!(n.kind, SurfaceKind::Floor | SurfaceKind::MagFloor))
        .flat_map(|n| &n.geometry.meshes)
        .flat_map(|m| {
            m.triangles.iter().map(|t| {
                [
                    m.vertices[usize::from(t[0])],
                    m.vertices[usize::from(t[1])],
                    m.vertices[usize::from(t[2])],
                ]
            })
        })
        .collect();
    let paths = &track.ai.paths;
    let junctions = &track.ai.junctions;
    for (p, path) in paths.iter().enumerate() {
        // The road a craft flies through this path: the tail of the path that feeds its entry
        // junction, the path itself, then the head of the one its exit junction leads to. A
        // path's last point does not join its own first unless the junction makes it a ring.
        let feeder = path.entry.and_then(|j| junctions.get(j)?.prev[0]);
        let follower = path.exit.and_then(|j| junctions.get(j)?.next[0]);
        let lead = feeder.map_or(0, |f| paths[f].points.len().min(PAD_POINTS));
        let trail = follower.map_or(0, |f| paths[f].points.len().min(PAD_POINTS));
        let mut road: Vec<&oag_vex::track::SplinePoint> = Vec::new();
        if let Some(f) = feeder {
            let pts = &paths[f].points;
            road.extend(&pts[pts.len() - lead..]);
        }
        road.extend(&path.points);
        if let Some(f) = follower {
            road.extend(&paths[f].points[..trail]);
        }
        let own = lead..lead + path.points.len();
        let mut arc = vec![0.0f32; road.len()];
        for k in 1..road.len() {
            arc[k] = arc[k - 1] + len(sub(road[k].pos, road[k - 1].pos));
        }
        let width = |k: usize| road[k].half_width_left + road[k].half_width_right;
        let mean_width = own.clone().map(width).sum::<f32>() / path.points.len() as f32;
        println!(
            "path {p}: {} points, length {:.0} from its first point to its last, \
             mean road width {mean_width:.1}, fed by path {feeder:?}, leads to path {follower:?}",
            path.points.len(),
            arc[own.end - 1] - arc[own.start],
        );
        let has_floor: Vec<bool> = road
            .iter()
            .map(|s| {
                let from = sub(s.pos, s.down.map(|c| c * 20.0));
                floor
                    .iter()
                    .any(|t| ray_triangle(from, s.down, *t, 40.0).is_some())
            })
            .collect();
        let pitch = |k: usize| {
            let t = road[k].tangent;
            t[1].atan2((t[0] * t[0] + t[2] * t[2]).sqrt()).to_degrees()
        };
        let mut k = own.start;
        while k < own.end {
            if has_floor[k] || k == 0 {
                k += 1;
                continue;
            }
            let mut j = k;
            while j < road.len() && !has_floor[j] {
                j += 1;
            }
            let lip = k - 1;
            let land = j.min(road.len() - 1);
            let span = arc[land] - arc[lip];
            let (a, b) = (road[lip].pos, road[land].pos);
            let crest = (k..j)
                .map(|m| {
                    let f = (arc[m] - arc[lip]) / span;
                    road[m].pos[1] - (a[1] + (b[1] - a[1]) * f)
                })
                .fold(f32::NEG_INFINITY, f32::max);
            println!(
                "  gap after point {} at {:.0} along: {span:.1} long ({:.2} road widths), \
                 drop {:.1}, pitch at take-off {:.1} deg, at landing {:.1} deg, \
                 path's crest {crest:.1} above the lips' line, road width {:.1} / {:.1}",
                lip - lead,
                arc[lip] - arc[own.start],
                span / width(lip),
                a[1] - b[1],
                pitch(lip),
                pitch(land),
                width(lip),
                width(land),
            );
            println!(
                "    point   along  height  pitch  floor   (negative points: the feeding path)"
            );
            for q in lip.saturating_sub(PROFILE)..(land + PROFILE).min(road.len()) {
                println!(
                    "    {:5} {:7.1} {:7.1} {:6.1}  {}",
                    q as isize - lead as isize,
                    arc[q] - arc[lip],
                    road[q].pos[1],
                    pitch(q),
                    if has_floor[q] { "yes" } else { "no" },
                );
            }
            k = j;
        }
        for (i, pad) in track.speedup_pads.iter().enumerate() {
            let c = pad.centre();
            let Some((near, d)) = own
                .clone()
                .map(|k| (k, len(sub(road[k].pos, c))))
                .min_by(|x, y| x.1.total_cmp(&y.1))
            else {
                continue;
            };
            if d > width(near) {
                continue;
            }
            let size = [
                pad.max[0] - pad.min[0],
                pad.max[1] - pad.min[1],
                pad.max[2] - pad.min[2],
            ];
            let lateral = dot(sub(c, road[near].pos), road[near].lateral);
            println!(
                "  speed pad {i} at {:.0} along, {lateral:.1} across, \
                 box {:.1} x {:.1} x {:.1} (local x, y, z), road width {:.1}",
                arc[near] - arc[own.start],
                size[0],
                size[1],
                size[2],
                width(near),
            );
        }
    }
    Ok(())
}

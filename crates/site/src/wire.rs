//! The lines the site draws: every edge of the track's collision triangles once, and each
//! craft's wire mesh ([`crate::craft`]).

use std::collections::HashSet;

use oag_core::math::Vec3;

use crate::Pose;

/// One line segment, both ends in world space: the per-instance vertex the line pass reads.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Segment {
    pub a: [f32; 3],
    pub b: [f32; 3],
}

/// Every edge of every collision triangle on `track`, each drawn once.
#[must_use]
pub fn track(track: &oag_trackfile::Track) -> Vec<Segment> {
    lines(track, None)
}

/// The lines that make [`track`] a finer grid for a camera close to it: in each triangle,
/// lines parallel to its two shorter sides about `cell` apart, so the surface reads as quads
/// with the collision mesh's own diagonals, the same on a wide straight and a tightly
/// sampled loop. The triangles' own edges are not among them.
#[must_use]
pub fn grid(track: &oag_trackfile::Track, cell: f32) -> Vec<Segment> {
    lines(track, Some(cell))
}

fn lines(track: &oag_trackfile::Track, cell: Option<f32>) -> Vec<Segment> {
    let key = |p: Vec3| p.to_array().map(|c| (c * 8.0).round() as i32);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut edge = |a: Vec3, b: Vec3| {
        let (ka, kb) = (key(a), key(b));
        if seen.insert(if ka <= kb { (ka, kb) } else { (kb, ka) }) {
            out.push(Segment {
                a: a.to_array(),
                b: b.to_array(),
            });
        }
    };
    for node in &track.nodes {
        for mesh in &node.geometry.meshes {
            for t in &mesh.triangles {
                let v = t.map(|i| Vec3::from(mesh.vertices[usize::from(i)]));
                let Some(cell) = cell else {
                    for k in 0..3 {
                        edge(v[k], v[(k + 1) % 3]);
                    }
                    continue;
                };
                // The longest side is the quad's diagonal: no lines parallel to it.
                let length = |k: usize| (v[(k + 1) % 3] - v[k]).length();
                let longest = (0..3)
                    .max_by(|&i, &j| length(i).total_cmp(&length(j)))
                    .unwrap_or(0);
                let area2 = (v[1] - v[0]).cross(v[2] - v[0]).length();
                for k in (0..3).filter(|&k| k != longest) {
                    let (p, q, o) = (v[k], v[(k + 1) % 3], v[(k + 2) % 3]);
                    let n = (area2 / length(k).max(1e-6) / cell).round().max(1.0) as u32;
                    for step in 1..n {
                        let f = step as f32 / n as f32;
                        edge(p + (o - p) * f, q + (o - q) * f);
                    }
                }
            }
        }
    }
    out
}

/// A craft's wire mesh at `pose`, in units of `scale`.
pub fn craft(pose: &Pose, design: crate::craft::Design, scale: f32, out: &mut Vec<Segment>) {
    let mesh = design.mesh();
    let at = |p: [f32; 3]| -> [f32; 3] {
        (pose.position + (pose.forward * p[0] + pose.right * p[1] + pose.up * p[2]) * scale)
            .to_array()
    };
    for &(a, b) in &mesh.edges {
        out.push(Segment {
            a: at(mesh.points[usize::from(a)]),
            b: at(mesh.points[usize::from(b)]),
        });
    }
}

/// The centre of `poses`, and how far the farthest craft is from it.
#[must_use]
pub fn spread(poses: &[Pose]) -> (Vec3, f32) {
    if poses.is_empty() {
        return (Vec3::ZERO, 0.0);
    }
    let centre = poses.iter().map(|p| p.position).sum::<Vec3>() / poses.len() as f32;
    let reach = poses
        .iter()
        .map(|p| (p.position - centre).length())
        .fold(0.0, f32::max);
    (centre, reach)
}

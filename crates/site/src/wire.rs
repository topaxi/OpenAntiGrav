//! The lines the site draws: every edge of the track's collision triangles once, and a
//! wedge per craft.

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

/// Every edge of every collision triangle on `track`, each drawn once, with each triangle
/// cut `divisions` times along each side first: 1 draws the collision mesh as it is, more
/// draws a finer grid on the same surface for a camera close to it.
#[must_use]
pub fn track(track: &oag_trackfile::Track, divisions: u16) -> Vec<Segment> {
    let n = f32::from(divisions.max(1));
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
                let [a, b, c] = t.map(|i| Vec3::from(mesh.vertices[usize::from(i)]));
                let at = |i: u16, j: u16| {
                    a + (b - a) * (f32::from(i) / n) + (c - a) * (f32::from(j) / n)
                };
                let d = divisions.max(1);
                for i in 0..d {
                    for j in 0..d - i {
                        let (p, q, r) = (at(i, j), at(i + 1, j), at(i, j + 1));
                        edge(p, q);
                        edge(q, r);
                        edge(r, p);
                    }
                }
            }
        }
    }
    out
}

/// A craft as a wedge: nose, two rear corners, a fin top and a tail, in units of `scale`.
pub fn craft(pose: &Pose, scale: f32, out: &mut Vec<Segment>) {
    let at = |f: f32, r: f32, u: f32| -> [f32; 3] {
        (pose.position + (pose.forward * f + pose.right * r + pose.up * u) * scale).to_array()
    };
    let nose = at(4.0, 0.0, 0.0);
    let left = at(-2.5, -2.2, 0.0);
    let right = at(-2.5, 2.2, 0.0);
    let fin = at(-1.5, 0.0, 1.3);
    let tail = at(-3.0, 0.0, 0.0);
    for (a, b) in [
        (nose, left),
        (nose, right),
        (left, tail),
        (right, tail),
        (nose, fin),
        (left, fin),
        (right, fin),
        (tail, fin),
    ] {
        out.push(Segment { a, b });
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

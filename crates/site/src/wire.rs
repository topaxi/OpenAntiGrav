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

/// Every edge of every collision triangle on `track`, each drawn once.
#[must_use]
pub fn track(track: &oag_trackfile::Track) -> Vec<Segment> {
    let key = |p: [f32; 3]| p.map(|c| (c * 8.0).round() as i32);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for node in &track.nodes {
        for mesh in &node.geometry.meshes {
            for t in &mesh.triangles {
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    let a = mesh.vertices[usize::from(t[i])];
                    let b = mesh.vertices[usize::from(t[j])];
                    let (ka, kb) = (key(a), key(b));
                    let edge = if ka <= kb { (ka, kb) } else { (kb, ka) };
                    if seen.insert(edge) {
                        out.push(Segment { a, b });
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

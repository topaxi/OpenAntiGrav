//! An own circuit's outline ribbon, built from its spline in the look of a disc circuit's
//! (`docs/architecture/menus.md`, "Own circuits in Pulse's Track Creation").

use oag_mesh::mesh::{GpuVertex, Model};
use oag_vex::track::AiTrack;

/// The `u` range the disc ribbon's texture runs over once round its loop, measured off
/// Pulse's `01_Track` outline: `0.86..3.78`.
const U_PER_LAP: f32 = 2.9;

/// The ribbon of `track` drawn the way `disc`'s outline mesh is: its textures, batches, width
/// and height, fitted over the box `disc` covers so the disc screen's own camera frames it.
/// Every path is drawn, a fork's two arms with the joins between them.
///
/// `None` when the disc mesh has no usable ribbon or the spline has no two points.
pub(crate) fn build(disc: &Model, track: &AiTrack) -> Option<Model> {
    let template = *disc.vertices.first()?;
    let width = ribbon_width(&disc.vertices)?;
    let lines = polylines(track);
    let (from, to) = (bounds(lines.iter().flatten().copied())?, {
        bounds(disc.vertices.iter().map(|v| v.position))?
    });
    let span = |b: &([f32; 3], [f32; 3])| (b.1[0] - b.0[0]).max(b.1[2] - b.0[2]);
    let scale = span(&to) / span(&from).max(1.0);
    let centre = |b: &([f32; 3], [f32; 3])| [0, 1, 2].map(|i| (b.0[i] + b.1[i]) * 0.5);
    let (a, b) = (centre(&from), centre(&to));
    let place = |p: [f32; 3]| [0, 1, 2].map(|i| (p[i] - a[i]) * scale + b[i]);

    let total: f32 = lines.iter().map(|line| length(line)).sum::<f32>() * scale;
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    let mut run = 0.0;
    for line in &lines {
        let placed: Vec<[f32; 3]> = line.iter().map(|&p| place(p)).collect();
        let first = vertices.len() as u32;
        for (i, &at) in placed.iter().enumerate() {
            let ahead = placed.get(i + 1).copied().unwrap_or(at);
            let behind = i.checked_sub(1).map_or(at, |j| placed[j]);
            let (dx, dz) = (ahead[0] - behind[0], ahead[2] - behind[2]);
            let len = (dx * dx + dz * dz).sqrt().max(1e-3);
            let (nx, nz) = (-dz / len * width * 0.5, dx / len * width * 0.5);
            if i > 0 {
                let was = placed[i - 1];
                run += ((at[0] - was[0]).powi(2) + (at[2] - was[2]).powi(2)).sqrt();
            }
            let u = run / total.max(1.0) * U_PER_LAP;
            for (side, v) in [(1.0, 1.0 / 32.0), (-1.0, 31.0 / 32.0)] {
                vertices.push(GpuVertex {
                    position: [at[0] + nx * side, at[1], at[2] + nz * side],
                    normal: [0.0, 1.0, 0.0],
                    texcoord: [u, v],
                    ..template
                });
            }
        }
        for i in 0..placed.len().saturating_sub(1) as u32 {
            let q = first + i * 2;
            indices.extend([q, q + 1, q + 2, q + 2, q + 1, q + 3]);
        }
    }
    if indices.is_empty() {
        return None;
    }
    Some(redrawn(disc, vertices, indices))
}

/// `disc` with its geometry replaced: each of its batches draws the whole of `indices`.
fn redrawn(disc: &Model, vertices: Vec<GpuVertex>, indices: Vec<u32>) -> Model {
    let mut model = disc.clone();
    let count = indices.len() as u32;
    let mut all = Vec::new();
    let mut offset = 0;
    for list in [
        &mut model.draws,
        &mut model.alpha_tested_draws,
        &mut model.transparent_draws,
    ] {
        for draw in list.iter_mut() {
            draw.range = offset..offset + count;
            draw.look.vertices = 0..vertices.len() as u32;
            all.extend_from_slice(&indices);
            offset += count;
        }
    }
    model.vertices = vertices;
    model.indices = all;
    model
}

/// The median distance between the two edges of `vertices`, a ribbon whose edges carry one `u`
/// and a `v` near 0 and near 1.
fn ribbon_width(vertices: &[GpuVertex]) -> Option<f32> {
    let mut widths: Vec<f32> = vertices
        .iter()
        .filter(|a| a.texcoord[1] < 0.5)
        .filter_map(|a| {
            vertices
                .iter()
                .filter(|b| b.texcoord[1] > 0.5 && (b.texcoord[0] - a.texcoord[0]).abs() < 1e-3)
                .map(|b| {
                    let (dx, dz) = (b.position[0] - a.position[0], b.position[2] - a.position[2]);
                    (dx * dx + dz * dz).sqrt()
                })
                .reduce(f32::min)
        })
        .collect();
    widths.sort_by(f32::total_cmp);
    widths.get(widths.len() / 2).copied()
}

/// One line per path, closed where the path has no junction, and one per join a junction makes.
fn polylines(track: &AiTrack) -> Vec<Vec<[f32; 3]>> {
    let ends = |i: usize| {
        let path = track.paths.get(i)?;
        Some((path.points.first()?.pos, path.points.last()?.pos))
    };
    let mut lines: Vec<Vec<[f32; 3]>> = track
        .paths
        .iter()
        .map(|path| {
            let mut line: Vec<[f32; 3]> = path.points.iter().map(|p| p.pos).collect();
            if path.entry.is_none() && path.exit.is_none() {
                line.extend(line.first().copied());
            }
            line
        })
        .collect();
    for junction in &track.junctions {
        for from in junction.prev.iter().flatten().filter_map(|&i| ends(i)) {
            for to in junction.next.iter().flatten().filter_map(|&i| ends(i)) {
                lines.push(vec![from.1, to.0]);
            }
        }
    }
    lines.retain(|line| line.len() > 1);
    lines
}

fn length(line: &[[f32; 3]]) -> f32 {
    line.windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][2] - w[0][2]).powi(2)).sqrt())
        .sum()
}

fn bounds(points: impl Iterator<Item = [f32; 3]>) -> Option<([f32; 3], [f32; 3])> {
    points.fold(None, |acc, p| {
        let (lo, hi) = acc.unwrap_or((p, p));
        Some((
            [0, 1, 2].map(|i| lo[i].min(p[i])),
            [0, 1, 2].map(|i| hi[i].max(p[i])),
        ))
    })
}

#[cfg(test)]
mod tests;

//! What a picture's quads cost the rasteriser, and which to leave out when that is more than a
//! machine can fill.
//!
//! A console's chip pays for every pixel a blended quad covers, overdraw included, so a view
//! full of large fire costs time the quad count does not show. The budget is in screens of
//! cover; what is dropped first is what shows least.

use oag_core::math::Vec3;
use oag_mesh::mesh::GpuVertex;

use super::ViewCone;

/// The grid the overlap is kept on, cells across and down.
const GRID: [usize; 2] = [8, 5];

/// The strength a cell holds, in quads at full alpha, past which one more quad over all of it
/// changes little: an additive stack is white there and an opaque one hides it.
const SATURATED: f32 = 6.0;

/// What one quad costs and what it adds.
#[derive(Debug, Clone, Copy)]
struct Cover {
    list: usize,
    at: usize,
    /// Screens, the quad held to the screen.
    area: f32,
    strength: f32,
    depth: f32,
    /// The grid cells it reaches, `[from, to)` across and down.
    cells: [[usize; 2]; 2],
}

impl ViewCone {
    /// The screens a quad's six vertices cover, its corners held to the screen.
    #[must_use]
    pub fn screens(&self, quad: &[GpuVertex]) -> f32 {
        cover(self, quad).area
    }

    /// Drops quads from `lists` (six vertices each) until the screens they cover are within
    /// `budget`, the faintest and farthest first, and a quad over cells already full whatever
    /// the budget says. The quads that stay keep their order. Returns how many went.
    pub fn keep_within(&self, lists: &mut [&mut Vec<GpuVertex>], budget: f32) -> usize {
        let mut quads = Vec::new();
        for (list, vertices) in lists.iter().enumerate() {
            for (at, quad) in vertices.as_chunks::<6>().0.iter().enumerate() {
                quads.push(Cover {
                    list,
                    at,
                    ..cover(self, quad)
                });
            }
        }
        if quads.iter().map(|q| q.area).sum::<f32>() <= budget {
            return 0;
        }
        quads.sort_unstable_by(|a, b| {
            b.strength
                .total_cmp(&a.strength)
                .then(a.depth.total_cmp(&b.depth))
                .then((a.list, a.at).cmp(&(b.list, b.at)))
        });
        let mut held = [[0.0f32; GRID[0]]; GRID[1]];
        let mut spent = 0.0;
        let mut dropped: Vec<Vec<usize>> = lists.iter().map(|_| Vec::new()).collect();
        for quad in &quads {
            let [across, down] = quad.cells;
            let full = held[down[0]..down[1]]
                .iter()
                .all(|row| row[across[0]..across[1]].iter().all(|&c| c >= SATURATED));
            if full || spent + quad.area > budget {
                dropped[quad.list].push(quad.at);
                continue;
            }
            spent += quad.area;
            for row in &mut held[down[0]..down[1]] {
                for cell in &mut row[across[0]..across[1]] {
                    *cell += quad.strength;
                }
            }
        }
        let count = dropped.iter().map(Vec::len).sum();
        for (vertices, gone) in lists.iter_mut().zip(&mut dropped) {
            gone.sort_unstable();
            drop_quads(vertices, gone);
        }
        count
    }
}

/// Removes the quads at `gone` (ascending) from `vertices`, keeping the rest in order.
fn drop_quads(vertices: &mut Vec<GpuVertex>, gone: &[usize]) {
    let mut gone = gone.iter().peekable();
    let mut kept = 0;
    for quad in 0..vertices.len() / 6 {
        if gone.next_if_eq(&&quad).is_some() {
            continue;
        }
        vertices.copy_within(quad * 6..quad * 6 + 6, kept * 6);
        kept += 1;
    }
    vertices.truncate(kept * 6);
}

fn cover(view: &ViewCone, quad: &[GpuVertex]) -> Cover {
    let mut low = [1.0f32; 2];
    let mut high = [-1.0f32; 2];
    let mut depth = 0.0;
    let mut at = |vertex: &GpuVertex| {
        let from = Vec3::from(vertex.position) - view.eye;
        let along = from.dot(view.forward);
        depth += along;
        let along = along.max(0.1);
        let point = [
            (from.dot(view.right) / (along * view.tan[0])).clamp(-1.0, 1.0),
            (from.dot(view.up) / (along * view.tan[1])).clamp(-1.0, 1.0),
        ];
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
        point
    };
    let area = quad
        .as_chunks::<3>()
        .0
        .iter()
        .map(|corners| {
            let [a, b, c] = corners.each_ref().map(&mut at);
            0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs()
        })
        .sum::<f32>()
        / 4.0;
    let cells = std::array::from_fn(|axis| {
        let cell = |v: f32| ((v + 1.0) * 0.5 * GRID[axis] as f32) as usize;
        let from = cell(low[axis]).min(GRID[axis] - 1);
        [from, (cell(high[axis]) + 1).clamp(from + 1, GRID[axis])]
    });
    let strength = quad.iter().map(|v| v.colour[3]).fold(0.0, f32::max);
    Cover {
        list: 0,
        at: 0,
        area,
        strength,
        depth: depth / quad.len().max(1) as f32,
        cells,
    }
}

#[cfg(test)]
mod tests;

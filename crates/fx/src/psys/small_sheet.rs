//! A small square sheet cut from a [`Library`]'s, for a renderer that cannot bind a sheet
//! [`SHEET_SIZE`] texels wide: each sprite a loaded effect draws with, copied once and packed, and
//! the move of a quad's texture coordinates from the one to the other.

use oag_mesh::mesh::GpuVertex;

use super::Library;
use super::sprite::{SHEET_SIZE, packing};

/// One sprite: where it lies on the library's sheet, `[x, y, width, height]`, and its corner here.
#[derive(Debug, Clone, Copy)]
struct Cell {
    from: [u32; 4],
    to: [u32; 2],
}

/// The sprites' places on the small sheet; the texels go to the caller, who uploads them.
#[derive(Debug, Clone)]
pub struct SmallSheet {
    side: u32,
    cells: Vec<Cell>,
}

impl SmallSheet {
    /// Cuts every sprite `library`'s effects draw with onto a sheet `side` texels square, and
    /// returns it with its texels, RGBA8888. `None` when the library has no sheet or the sprites
    /// do not fit.
    #[must_use]
    pub fn cut(library: &Library, side: u32) -> Option<(Self, Vec<u8>)> {
        let pixels = library.sheet().pixels()?;
        let size = SHEET_SIZE as f32;
        let mut wanted: Vec<[u32; 4]> = library
            .names()
            .filter_map(|name| library.get(name))
            .flat_map(|effect| effect.emitters.iter().filter_map(|spec| spec.sheet_rect))
            .map(|[u0, v0, u1, v1]| {
                let [x, y, right, bottom] = [u0, v0, u1, v1].map(|edge| (edge * size) as u32);
                [x, y, right - x, bottom - y]
            })
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        // Tallest first leaves the fewest holes.
        wanted.sort_by_key(|&[_, _, w, h]| std::cmp::Reverse((h, w)));
        let mut free = packing::Free::square(side);
        let mut texels = vec![0_u8; (side * side * 4) as usize];
        let mut cells = Vec::with_capacity(wanted.len());
        let row = SHEET_SIZE as usize * 4;
        for from in wanted {
            let [x, y, w, h] = from;
            let (at_x, at_y) = free.take(w, h)?;
            for line in 0..h {
                let source = (y + line) as usize * row + x as usize * 4;
                let target = ((at_y + line) * side + at_x) as usize * 4;
                let width = w as usize * 4;
                if let Some(run) = pixels.get(source..source + width) {
                    texels[target..target + width].copy_from_slice(run);
                }
            }
            cells.push(Cell {
                from,
                to: [at_x, at_y],
            });
        }
        Some((Self { side, cells }, texels))
    }

    /// The sheet's sides in texels.
    #[must_use]
    pub fn side(&self) -> u32 {
        self.side
    }

    /// Moves one quad's texture coordinates, which are on the library's sheet, onto this one.
    /// `false`, and nothing moved, where the quad samples no sprite that was cut.
    pub fn move_quad(&self, quad: &mut [GpuVertex]) -> bool {
        let size = SHEET_SIZE as f32;
        let mut middle = [0.0_f32; 2];
        for vertex in quad.iter() {
            for (sum, coordinate) in middle.iter_mut().zip(vertex.texcoord) {
                *sum += coordinate;
            }
        }
        let [u, v] = middle.map(|sum| sum * size / quad.len() as f32);
        let Some(cell) = self.cells.iter().find(|cell| {
            let [x, y, w, h] = cell.from;
            u >= x as f32 && u < (x + w) as f32 && v >= y as f32 && v < (y + h) as f32
        }) else {
            return false;
        };
        let [x, y, ..] = cell.from;
        let shift = [cell.to[0] as f32 - x as f32, cell.to[1] as f32 - y as f32];
        let side = self.side as f32;
        for vertex in quad {
            for (coordinate, by) in vertex.texcoord.iter_mut().zip(shift) {
                *coordinate = (*coordinate * size + by) / side;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;

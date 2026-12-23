//! [`Quad`]s as plain triangles, for a renderer without instancing: the vertex stage of
//! `oag-game`'s `ui.wesl`, on the processor.
//!
//! What the fragment stage does with a run stays the renderer's: an outlined face mixes
//! `border` to `color` by the atlas's mask, a sheet texel is modulated by `color`.

use std::ops::Range;

use super::{
    MODE_ATLAS, MODE_BUTTONS_ATLAS, MODE_FACE_ATLAS, MODE_GRADIENT, MODE_SPRITE,
    MODE_SPRITE_ADDITIVE, MODE_SPRITE_GRADIENT, MODE_TRIANGLE, MODE_TRIANGLE_SOLID, Quad,
};

/// Which texture a vertex's `uv` is in. A fill samples the glyph atlas's solid texel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    Atlas,
    Sheet,
    Face,
    Buttons,
}

/// A corner: its place in the source's grid, its texel and its colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    /// The outline's colour; unused on [`Texture::Sheet`].
    pub border: [f32; 4],
}

/// Consecutive vertices that share a texture and a blend, in paint order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub texture: Texture,
    pub additive: bool,
    pub vertices: Range<usize>,
}

/// Three vertices a triangle, and the runs over them.
#[derive(Debug, Default)]
pub struct Triangles {
    pub vertices: Vec<Vertex>,
    pub runs: Vec<Run>,
}

impl Triangles {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.runs.clear();
    }

    /// Appends `quads`. Each call keeps the paint order, so lists set in different faces are
    /// expanded one after another, the caller remembering which runs are whose.
    pub fn expand(&mut self, quads: &[Quad]) {
        for quad in quads {
            self.quad(quad);
        }
    }

    fn close(&mut self, from: usize, texture: Texture, additive: bool) {
        match self.runs.last_mut() {
            Some(last)
                if last.texture == texture
                    && last.additive == additive
                    && last.vertices.end == from =>
            {
                last.vertices.end = self.vertices.len();
            }
            _ => self.runs.push(Run {
                texture,
                additive,
                vertices: from..self.vertices.len(),
            }),
        }
    }

    fn quad(&mut self, quad: &Quad) {
        let from = self.vertices.len();
        let mode = quad.mode;
        if mode == MODE_TRIANGLE || mode == MODE_TRIANGLE_SOLID {
            let texture = self.triangle(quad);
            self.close(from, texture, false);
            return;
        }
        let texture = if mode == MODE_ATLAS || mode == MODE_GRADIENT {
            Texture::Atlas
        } else if mode == MODE_SPRITE
            || mode == MODE_SPRITE_ADDITIVE
            || mode == MODE_SPRITE_GRADIENT
        {
            Texture::Sheet
        } else if mode == MODE_FACE_ATLAS {
            Texture::Face
        } else {
            debug_assert_eq!(mode, MODE_BUTTONS_ATLAS);
            Texture::Buttons
        };
        let graded = mode == MODE_GRADIENT || mode == MODE_SPRITE_GRADIENT;
        if quad.tile[0] > 0.0 {
            // The shader wraps inside the tile; here each repeat is its own quad.
            let [across, down] = [quad.tile[0], quad.tile[1].max(f32::MIN_POSITIVE)];
            let mut row = 0.0;
            while row < down {
                let mut column = 0.0;
                while column < across {
                    let (wide, high) = ((across - column).min(1.0), (down - row).min(1.0));
                    let mut part = *quad;
                    part.rect = [
                        quad.rect[0] + column * quad.rect[2] / across,
                        quad.rect[1] + row * quad.rect[3] / down,
                        wide * quad.rect[2] / across,
                        high * quad.rect[3] / down,
                    ];
                    part.uv = [quad.uv[0], quad.uv[1], quad.uv[2] * wide, quad.uv[3] * high];
                    self.corners(&part, graded);
                    column += 1.0;
                }
                row += 1.0;
            }
        } else {
            self.corners(quad, graded);
        }
        self.close(from, texture, mode == MODE_SPRITE_ADDITIVE);
    }

    fn corners(&mut self, quad: &Quad, graded: bool) {
        let [x, y, w, h] = quad.rect;
        let right_cut = quad.chamfer[1].min(w);
        let left_cut = quad.chamfer[0].min(w - right_cut);
        let (sin, cos) = oag_core::math::sin_cos(quad.rotation);
        let corner = |i: f32, j: f32| {
            let cut = if j == 0.0 {
                if i == 0.0 { left_cut } else { -right_cut }
            } else {
                0.0
            };
            let (dx, dy) = (i * w + cut - w * 0.5, j * h - h * 0.5);
            let [top_left, top_right, bottom_left, bottom_right] = quad.warp;
            let top = top_left + (top_right - top_left) * i;
            let bottom = bottom_left + (bottom_right - bottom_left) * i;
            let color = if graded {
                std::array::from_fn(|c| quad.color[c] + (quad.border[c] - quad.color[c]) * i)
            } else {
                quad.color
            };
            Vertex {
                at: [
                    x + w * 0.5 + dx * cos - dy * sin,
                    y + h * 0.5 + dx * sin + dy * cos + top + (bottom - top) * j,
                ],
                uv: [quad.uv[0] + i * quad.uv[2], quad.uv[1] + j * quad.uv[3]],
                color,
                // A fill has no outline.
                border: if graded {
                    [color[0], color[1], color[2], 0.0]
                } else {
                    quad.border
                },
            }
        };
        let [a, b, c, d] = [
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(0.0, 1.0),
            corner(1.0, 1.0),
        ];
        self.vertices.extend([a, b, c, c, b, d]);
    }

    /// The packing of [`Quad::triangle`] and [`Quad::solid_triangle`], undone.
    fn triangle(&mut self, quad: &Quad) -> Texture {
        let at = [
            [quad.rect[0], quad.rect[1]],
            [quad.rect[2], quad.rect[3]],
            [quad.uv[0], quad.uv[1]],
        ];
        if quad.mode == MODE_TRIANGLE_SOLID {
            self.vertices.extend(at.map(|at| Vertex {
                at,
                uv: [quad.uv[2], quad.uv[3]],
                color: quad.color,
                border: [quad.color[0], quad.color[1], quad.color[2], 0.0],
            }));
            return Texture::Atlas;
        }
        let uv = [
            [quad.uv[2], quad.uv[3]],
            [quad.color[0], quad.color[1]],
            [quad.color[2], quad.color[3]],
        ];
        let shade = [
            [quad.border[0], quad.border[1], quad.border[2], 1.0],
            [quad.border[3], quad.chamfer[0], quad.chamfer[1], 1.0],
            [quad.tile[0], quad.tile[1], quad.rotation, 1.0],
        ];
        self.vertices.extend((0..3).map(|i| Vertex {
            at: at[i],
            uv: uv[i],
            color: shade[i],
            border: shade[i],
        }));
        Texture::Sheet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(mode: f32) -> Quad {
        Quad {
            rect: [10.0, 20.0, 40.0, 8.0],
            uv: [1.0, 2.0, 16.0, 4.0],
            color: [1.0, 0.0, 0.0, 1.0],
            border: [0.0, 1.0, 0.0, 1.0],
            mode,
            rotation: 0.0,
            chamfer: [0.0; 2],
            tile: [0.0; 2],
            warp: [0.0; 4],
        }
    }

    #[test]
    fn a_sprite_is_two_triangles_over_its_rect_and_texels() {
        let mut out = Triangles::default();
        out.expand(&[quad(MODE_SPRITE), quad(MODE_SPRITE)]);
        assert_eq!(out.runs.len(), 1);
        assert_eq!(out.runs[0].vertices, 0..12);
        assert_eq!(out.vertices[0].at, [10.0, 20.0]);
        assert_eq!(out.vertices[5].at, [50.0, 28.0]);
        assert_eq!(out.vertices[5].uv, [17.0, 6.0]);
    }

    #[test]
    fn a_gradient_fill_grades_across_and_has_no_outline() {
        let mut out = Triangles::default();
        out.expand(&[quad(MODE_GRADIENT)]);
        assert_eq!(out.runs[0].texture, Texture::Atlas);
        assert_eq!(out.vertices[0].color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(out.vertices[1].color, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(out.vertices[1].border[3], 0.0);
    }

    #[test]
    fn a_tiled_sprite_repeats_its_tile_and_cuts_the_last() {
        let mut tiled = quad(MODE_SPRITE);
        tiled.tile = [2.5, 1.0];
        let mut out = Triangles::default();
        out.expand(&[tiled]);
        assert_eq!(out.vertices.len(), 18);
        assert_eq!(out.vertices[17].at, [50.0, 28.0]);
        assert_eq!(out.vertices[17].uv, [9.0, 6.0]);
    }

    #[test]
    fn an_additive_sprite_is_a_run_of_its_own() {
        let mut out = Triangles::default();
        out.expand(&[quad(MODE_SPRITE), quad(MODE_SPRITE_ADDITIVE)]);
        assert_eq!(out.runs.len(), 2);
        assert!(out.runs[1].additive);
    }
}

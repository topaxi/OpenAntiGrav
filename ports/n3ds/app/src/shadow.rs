//! The craft's shadows: the desktop's `original` tier, one batch of triangles a frame.

use n3ds_drive::field::Field;
use oag_console_pack as pack;
use oag_core::math::Mat4;
use oag_raceplay::craft_shadow::CastScratch;

use crate::gpu::{self, Vertex};

/// The hulls' rings a frame's shadows may have: eight craft of two.
const RINGS: usize = 8 * 2;

/// Points they may take. A ring of forty corners has 38 triangles over 77 edges, each edge with
/// a middle of its own.
const MOST: usize = RINGS * (40 + 77);

/// Indices they may take, every triangle split in four.
const MOST_INDICES: usize = RINGS * 38 * 4 * 3;

/// A frame's points and the triangles over them.
struct Layer {
    vertices: gpu::Linear,
    indices: gpu::Linear,
}

impl Layer {
    fn new() -> Option<Self> {
        Some(Self {
            vertices: gpu::Linear::copy_of(&vec![0; MOST * size_of::<Vertex>()])?,
            indices: gpu::Linear::copy_of(&vec![0; MOST_INDICES * size_of::<u16>()])?,
        })
    }
}

pub struct Shadows {
    /// One is written while the GPU may still read the other.
    layers: [Layer; 2],
    next: usize,
    count: u32,
    scratch: CastScratch,
}

impl Shadows {
    pub fn new() -> Option<Self> {
        Some(Self {
            layers: [Layer::new()?, Layer::new()?],
            next: 0,
            count: 0,
            scratch: CastScratch::default(),
        })
    }

    /// Casts this frame's shadows, those there is no room for left out. Call once a frame,
    /// before drawing either eye.
    pub fn cast(
        &mut self,
        field: &Field,
        drawn: &[usize],
        fitted: impl Fn(usize) -> bool,
        model: impl Fn(usize) -> Mat4,
    ) {
        self.next = 1 - self.next;
        let Layer { vertices, indices } = &mut self.layers[self.next];
        let (mut points, mut corners) = (0, 0);
        vertices.fill(|vertices: &mut [Vertex]| {
            indices.fill(|indices: &mut [u16]| {
                field.cast_shadows(
                    drawn,
                    fitted,
                    model,
                    &mut self.scratch,
                    |shape, darkness| {
                        let triangles = shape.triangles().as_flattened();
                        let (Some(to), Some(over)) = (
                            vertices.get_mut(points..points + shape.points().len()),
                            indices.get_mut(corners..corners + triangles.len()),
                        ) else {
                            return;
                        };
                        let paint = [0, 0, 0, (darkness * 255.0).round() as u8];
                        for (to, at) in to.iter_mut().zip(shape.points()) {
                            *to = Vertex {
                                at: at.to_array(),
                                uv: [0.5; 2],
                                paint,
                            };
                        }
                        for (to, at) in over.iter_mut().zip(triangles) {
                            *to = points as u16 + *at as u16;
                        }
                        points += shape.points().len();
                        corners += triangles.len();
                    },
                );
                corners
            });
            points
        });
        self.count = corners as u32;
    }

    /// Over the opaque road, in world space: blended, depth not written, and depth tested
    /// [`oag_mesh::craft_shadow::DEPTH_PULL`] nearer (`docs/rendering/shadows.md`, "The drawn
    /// road stands above the collision floor").
    pub fn draw(&self, screen: &mut gpu::Gpu) {
        if self.count == 0 {
            return;
        }
        let material = pack::Material {
            surface: pack::Surface::Lit,
            blend: pack::Blend::Alpha,
            alpha_ref: 0.0,
            glow: 0.0,
        };
        screen.material(&material, false, false);
        screen.texture(None);
        screen.pulled(true);
        let layer = &self.layers[self.next];
        screen.draw(&layer.vertices, 0, &layer.indices, 0, self.count, None);
        screen.pulled(false);
    }
}

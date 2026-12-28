//! The craft's shadows: the desktop's `original` tier, one batch of triangles a frame.

use n3ds_drive::field::Field;
use oag_console_pack as pack;
use oag_core::math::Mat4;
use oag_mesh::mesh::GpuVertex;
use oag_raceplay::craft_shadow::CastScratch;

use crate::gpu;

/// Vertices a frame's shadows may take: eight craft, two rings of forty slots each, every
/// triangle split in four.
const MOST: usize = 8 * 2 * 40 * 3 * 4;

pub struct Shadows {
    /// One is written while the GPU may still read the other.
    buffers: [gpu::Linear; 2],
    indices: gpu::Linear,
    next: usize,
    count: u32,
    vertices: Vec<GpuVertex>,
    bytes: Vec<u8>,
    scratch: CastScratch,
}

impl Shadows {
    pub fn new() -> Option<Self> {
        let empty = vec![0; MOST * pack::PICA_VERTEX];
        let indices: Vec<u8> = (0..MOST as u16).flat_map(u16::to_le_bytes).collect();
        Some(Self {
            buffers: [gpu::Linear::copy_of(&empty)?, gpu::Linear::copy_of(&empty)?],
            indices: gpu::Linear::copy_of(&indices)?,
            next: 0,
            count: 0,
            vertices: Vec::with_capacity(MOST),
            bytes: Vec::with_capacity(empty.len()),
            scratch: CastScratch::default(),
        })
    }

    /// Casts this frame's shadows. Call once a frame, before drawing either eye.
    pub fn cast(
        &mut self,
        field: &Field,
        drawn: &[usize],
        fitted: impl Fn(usize) -> bool,
        model: impl Fn(usize) -> Mat4,
    ) {
        self.vertices.clear();
        field.cast_shadows(drawn, fitted, model, &mut self.vertices, &mut self.scratch);
        self.vertices.truncate(MOST);
        self.bytes.clear();
        for vertex in &self.vertices {
            for value in vertex.position.iter().chain(&vertex.texcoord) {
                self.bytes.extend_from_slice(&value.to_le_bytes());
            }
            self.bytes
                .extend(vertex.colour.map(|c| (c * 255.0).round() as u8));
        }
        self.next = 1 - self.next;
        self.buffers[self.next].write(&self.bytes);
        self.count = self.vertices.len() as u32;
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
        screen.draw(
            &self.buffers[self.next],
            0,
            &self.indices,
            0,
            self.count,
            None,
        );
        screen.pulled(false);
    }
}

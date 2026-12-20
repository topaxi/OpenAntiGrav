//! The per-draw engine-light selection a circuit's road takes
//! (`oag_mesh_render::mesh_render::light_select`).
//!
//! The circuit's static submeshes each carry their box ([`oag_mesh::mesh::Model::light_bounds`]);
//! the lights move, so the table of which lights each box keeps is rebuilt from the frame's list
//! and uploaded when it changes. A title with no [`oag_title::flare::EngineLightLaw::draw_cap`]
//! writes nothing, and the zeroed table keeps every light.

use std::cell::RefCell;

use oag_gpu::writes::Writes;
use oag_mesh::mesh::LightBound;
use oag_mesh::mesh::Overlap;
use oag_mesh_render::mesh_render::SpuLight;
use oag_mesh_render::mesh_render::light_select::{TABLE_BYTES, table};
use oag_title::flare::{DrawCap, LightOverlap};

/// A circuit's boxes and the buffer the vertex stage reads their masks from.
#[derive(Debug)]
pub struct LightSelect {
    buffer: wgpu::Buffer,
    bounds: Vec<LightBound>,
    written: RefCell<Vec<u32>>,
}

impl LightSelect {
    /// The buffer for a circuit's boxes, or `None` for a model that has none.
    #[must_use]
    pub fn new(device: &wgpu::Device, bounds: &[LightBound]) -> Option<Self> {
        (!bounds.is_empty()).then(|| Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("light select"),
                size: TABLE_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            bounds: bounds.to_vec(),
            written: RefCell::new(Vec::new()),
        })
    }

    /// The table, for `ShadowMaps::light_select`.
    #[must_use]
    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    /// Selects `cap` of `eligible` for each box from this frame's `lights`, writing the table when
    /// it differs from the last one. `None` keeps every light: the table is left zeroed.
    pub fn write(
        &self,
        queue: &dyn Writes,
        lights: &[SpuLight],
        eligible: &[usize],
        cap: Option<DrawCap>,
    ) {
        let Some(cap) = cap else { return };
        let overlap = match cap.overlap {
            LightOverlap::SphereAgainstBox => Overlap::SphereAgainstBox,
            LightOverlap::BoxAgainstSphere => Overlap::BoxAgainstSphere,
        };
        let words = table(
            &self.bounds,
            lights,
            eligible,
            (usize::from(cap.count), overlap),
        );
        let mut written = self.written.borrow_mut();
        if *written != words {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&words));
            *written = words;
        }
    }
}

//! HD / Fury's shockwave rings on the GPU: `Shockwave_Draw` (`0x003f6770`), which draws them
//! into the scene itself, after the bloom ladder has read it and before the exposure resolve
//! (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The program and where it draws").
//!
//! The mesh and the vertex program are [`crate::wo_composite::rings`]'s. What differs is the
//! fragment program, the blend and the target: a ring samples a copy of the scene taken before
//! the first ring, as the pass writes the texture it would otherwise read. Which buffer the
//! original samples is not identified. Nothing here runs on a frame with no ring.

use crate::pass;
use crate::wo_composite::Rings;
use crate::wo_composite::rings::{Draw, Mesh};

/// The pass, and the copy of the scene it samples.
#[derive(Debug)]
pub struct Pass {
    mesh: Mesh,
    sampler: wgpu::Sampler,
    sized: Option<Sized>,
}

#[derive(Debug)]
struct Sized {
    copy: wgpu::Texture,
    depth: wgpu::TextureView,
    groups: (wgpu::BindGroup, wgpu::BindGroup),
}

impl Pass {
    /// Builds the pipeline for a scene target of `format`, which holds sRGB-encoded values where
    /// `encoded`; `multisampled` is whether the depth it reads is.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        encoded: bool,
        multisampled: bool,
    ) -> Self {
        // `0x302, 0x303` on colour and on alpha alike.
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let target = wgpu::ColorTargetState {
            blend: Some(wgpu::BlendState {
                color: over,
                alpha: over,
            }),
            ..pass::replacing(format)
        };
        let fragment = if encoded {
            "fs_ring_hd"
        } else {
            "fs_ring_hd_linear"
        };
        Self {
            mesh: Mesh::new(device, multisampled, ["vs_ring", fragment], target),
            sampler: pass::linear_sampler(device, "hd rings"),
            sized: None,
        }
    }

    /// Draws `rings` into `scene` over the view's rectangle `(x, y, width, height)`. `scene` has
    /// to allow `COPY_SRC`, and `view` is its own.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        (scene, view): (&wgpu::Texture, &wgpu::TextureView),
        (x, y, width, height): (u32, u32, u32, u32),
        rings: &Rings,
    ) {
        if rings.rings.is_empty() {
            return;
        }
        let size = scene.size();
        if self.sized.as_ref().is_none_or(|sized| {
            sized.copy.size() != size
                || sized.copy.format() != scene.format()
                || sized.depth != rings.depth
        }) {
            let copy = pass::copy_texture(device, "hd rings scene", size, scene.format());
            let sampled = copy.create_view(&Default::default());
            self.sized = Some(Sized {
                groups: self
                    .mesh
                    .bind(device, &sampled, &self.sampler, &rings.depth),
                depth: rings.depth.clone(),
                copy,
            });
        }
        let sized = self.sized.as_ref().expect("made above");
        encoder.copy_texture_to_texture(scene.as_image_copy(), sized.copy.as_image_copy(), size);
        let columns = rings.projection.to_cols_array();
        // The picture's height over width, off the projection: a stereo eye packed into half
        // the columns has a rectangle of another shape than its picture.
        let shape = columns[0] / columns[5];
        let draw = Draw {
            groups: &sized.groups,
            target: view,
            load: wgpu::LoadOp::Load,
            viewport: ((x as f32, y as f32), (width, height)),
            rect: [x, y, width, height],
            texel: [
                1.0 / size.width as f32,
                1.0 / size.height as f32,
                shape,
                0.0,
            ],
        };
        self.mesh.draw(queue, encoder, draw, rings);
    }
}

#[cfg(test)]
mod tests;

//! The craft's extra pass on a menu: the `0x2000` batches of a Pulse `ship_FE.vex` drawn a
//! second time under environment mapping, which is what makes the canopy glass and the spine
//! read as glass and gloss.
//!
//! The original's `Team Selection` runs the same pass a race does: a recorded GE list of the
//! screen carries six `TEXMAPMODE` 2 PRIMs, lighting off, `BLENDMODE` `0xaa`, over the 64x64
//! environment texture, one per batch the hull marks `0x2000`
//! (`docs/ui/selection-screens.md`, "The craft's glass and gloss"). It is the race's
//! mechanism, not a second one: [`oag_mesh::mesh::shine_pass::build`] picks the batches and
//! [`oag_render::shine::write`] generates the coordinates from the craft's rotation.

use anyhow::Result;
use oag_core::math::Mat4;
use oag_mesh::mesh::{GpuVertex, Model, shine_pass};
use oag_mesh::mesh_render::{
    Anisotropy, Built, Depth, GlowMask, NodeAnims, ShadowReceiver, Velocity, build,
};

use oag_core::math::Vec3;

/// The extra pass of one hull, built beside the hull's own pass.
pub(super) struct HullShine {
    model: Model,
    built: Built,
    /// The preview's uniform buffer under this pass's own pipeline layout: the camera and the
    /// model matrix are the hull's.
    bind_group: wgpu::BindGroup,
    scratch: Vec<GpuVertex>,
}

impl HullShine {
    /// The pass for `hull`, `None` for a model that authors no such batch.
    pub(super) fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        anisotropy: Anisotropy,
        hull: &Model,
        uniforms: &wgpu::Buffer,
    ) -> Result<Option<Self>> {
        let Some(mut model) = shine_pass::build(hull) else {
            return Ok(None);
        };
        // The original's menu pass is not the race's white: its PRIMs carry the same vertex
        // colours as their ordinary twins, the hull lit by the menu's light, so the pass keeps
        // the hull's lighting and the glint is as bright as the surface under it.
        for (shine, base) in model.vertices.iter_mut().zip(&hull.vertices) {
            shine.lit = base.lit;
            shine.colour = base.colour;
        }
        model.vertex_colour_is_light = hull.vertex_colour_is_light;
        let built = build(
            device,
            queue,
            &model,
            format,
            anisotropy,
            1,
            Depth::Overlay,
            oag_render::shine::BLEND,
            GlowMask::Protected,
            Velocity::None,
            &oag_mesh::mesh_render::zone::StageArt::NONE,
            oag_mesh::mesh_render::ShadowMaps::NONE,
            ShadowReceiver::Never,
        )?;
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("preview shine uniforms"),
            layout: &built.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        Ok(Some(Self {
            model,
            built,
            bind_group,
            scratch: Vec::new(),
        }))
    }

    /// Uploads the pass for a craft placed by `placed` at `seconds`: its coordinates follow the
    /// craft's rotation and nothing of the camera, its animated nodes the hull's clock. The
    /// airbrakes are stowed.
    pub(super) fn write(&mut self, queue: &wgpu::Queue, placed: Mat4, seconds: f32) {
        oag_render::shine::write_with(
            &self.model,
            &mut self.scratch,
            placed,
            [0.0; 2],
            [1.0; 3],
            [Vec3::X, Vec3::Y],
        );
        self.built.geometry.write_all(queue, &self.scratch);
        queue.write_buffer(
            &self.built.node_anim_buffer,
            0,
            bytemuck::bytes_of(&NodeAnims::sample(&self.model, seconds)),
        );
    }

    /// The pass's draws, into the pass that has just drawn the hull (the depth test is against
    /// the hull's own).
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind_group, &[0]);
        pass.set_bind_group(2, &self.built.fog_bind, &[0]);
        pass.set_bind_group(3, &self.built.anim_bind, &[]);
        let mut cursor = self.built.geometry.cursor(pass);
        pass.set_index_buffer(self.built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_pipeline(&self.built.pipeline);
        for draw in &self.model.draws {
            let slot = draw.texture.map_or(0, |t| t + 1);
            let binds = &self.built.texture_binds;
            pass.set_bind_group(1, &binds[if slot < binds.len() { slot } else { 0 }], &[]);
            cursor.draw(pass, &draw.range);
        }
    }
}

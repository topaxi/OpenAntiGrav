//! A menu model's extra pass: the `0x2000` batches drawn a second time under environment
//! mapping. On a Pulse `ship_FE.vex` it is what makes the canopy glass and the spine read as
//! glass and gloss; on Pure's medal cups it is the flash face on
//! (`docs/formats/pure-campaign.md`, "The cup's camera and size").
//!
//! The original's `Team Selection` runs the same pass a race does: a recorded GE list of the
//! screen carries six `TEXMAPMODE` 2 PRIMs, lighting off, `BLENDMODE` `0xaa`, over the 64x64
//! environment texture, one per batch the hull marks `0x2000`
//! (`docs/ui/selection-screens.md`, "The craft's glass and gloss"). It is the race's
//! mechanism, not a second one: [`oag_mesh::mesh::shine_pass::build`] picks the batches and
//! [`coordinates`] generates the coordinates from the craft's rotation and its sway.

use anyhow::Result;
use oag_core::math::Mat4;
use oag_mesh::mesh::{GpuVertex, Model, shine_pass};
use oag_mesh_render::mesh_render::{
    Anisotropy, BuildOptions, Built, Depth, NodeAnims, ShadowReceiver, build,
};

use oag_core::math::{Mat3, Vec3};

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
            BuildOptions {
                anisotropy,
                depth: Depth::Overlay,
                blend: oag_render::shine::BLEND,
                zone: &oag_mesh_render::mesh_render::zone::StageArt::NONE,
                shadow_maps: oag_mesh_render::mesh_render::ShadowMaps::NONE,
                receives_shadow: ShadowReceiver::Never,
                ..BuildOptions::new(format)
            },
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
    /// craft's rotation, the node it rides included, and nothing of the camera; its animated nodes
    /// the hull's clock. The airbrakes are stowed.
    pub(super) fn write(&mut self, queue: &wgpu::Queue, placed: Mat4, seconds: f32) {
        coordinates(
            &self.model.vertices,
            &mut self.scratch,
            placed,
            &self.model.sample_anim_nodes(seconds),
        );
        self.built.geometry.write_all(queue, &self.scratch);
        queue.write_buffer(
            &self.built.node_anim_buffer,
            0,
            bytemuck::bytes_of(&NodeAnims::sample(&self.model, seconds)),
        );
    }

    /// The pass as [`super::stepped_hull::Order`] draws it.
    pub(super) fn side(&self) -> super::stepped_hull::Side<'_> {
        super::stepped_hull::Side {
            model: &self.model,
            built: &self.built,
            uniforms: &self.bind_group,
        }
    }

    /// The pass's draws, into the pass that has just drawn the hull (the depth test is against
    /// the hull's own).
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind_group, &[0]);
        pass.set_bind_group(2, &self.built.fog_bind, &[0]);
        pass.set_bind_group(3, &self.built.anim_bind, &[]);
        let mut cursor = self.built.geometry.cursor(pass);
        pass.set_index_buffer(self.built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        let binds = &self.built.texture_binds;
        oag_mesh_render::mesh_render::draw_model(
            pass,
            &mut cursor,
            &self.model,
            self.built.pipelines(),
            |draw| {
                let slot = draw.texture.map_or(0, |t| t + 1);
                &binds[if slot < binds.len() { slot } else { 0 }]
            },
        );
    }
}

/// The extra pass's generated coordinates for `vertices` under the placement `placed` and the
/// animated nodes `nodes` (column-major, slot `xform - 1`, as [`Model::sample_anim_nodes`]
/// returns them): the GE's `TEXMAPMODE` 2 rule with the camera's axes as the two lights, the
/// normal turned by the **whole** world matrix of its PRIM, the placement times the node the
/// vertex rides (on a Pulse craft, the `Anim Transform` sway) and renormalised
/// (`docs/ui/selection-screens.md`, "The glints ride the sway").
fn coordinates(
    vertices: &[GpuVertex],
    out: &mut Vec<GpuVertex>,
    placed: Mat4,
    nodes: &[[f32; 16]],
) {
    let placed = Mat3::from_mat4(placed);
    let turns: Vec<Mat3> = nodes
        .iter()
        .map(|m| placed * Mat3::from_mat4(Mat4::from_cols_array(m)))
        .collect();
    oag_render::texgen::environment_map_by(vertices, out, Vec3::X, Vec3::Y, |v| {
        let turn = (v.xform as usize)
            .checked_sub(1)
            .and_then(|i| turns.get(i))
            .unwrap_or(&placed);
        *turn * Vec3::from_array(v.normal)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn riding(xform: u32, normal: [f32; 3]) -> GpuVertex {
        GpuVertex {
            normal,
            xform,
            ..bytemuck::Zeroable::zeroed()
        }
    }

    /// A node turned a quarter about Z takes a `+X` normal to `+Y`: `u` falls to the middle and
    /// `v` rises to the top. Placed alone, the normal would stay on `+X`.
    #[test]
    fn a_vertex_riding_a_node_is_mapped_by_the_node_too() {
        let node = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2).to_cols_array();
        let mut out = Vec::new();
        coordinates(
            &[riding(1, [1.0, 0.0, 0.0])],
            &mut out,
            Mat4::IDENTITY,
            &[node],
        );
        let [u, v] = out[0].texcoord;
        assert!(
            (u - 0.5).abs() < 1e-6 && (v - 1.0).abs() < 1e-6,
            "({u}, {v})"
        );
    }

    /// The node turns inside the placement, as the GE's world matrix is the placement times the
    /// node: a `+Y` normal goes to `-X` under the node, then to `+Z` under the placement. The other
    /// order would give `-X` (`u` 0) and the placement alone `+Y` (`v` 1).
    #[test]
    fn the_node_turns_inside_the_placement() {
        let node = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2).to_cols_array();
        let placed = Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let mut out = Vec::new();
        coordinates(&[riding(1, [0.0, 1.0, 0.0])], &mut out, placed, &[node]);
        let [u, v] = out[0].texcoord;
        assert!(
            (u - 0.5).abs() < 1e-6 && (v - 0.5).abs() < 1e-6,
            "({u}, {v})"
        );
    }

    /// A vertex on no node (slot 0) is turned by the placement alone.
    #[test]
    fn a_vertex_on_no_node_is_placed_alone() {
        let node = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2).to_cols_array();
        let mut out = Vec::new();
        coordinates(
            &[riding(0, [1.0, 0.0, 0.0])],
            &mut out,
            Mat4::IDENTITY,
            &[node],
        );
        assert_eq!(out[0].texcoord, [1.0, 0.5]);
    }
}

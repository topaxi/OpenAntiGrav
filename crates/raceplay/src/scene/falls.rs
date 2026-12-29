//! `enhanced` water's waterfalls on the GPU side of [`super::Scene`]: built once from the
//! circuit's sheets, placed per view and drawn among the circuit's blended list
//! (`oag_fx_render::falls`).

use super::*;

impl Scene {
    /// Uploads the circuit's falls, where `enhanced` water took any out of it.
    pub fn attach_falls(&self, build: Build<'_>, falls: Option<&oag_mesh::mesh::vex_falls::Falls>) {
        let Build {
            device,
            queue,
            format,
        } = build;
        if let Some(falls) = falls {
            self.track.lay_no_foliage_depth(&falls.lies_over);
        }
        *self.falls.borrow_mut() = falls.map(|falls| {
            oag_fx_render::falls::Pipeline::new(
                device,
                queue,
                self.scene_format(format),
                self.store(),
                self.sample_count(),
                mesh_render::Velocity::Write,
                falls,
            )
        });
    }

    /// Takes this view's camera and fog, and finds the sheets it can see.
    pub(super) fn upload_falls(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        view_projection: Mat4,
        fog: &mesh_render::Fog,
        seconds: f32,
        visible_set: Option<&oag_mesh::pvs::VisibleSet>,
    ) {
        let mut pipeline = self.falls.borrow_mut();
        let Some(pipeline) = pipeline.as_mut() else {
            return;
        };
        let placement = oag_fx_render::falls::Placement {
            view_projection: view_projection.to_cols_array(),
            eye: fog.camera,
            seconds,
            fog: [fog.colour[0], fog.colour[1], fog.colour[2], fog.enabled],
            ramp: [fog.near, fog.far],
        };
        pipeline.upload(queue, &placement, |sections| {
            visible_set.is_none_or(|set| set.allows(sections))
        });
    }
}

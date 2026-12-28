//! The scene's seat of [`oag_fx_render::mod_shader::Stage`]: built once the race is known, uploaded per
//! view. The stage's draws are `Recorder::draw_effects`'.

use oag_core::math::Vec3;

use crate::Race;

use super::{Scene, mesh_render};

impl Scene {
    /// Builds the race's shaders; a race with none builds nothing and costs nothing. What the
    /// device refuses goes to the log and draws nothing.
    pub fn attach_mod_shaders(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shaders: &[Option<oag_fx_render::mod_shader::Shader>],
        surfaces: &[(usize, crate::foreign::art::surfaces::Surface)],
    ) {
        *self.portal.borrow_mut() = None;
        *self.mod_shaders.borrow_mut() = (!shaders.is_empty()).then(|| {
            let mut stage = oag_fx_render::mod_shader::Stage::new(
                device,
                queue,
                self.pass_format,
                self.store(),
                self.sample_count(),
                mesh_render::Velocity::Write,
                shaders,
            );
            stage.set_surfaces(
                device,
                queue,
                &surfaces
                    .iter()
                    .map(|(shader, s)| oag_fx_render::mod_shader::TrackSurface {
                        shader: *shader,
                        vertices: &s.vertices,
                        culled: s.culled,
                        cutout: s.cutout,
                        texture: s.texture.as_ref().map(|(w, h, rgba)| (*w, *h, &rgba[..])),
                    })
                    .collect::<Vec<_>>(),
            );
            for failure in stage.failures() {
                log::warn!("mod {failure}");
            }
            stage
        });
    }

    /// Whether the race's shaders are attached.
    #[cfg(all(test, feature = "extensions"))]
    pub(crate) fn has_mod_shaders(&self) -> bool {
        self.mod_shaders.borrow().is_some()
    }

    /// Writes the view's surfaces, fill and scalars.
    pub(super) fn upload_mod_shaders(
        &self,
        race: &Race,
        queue: &dyn oag_gpu::writes::Writes,
        vp: &[[f32; 4]; 4],
    ) {
        let mut stage = self.mod_shaders.borrow_mut();
        let Some(stage) = stage.as_mut() else {
            return;
        };
        let camera = race.view.view(&race.core);
        let right = Vec3::new(camera.x_axis.x, camera.y_axis.x, camera.z_axis.x);
        let up = Vec3::new(camera.x_axis.y, camera.y_axis.y, camera.z_axis.y);
        let eye = camera.inverse().w_axis.truncate();
        // The projection alone, for `eye_ray`: what is left of `vp` once the view is out.
        let projection = oag_core::math::Mat4::from_cols_array_2d(vp) * camera.inverse();
        let lens = [1.0 / projection.x_axis.x, 1.0 / projection.y_axis.y];
        stage.upload(
            queue,
            &oag_fx_render::mod_shader::Frame {
                view_projection: *vp,
                engine_view_projection: self.portal_engine_of(race),
                craft: (camera * race.craft_frame()).to_cols_array_2d(),
                lens,
                // The offset and the flyby are the world meshes' epoch; a mod counts race time.
                time: self.anim_clock.get() - race.world_clock_offset() - race.flyby_seconds(),
                draw_alpha: race.view.draw_alpha(),
                cut: race.viewed_camera_cut(),
                fill: race.mod_fill(),
                surfaces: &race.mod_surfaces(right, up, eye),
                params: &race.mod_shader_params(),
                fog: match race.track_surfaces() {
                    [] => Default::default(),
                    _ => self.surface_fog(eye),
                },
            },
        );
        if !race.mod_shaders_drawn() {
            stage.hide_track_surfaces();
        }
    }

    /// Fogs a test's scene as a circuit's authored fog would.
    #[cfg(test)]
    pub(crate) fn set_authored_fog(&mut self, fog: mesh_render::Fog) {
        self.authored_fog = Some(fog);
    }

    /// The distance fog at `eye` as the circuit takes it: the fog volume the eye is in, else
    /// the circuit's authored fog, a Zone stage's over either.
    pub(super) fn fog_at(&self, eye: Vec3) -> mesh_render::Fog {
        let authored = self
            .zone_grade
            .as_ref()
            .map_or(self.authored_fog, |grade| grade.fog(self.authored_fog));
        let mut eye_fog = authored.unwrap_or_else(mesh_render::Fog::off);
        // The specular term reads the eye out of the fog block - it is the one
        // slot in bind group 2 that carries a position - so it is kept current
        // even when the fog itself is static or off.
        eye_fog.camera = eye.to_array();
        oag_vex::fog::sample(&self.fog_volumes, eye.to_array())
            .map_or(eye_fog, |p| mesh_render::Fog::new(&p, eye.to_array()))
    }

    /// [`Self::fog_at`] as a track surface's shader takes it.
    fn surface_fog(&self, eye: Vec3) -> oag_fx_render::mod_shader::Fog {
        let fog = self.fog_at(eye);
        let light = self
            .zone_grade
            .as_ref()
            .map_or(self.light, |grade| grade.light(self.light));
        oag_fx_render::mod_shader::Fog {
            colour: fog.colour,
            enabled: fog.enabled,
            near: fog.near,
            far: fog.far,
            density: fog.density,
            curve: fog.curve,
            eye: fog.camera,
            output_scale: light.for_track().output_scale,
        }
    }
}

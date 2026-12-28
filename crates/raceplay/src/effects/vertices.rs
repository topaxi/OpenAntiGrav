//! The particle geometry a frame gathers: the collision sparks' and the stage's.
//!
//! Split out of `effects.rs` under the 1,000-line rule; a move.

use super::*;

impl Race {
    /// The collision sparks' geometry this frame, split by blend class.
    ///
    /// The pool and the effect it plays are handed out together because
    /// neither means anything alone - a particle carries an index into the
    /// effect's emitters rather than a copy of their parameters. Empty when
    /// the disc's own effect did not load.
    pub fn extend_spark_vertices(
        &self,
        additive: &mut Vec<oag_mesh::mesh::GpuVertex>,
        alpha_over: &mut Vec<oag_mesh::mesh::GpuVertex>,
        right: Vec3,
        up: Vec3,
    ) {
        let Some(effect) = self.view.handles.get(Trigger::CollisionSpark) else {
            return;
        };
        let near = self.near_cull();
        // The player's pool and every other local seat's: world-space particles, drawn in
        // every view.
        let seats = self
            .view
            .viewpoints
            .contact
            .iter()
            .flatten()
            .map(|fx| &**fx);
        for fx in std::iter::once(&self.view.contact).chain(seats) {
            fx.wall
                .sparks
                .extend_vertices(additive, alpha_over, effect, right, up, near);
        }
    }

    /// The cull of the view being drawn with no strip camera: its eye, for the effects under
    /// a near law (`oag_fx::psys::Effect::near`, `oag_fx::psys::guard`).
    pub(crate) fn near_cull(&self) -> psys::Cull<'static> {
        let camera = self.view.camera_frame(&self.core);
        psys::Cull {
            guard: None,
            hidden: &[],
            seen: None,
            most: None,
            near: Some(psys::NearEye {
                eye: camera.position,
                forward: -camera.back,
                draw_alpha: self.view.draw_alpha(),
            }),
        }
    }

    /// The camera Pulse's PSP strips are built screen-parallel against
    /// (`oag_fx::psys::streak`), on that source alone. It is the one whose
    /// flash answers every kind; Pure's Quake-only wash is not a sign of it.
    pub(crate) fn stage_guard_band(&self) -> Option<psys::guard::GuardBand> {
        let camera = self.view.camera_frame(&self.core);
        self.view
            .screen_flash
            .as_ref()
            .is_some_and(oag_fx::flash::ScreenFlash::answers_every_kind)
            .then_some(psys::guard::GuardBand {
                eye: camera.position,
                right: camera.right,
                up: camera.up,
                forward: -camera.back,
            })
    }

    /// Everything the [`psys::Stage`] is playing this frame, split by blend
    /// class the same way [`Self::spark_vertices`] is.
    ///
    /// The rocket flares and the detonations today. Uploaded through the same
    /// [`oag_fx_render::psys::Pipeline`] as the sparks - one pass, two buffers,
    /// no third pipeline per effect.
    pub fn extend_stage_vertices(
        &self,
        additive: &mut Vec<oag_mesh::mesh::GpuVertex>,
        alpha_over: &mut Vec<oag_mesh::mesh::GpuVertex>,
        right: Vec3,
        up: Vec3,
    ) {
        let camera = self.view.camera_frame(&self.core);
        let guard = self.stage_guard_band();
        let near = self.near_cull();
        let hidden = self.view.hidden_bursts(&self.core);
        self.view.stage.extend_vertices(
            additive,
            alpha_over,
            right,
            up,
            psys::Cull {
                guard: guard.as_ref(),
                hidden: &hidden,
                ..near
            },
        );
        self.view
            .scenery_fx
            .stage()
            .extend_vertices(additive, alpha_over, right, up, near);
        self.view
            .scenery_fx
            .weather()
            .extend_vertices(additive, alpha_over, camera, right, up, near);
        if self.view.enhanced_weather() {
            // Drawn at the age the draw is between ticks at: a tick's worth short of the newest
            // when the draw is at the tick's start, none at the tick.
            let behind = (1.0 - self.world_alpha().unwrap_or(1.0)) * self.core.sim.dt;
            self.view
                .scenery_fx
                .weather()
                .extend_splash_vertices(additive, alpha_over, right, up, behind);
        }
    }

    /// Every live particle of the effects a track file places.
    pub fn extend_burst_vertices(
        &self,
        additive: &mut Vec<oag_mesh::mesh::GpuVertex>,
        alpha_over: &mut Vec<oag_mesh::mesh::GpuVertex>,
        right: Vec3,
        up: Vec3,
    ) {
        self.view.scenery_fx.bursts().stage().extend_vertices(
            additive,
            alpha_over,
            right,
            up,
            self.near_cull(),
        );
    }

    /// The same as one view draws them; `None` with nothing alive.
    pub(crate) fn burst_placement(
        &self,
        projection: oag_core::math::Mat4,
        viewport: (f32, f32, f32, f32),
    ) -> Option<oag_fx_render::psys::soft::Placement> {
        let camera = self.view.camera_frame(&self.core);
        let mut placement = oag_fx_render::psys::soft::Placement {
            view_projection: (projection * self.view.view(&self.core)).to_cols_array_2d(),
            depth_offset: projection.w_axis.z,
            draw_alpha: self.view.draw_alpha(),
            viewport,
            ..Default::default()
        };
        self.extend_burst_vertices(
            &mut placement.additive,
            &mut placement.alpha_over,
            camera.right,
            camera.up,
        );
        (!placement.is_empty()).then_some(placement)
    }

    /// The stage's additive geometry that draws before the alpha-over layer
    /// (`oag_fx::psys::EmitterSpec::under_alpha`), with the guard band
    /// [`Self::extend_stage_vertices`] uses.
    pub fn extend_underlay_vertices(
        &self,
        out: &mut Vec<oag_mesh::mesh::GpuVertex>,
        right: Vec3,
        up: Vec3,
    ) {
        let guard = self.stage_guard_band();
        let hidden = self.view.hidden_bursts(&self.core);
        let cull = psys::Cull {
            guard: guard.as_ref(),
            hidden: &hidden,
            ..self.near_cull()
        };
        self.view
            .stage
            .extend_underlay_vertices(out, right, up, cull);
    }

    /// The blend class 8 quads (heat haze, shock rings) everything the stage
    /// plays has this frame: the geometry of the offset pass, not of either of
    /// [`Self::extend_stage_vertices`]'s lists. See `oag_fx::psys::Blend::Distort`.
    pub fn extend_distort_vertices(
        &self,
        out: &mut Vec<oag_mesh::mesh::GpuVertex>,
        right: Vec3,
        up: Vec3,
    ) {
        let near = self.near_cull();
        let hidden = self.view.hidden_bursts(&self.core);
        self.view.stage.extend_distort_vertices(
            out,
            right,
            up,
            psys::Cull {
                hidden: &hidden,
                ..near
            },
        );
        self.view
            .scenery_fx
            .stage()
            .extend_distort_vertices(out, right, up, near);
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Forgets every particle pool's last tick of motion
    /// (`oag_fx::psys::System::hold_still`), at the start of every tick path:
    /// a pool the path then advances takes this tick's move, and one it does
    /// not draws still between the ticks rather than replaying a stale move.
    /// The weather's fields need none: they draw with no move at all.
    pub(crate) fn hold_particles_still(&mut self) {
        self.stage.hold_still();
        self.contact.wall.sparks.hold_still();
        for fx in self.viewpoints.contact.iter_mut().flatten() {
            fx.wall.sparks.hold_still();
        }
        self.scenery_fx.hold_still();
    }
}

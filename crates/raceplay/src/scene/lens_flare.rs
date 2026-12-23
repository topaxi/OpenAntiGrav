//! The sun lens flares on the GPU side of [`super::Scene`]: Pure's and the 2048 lineage's. The
//! pipeline is built once from the circuit's own textures, each view places its quads in
//! `prepare_view` and draws them over its resolved scene in `finish_view`, before the post
//! chain and the HUD. See `oag_fx::lens_flare` and `oag_fx::sun_flare` for the laws and what
//! is chosen.

use super::*;

/// What a pass over a view's resolved scene records with, and the view it draws into.
pub(super) struct OverScene<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a dyn oag_gpu::writes::Writes,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub view: &'a wgpu::TextureView,
}

impl Scene {
    /// Builds the flare pipelines the circuit has (`setup`, from
    /// [`crate::scenery_fx::SceneryFx::lens_flare`], and `sun`, from
    /// [`crate::scenery_fx::SceneryFx::sun_flare`]); a no-op on `None`.
    ///
    /// Pure's is not built on a linear scene target (HD's chain): the law is Pure's, and the
    /// pass writes a display target. The 2048 lineage's draws into the scene target the
    /// circuit's chain reads, linear or not, in its format.
    pub fn attach_lens_flare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        setup: Option<&oag_fx::lens_flare::Setup>,
        sun: Option<&oag_fx::sun_flare::Setup>,
    ) {
        *self.sun_flare.borrow_mut() = sun.and_then(|sun| {
            oag_fx::sun_flare::pipeline::Pipeline::new(
                device,
                queue,
                self.scene_format(format),
                self.store(),
                self.sample_count() > 1,
                sun,
            )
        });
        *self.lens_flare.borrow_mut() = setup.filter(|_| !self.draws_linear()).and_then(|setup| {
            oag_fx::lens_flare::pipeline::Pipeline::new(
                device,
                queue,
                format,
                self.store(),
                self.sample_count() > 1,
                &setup.atlas,
            )
        });
    }

    /// Places this view's rings from its camera, for [`Self::encode_lens_flare`].
    pub(super) fn place_lens_flare(
        &self,
        race: &Race,
        projection: Mat4,
        viewport: (f32, f32, f32, f32),
    ) {
        let sun = race.core.sim.extension_sky().sun;
        let placement = self
            .lens_flare
            .borrow()
            .as_ref()
            .and(race.scenery_fx().lens_flare())
            .and_then(|setup| {
                oag_fx::lens_flare::Placement::new(
                    race.scenery_fx()
                        .lens_flare_direction(self.anim_clock.get())
                        .unwrap_or(setup.direction),
                    setup.colour,
                    race.view.view(&race.core),
                    projection,
                    [viewport.0, viewport.1, viewport.2, viewport.3],
                    self.squeeze.get(),
                    oag_fx::lens_flare::Random::FLAGGED,
                )
            })
            .map(|mut placement| {
                // `set-sun`: the flare's alpha scales; `1.0` is not touched at all, so
                // a race without a module draws the vanilla flare bit for bit.
                if sun < 1.0 {
                    for ring in &mut placement.rings {
                        ring.rgba[3] *= sun;
                    }
                }
                placement
            });
        self.history().lens_flare.set(placement);
        let sprites = race.sprite_flares(projection, |slot| self.is_wrecked(race, slot));
        let sun = self
            .sun_flare
            .borrow()
            .as_ref()
            .and(race.scenery_fx().sun_flare())
            .and_then(|setup| {
                oag_fx::sun_flare::Placement::with_sprites(
                    setup,
                    race.view.view(&race.core),
                    projection,
                    [viewport.0, viewport.1, viewport.2, viewport.3],
                    sprites.as_ref(),
                )
            })
            .map(|mut placement| {
                // The share is told for a stereo eye alone, as the glows' is.
                if let Some(eye) = self.stereo_eye.get() {
                    placement.squeeze = self.squeeze.get();
                    placement.eye = Some(eye == crate::stereo::Side::Right);
                }
                placement
            });
        *self.history().sun_flare.borrow_mut() = sun;
    }

    /// Whether [`Self::encode_sun_flare`] has a flare to draw for this view.
    pub(super) fn sun_flare_placed(&self) -> bool {
        self.history().sun_flare.borrow().is_some() && self.sun_flare.borrow().is_some()
    }

    /// Draws the 2048-lineage flare [`Self::place_lens_flare`] left for this view into the scene
    /// target (the chain's linear one where there is a chain), reading the scene's depth.
    pub(super) fn encode_sun_flare(&self, over: &mut OverScene<'_>) {
        let Some(placement) = self.history().sun_flare.borrow_mut().take() else {
            return;
        };
        if let Some(pipeline) = self.sun_flare.borrow().as_ref() {
            pipeline.encode(
                over.device,
                over.queue,
                over.encoder,
                self.linear_scene_view().unwrap_or(over.view),
                &self.attachment_views.depth,
                &placement,
            );
        }
    }

    /// Whether [`Self::encode_lens_flare`] has a flare to draw for this view.
    pub(super) fn lens_flare_placed(&self) -> bool {
        let placement = self.history().lens_flare.take();
        let placed = placement.is_some();
        self.history().lens_flare.set(placement);
        placed && self.lens_flare.borrow().is_some()
    }

    /// Draws the flare [`Self::place_lens_flare`] left for this view over `view`, reading
    /// the scene's depth for the sun's occlusion.
    pub(super) fn encode_lens_flare(&self, over: &mut OverScene<'_>) {
        let Some(placement) = self.history().lens_flare.take() else {
            return;
        };
        if let Some(pipeline) = self.lens_flare.borrow().as_ref() {
            pipeline.encode(
                over.device,
                over.queue,
                over.encoder,
                over.view,
                &self.attachment_views.depth,
                &placement,
            );
        }
    }
}

//! The ghost ship's drawables: which hull it borrows, where it is, and how
//! faded - the per-frame half of `oag_render::ghost`, kept out of `frame.rs`
//! under the 1,000-line rule.
//!
//! The ghost borrows the geometry of the ship drawable whose slot flies its
//! team: every team on the disc is already on the grid's liveries, so a
//! ghost recorded as another team than the player's is drawn as that team
//! with no second load. A team the grid does not carry falls back to the
//! player's hull and says so, once.

use std::cell::RefCell;

use oag_core::Rng;
use oag_fx::exhaust::FlareTexture;

use super::*;

/// The ghost pipeline, the team each ship drawable flies, and the static's
/// generator.
#[derive(Debug, Default)]
pub(super) struct Ghosts {
    pipeline: Option<oag_render::ghost::Pipeline>,
    teams: Vec<String>,
    /// `MeshNode_Ghost_RandomiseStatic`'s offsets, re-drawn every frame the
    /// race runs. A render-side generator - a picture is not simulation state.
    rng: RefCell<Option<Rng>>,
    /// The race tick the offsets were last drawn for: the original re-draws
    /// them whenever its game clock moves, and holds them while paused.
    offsets: RefCell<(u64, [f32; 2])>,
    warned: std::cell::Cell<bool>,
}

impl Ghosts {
    /// The pipeline, where this race draws a ghost.
    pub(super) fn pipeline(&self) -> Option<&oag_render::ghost::Pipeline> {
        self.pipeline.as_ref()
    }
}

impl Scene {
    /// Builds the ghost's pipeline for a race of `mode`, when that mode races
    /// one - [`oag_race::Mode::races_a_ghost`].
    ///
    /// `caller_format` is the format the caller asked [`Scene::new`] for; the
    /// scene's own is that or HD's linear one, decided the same way
    /// `hd_chain::build` decides it. The glow-mask stamps follow the PSP
    /// bloom: they exist for it to read, and a scene without it gets none.
    pub fn prepare_ghost(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        caller_format: wgpu::TextureFormat,
        mode: oag_race::Mode,
        liveries: &[oag_livery::Livery],
        static_glow: Option<&FlareTexture>,
    ) {
        if !mode.races_a_ghost() {
            return;
        }
        let format = self.scene_format(caller_format);
        self.ghost.pipeline = Some(oag_render::ghost::Pipeline::new(
            device,
            queue,
            format,
            self.store(),
            self.sample_count(),
            self.bloom.is_some(),
            static_glow,
            self.disc_lod_bias,
        ));
        self.ghost.teams = liveries.iter().map(|l| l.team.clone()).collect();
        *self.ghost.rng.borrow_mut() = Some(Rng::new(0x6405_7a71));
    }

    /// The sampler bias the ghost's hull pass carries, or `None` with no ghost armed.
    #[cfg(test)]
    pub(crate) fn ghost_lod_bias(&self) -> Option<f32> {
        self.ghost
            .pipeline()
            .map(oag_render::ghost::Pipeline::lod_bias)
    }

    /// The ship drawable the ghost borrows: the first slot flying its team.
    fn ghost_slot(&self, team: &str) -> Option<usize> {
        let slot = self
            .ghost
            .teams
            .iter()
            .position(|t| t.eq_ignore_ascii_case(team))
            .unwrap_or_else(|| {
                if !self.ghost.warned.replace(true) {
                    warn!(
                        "the ghost's team {team} is not on the grid - drawn as the player's hull"
                    );
                }
                0
            });
        (slot < self.ships.len()).then_some(slot)
    }

    /// Where the ghost is this frame and how faded, or `None` when nothing
    /// draws: no ghost, no pipeline, or the ghost off the circuit.
    fn ghost_frame(
        &self,
        race: &Race,
        view_projection: Mat4,
        prev_vp: Mat4,
    ) -> Option<oag_render::ghost::Frame> {
        self.ghost.pipeline.as_ref()?;
        let (now, before) = race.ghost_pose()?;
        let distance = (race.core.ship().physics.body.position - now.position).length();
        let tick = race.core.sim.world.tick;
        let mut offsets = self.ghost.offsets.borrow_mut();
        if offsets.0 != tick
            && let Some(rng) = self.ghost.rng.borrow_mut().as_mut()
        {
            *offsets = (tick, oag_render::ghost::static_offsets(rng));
        }
        Some(oag_render::ghost::Frame {
            view_projection,
            model: race.ghost_draw_matrix(&now, &before),
            prev_mvp: prev_vp * RaceSim::ghost_model_matrix(&before),
            fade: oag_render::ghost::fade(distance),
            offsets: offsets.1,
        })
    }

    /// Writes the ghost's uniforms for this frame.
    pub(super) fn write_ghost(
        &self,
        race: &Race,
        queue: &dyn oag_gpu::writes::Writes,
        view_projection: Mat4,
        prev_vp: Mat4,
    ) {
        if let (Some(pipeline), Some(frame)) = (
            self.ghost.pipeline.as_ref(),
            self.ghost_frame(race, view_projection, prev_vp),
        ) {
            pipeline.write(queue, &frame);
        }
    }

    /// What the ghost draws this view, last in the scene pass - see `oag_render::ghost`,
    /// "what is ours", for why last: its hull's draws and its fade.
    pub(super) fn ghost_draw(
        &self,
        race: &Race,
        eye: oag_mesh::mesh::LodEye,
    ) -> Option<super::view_pass::GhostDraw> {
        self.ghost.pipeline.as_ref()?;
        let ghost = race.ghost()?;
        let (now, before) = race.ghost_pose()?;
        let slot = self.ghost_slot(&ghost.team)?;
        let distance = (race.core.ship().physics.body.position - now.position).length();
        Some(super::view_pass::GhostDraw {
            slot,
            batches: self.ships[slot].ghost_batches(race.ghost_draw_matrix(&now, &before), eye),
            fade: oag_render::ghost::fade(distance),
        })
    }
}

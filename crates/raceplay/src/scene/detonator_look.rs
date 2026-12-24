//! Writes each laid Detonator mine's `MineColour` and `MineBrightness` into its pool slots'
//! glow tables. The values and the rules are [`crate::detonator_look`]'s.

use super::*;
use crate::detonator_bomb::BombConstants;
use crate::detonator_look::{MinePart, mine_constants, visualiser_constants};
use oag_mesh::mesh::material::BombPart;
use oag_mesh_render::mesh_render::encode::Program;

impl super::Scene {
    /// Steps every laid mine's music envelope for the race clock `seconds` (a clock already stepped is left as
    /// it is) and puts each mine's age and each live mine's football and spikes size where the matrices read
    /// it ([`Race::mine_model_matrices`]). Called before the matrices are written, so the frame draws the
    /// size its own envelope has.
    pub(super) fn step_mine_envelopes(
        &self,
        race: &Race,
        laid: &[crate::detonator_look::LaidMine],
        seconds: f32,
    ) -> Vec<crate::detonator_look::MineEnvelope> {
        let (mut envelopes, mut ages) = {
            let mut stepped = crate::drawable::lock(&self.bomb_blast.detonator.envelopes);
            let envelopes = stepped.advance(laid, &self.band_levels.get(), seconds);
            (envelopes, stepped.ages(laid, seconds))
        };
        crate::detonator_look::hold_pinned(
            laid,
            &mut envelopes,
            &mut ages,
            &crate::drawable::lock(&race.view.mine_pins),
        );
        race.record_mine_poses(laid, &envelopes, &ages);
        envelopes
    }

    /// Gives every laid mine's football and spikes this frame's constants: the stage's colour
    /// and the music's envelope for a live mine, the dark literals for a dark one.
    ///
    /// The band levels are the frame's raw sixteen ([`Scene::set_band_levels`]), `seconds` the
    /// race clock. A race with no stage colours (no table, or a stage that authors none) leaves
    /// the entries at the material's authored defaults.
    pub(super) fn write_detonator_looks(&self, race: &Race, queue: &Uploads<'_>, seconds: f32) {
        let Some(stage) = self
            .zone_grade
            .as_ref()
            .and_then(crate::zone_grade::ZoneGrade::detonator_colours)
        else {
            return;
        };
        let parts = &self.bomb_blast.detonator;
        let (ordinary, poses) = race.detonator_bomb_poses();
        for (index, pose) in poses.iter().enumerate() {
            let look = BombConstants::of(&stage, pose);
            for (pool, part, (tint, value)) in [
                (&self.bombs, BombPart::Body, look.body),
                (
                    &parts.bomb_equalisers,
                    BombPart::Equalisers,
                    look.equalisers,
                ),
                (&parts.bomb_equalisers, BombPart::Lamps, look.rays),
                (&parts.bomb_equalisers, BombPart::Rays, look.rays),
                (&parts.bomb_glow_edges, BombPart::GlowEdges, look.ring),
            ] {
                if let Some(drawable) = pool.get(ordinary + index) {
                    drawable.write_bomb_glow(queue, part, tint, value);
                }
            }
        }
        let (ordinary, laid) = race.detonator_mine_looks();
        if laid.is_empty() {
            return;
        }
        let envelopes = self.step_mine_envelopes(race, &laid, seconds);
        for (index, (mine, envelope)) in laid.iter().zip(&envelopes).enumerate() {
            if let Some(drawable) = parts.mine_visualiser.get(index) {
                let v = visualiser_constants(mine.live, &stage, envelope, self.music_level.get());
                drawable.write_program_glow(queue, Program::Electricity, v.colour, v.master_volume);
                drawable.write_program_glow(
                    queue,
                    Program::ElectricityAudio,
                    [v.pitch_volume, v.bass_hit, v.treble_hit],
                    v.pitch_offset,
                );
            }
            for (pool, part) in [
                (&self.mines, MinePart::Football),
                (&parts.mine_spikes, MinePart::Spikes),
            ] {
                let Some(drawable) = pool.get(ordinary + index) else {
                    continue;
                };
                let constants = mine_constants(mine.live, part, &stage, envelope);
                drawable.write_program_glow(
                    queue,
                    Program::MineRim,
                    constants.colour,
                    constants.brightness,
                );
            }
        }
    }
}

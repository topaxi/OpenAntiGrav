//! A drawable's glow-table entries that carry a per-instance program, rewritten per frame.
//! See [`Drawable::write_program_glow`].

use super::*;
use oag_mesh::mesh::material::BombPart;
use oag_mesh_render::mesh_render::encode::{self, Program};

impl Drawable {
    /// Whether this drawable's model carries an entry of a per-instance glow-table program (an
    /// `Emissive::program` mode whose tint and offset the engine writes per object). A pool of such a model gives every slot a
    /// glow table of its own ([`Self::instances`]), because each instance has its own values.
    pub(super) fn carries_per_instance_program(model: &Model) -> bool {
        encode::carries_any(
            &model.materials,
            &[
                Program::MineRim,
                Program::BombTint,
                Program::Electricity,
                Program::ElectricityAudio,
            ],
        )
    }

    /// Writes `tint` and `offset` into every entry of `program`, in this drawable's own glow
    /// table: what the original's per-object `float4` binds (`MineColour`, `MineBrightness`) are
    /// here. The table's other lanes (scale, rate, program) are the model's own and are not
    /// touched.
    pub(crate) fn write_program_glow(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        program: Program,
        tint: [f32; 3],
        offset: f32,
    ) {
        let rows = encode::rows_of(&self.model.materials, program);
        self.write_glow_rows(queue, rows, tint, offset);
    }

    /// [`Self::write_program_glow`] for the entries of one part of the Detonator bomb: a model
    /// holds the equalisers and the rays, whose programs share a mode and take values of their own.
    pub(crate) fn write_bomb_glow(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        part: BombPart,
        tint: [f32; 3],
        offset: f32,
    ) {
        let rows = encode::rows_of_bomb(&self.model.materials, part);
        self.write_glow_rows(queue, rows, tint, offset);
    }

    fn write_glow_rows(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        rows: impl Iterator<Item = encode::ProgramRow>,
        tint: [f32; 3],
        offset: f32,
    ) {
        let table = mesh_render::Emissives::of(&self.model);
        let words = std::mem::size_of::<[f32; 4]>() as u64;
        for entry in rows {
            if entry.table_row() as usize >= table.tint_offset.len() {
                continue;
            }
            // Only the entry's `tint_offset` row: the table's `scale` rows (the program lane
            // among them) are the model's own and stay as uploaded.
            queue.write_buffer(
                &self.emissive,
                self.offsets.emissive + u64::from(entry.table_row()) * words,
                bytemuck::bytes_of(&encode::live_row(tint, offset)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_mesh::mesh::material::{Material, Surface};

    fn model_with(surfaces: &[Surface]) -> Model {
        let mut model =
            Model::from_draws("test", Vec::new(), Vec::new(), Vec::new(), [0.0; 3], 1.0, 0);
        model.materials = surfaces.iter().map(|&s| Material::of(s)).collect();
        model
    }

    /// Every laid mine's visualiser needs a glow table of its own, or the last mine's constants
    /// reach every ring.
    #[test]
    fn the_visualiser_ring_gets_a_glow_table_per_instance() {
        assert!(Drawable::carries_per_instance_program(&model_with(&[
            Surface::Electricity {
                colour: [0.0; 3],
                volume: 0.0,
                tempo: 0.0,
                power: 0.0,
            },
            Surface::ElectricityAudio {
                tint: [0.0; 3],
                pitch_offset: 0.0,
                squared_taps: false,
            },
        ])));
        assert!(!Drawable::carries_per_instance_program(&model_with(&[])));
    }
}

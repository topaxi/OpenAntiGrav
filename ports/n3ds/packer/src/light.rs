//! The circuit's own lights (`oag_mesh_render::mesh_render::HullLights`): carried to the
//! console for its craft, and laid into the circuit's colourless vertices here, where the
//! desktop's shader lays them each frame.

use oag_console_pack::moving::Rig;
use oag_mesh::mesh::Model;
use oag_mesh_render::mesh_render::{HullLights, mark_rig_vertices};

/// Textures the desktop keeps off the rig (`oag_raceplay`'s `RIG_HELD_BACK`, private).
const HELD_BACK: &[&str] = &["camflash", "cameraflash"];

pub struct Lights(HullLights);

impl Lights {
    /// The lights `blob`, a track file, authors, and the vertices of its `model` that take
    /// them; `None` when it authors neither kind.
    pub fn of(blob: &[u8], model: &mut Model) -> anyhow::Result<Option<Self>> {
        let nodes = oag_vex::vex::nodes(blob)?;
        // The bare colour bytes, as the desktop builds them.
        let Some(lights) = HullLights::from_track(blob, &nodes, 256) else {
            println!("the circuit authors no lights");
            return Ok(None);
        };
        let marked = mark_rig_vertices(model, HELD_BACK);
        println!("{marked} circuit vertices lit by its own lights");
        Ok(Some(Self(lights)))
    }

    /// The colour of a marked vertex with `normal`: what `mesh.wesl` computes for a model
    /// with no scale of its own.
    pub fn colour(&self, normal: [f32; 3]) -> [f32; 3] {
        let HullLights {
            ambient,
            direction,
            diffuse,
        } = &self.0;
        let length = normal.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-6);
        let scaled = |c: f32| ((c * 255.0 + 0.5).floor() * 255.0 / 256.0).floor() / 255.0;
        [0, 1, 2].map(|k| {
            let mut sum = scaled(ambient[k]);
            for (towards, colour) in direction.iter().zip(diffuse) {
                let facing: f32 = (0..3).map(|i| normal[i] / length * towards[i]).sum();
                sum += scaled(colour[k]) * facing.max(0.0) * towards[3];
            }
            sum.clamp(0.0, 1.0)
        })
    }

    pub fn rig(&self) -> Rig {
        let three = |v: [f32; 4]| [v[0], v[1], v[2]];
        let lights = &self.0;
        Rig {
            ambient: three(lights.ambient),
            towards: lights.direction.map(three),
            diffuse: lights.diffuse.map(three),
        }
    }
}

/// A marked vertex's `lit`.
pub const MARKED: f32 = HullLights::TRACK_LIT;

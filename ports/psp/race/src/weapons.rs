//! The Rockets and Cannon rounds in flight and the Mines and Bombs laid, as models of their
//! own where the race says they stand (`oag_raceplay`'s `weapon_poses`), moving on the race's
//! clock. The first race takes them from the converter's packs, the second from the disc.

use alloc::vec::Vec;

use glam::{Mat4, Vec3};
use oag_console_pack as pack;
use oag_raceplay::Race;

use crate::scene::Weight;
use crate::{camera, disc, gu, moving, scene};

/// In the order of the models [`seen`] asks the race for.
const NAMES: [&str; 4] = ["rocket", "mine", "bomb", "cannon"];

/// One weapon model in view.
pub struct Standing {
    kind: usize,
    model: Mat4,
}

/// The weapons as one of the two races holds them; a kind that did not load is not drawn.
pub enum Models {
    Packed([Option<scene::Scene>; NAMES.len()]),
    Disc([Option<disc::Circuit>; NAMES.len()]),
}

impl Models {
    /// `weapon-<name>.pack` and `.move`, as `n3ds-packer --psp --weapon` writes them.
    ///
    /// Each file read goes to `files`, which has to live as long as the models.
    pub fn packed(
        video_at: &mut usize,
        files: &mut Vec<Vec<u8>>,
        mut say: impl FnMut(std::string::String),
    ) -> Self {
        Self::Packed(NAMES.map(|name| {
            let file = |extension| std::fs::read(std::format!("weapon-{name}.{extension}"));
            let (Ok(packed), Ok(moves)) = (file("pack"), file("move")) else {
                say(std::format!("no {name} model in the folder: not drawn"));
                return None;
            };
            let source = match pack::read(&packed) {
                Ok(source) if source.psp.geometry.len() == source.draws.len() => source,
                _ => {
                    say(std::format!("weapon-{name}.pack does not read: not drawn"));
                    return None;
                }
            };
            let mut scene = scene::Scene::load(&source, video_at, |_, _| {});
            match moving::Moving::read(&moves, source.draws.len()) {
                Ok(moves) => scene.set_moving(moves),
                Err(error) => {
                    say(std::format!("weapon-{name}.move: {error}: not drawn"));
                    return None;
                }
            }
            // Textures that did not fit in video memory are read from the file.
            files.push(packed);
            Some(scene)
        }))
    }

    /// The models of `title` out of `source`.
    pub fn disc(
        source: &str,
        title: &oag_title::Title,
        mut say: impl FnMut(std::string::String),
    ) -> Self {
        let table = title.weapon_models;
        let entries = [table.rocket, table.mine, table.bomb, table.cannon];
        let mut kinds: [Option<disc::Circuit>; NAMES.len()] = Default::default();
        for (at, entry) in entries.into_iter().enumerate() {
            let Some(entry) = entry else { continue };
            match disc::Circuit::load(source, entry) {
                Ok(model) => kinds[at] = Some(model),
                Err(error) => say(std::format!("{entry}: {error}: not drawn")),
            }
        }
        Self::Disc(kinds)
    }

    /// Places the moving parts of `kind` at `seconds`.
    fn animate(&mut self, kind: usize, seconds: f32) {
        match self {
            Self::Packed(kinds) => {
                if let Some(scene) = &mut kinds[kind] {
                    scene.animate(seconds, u64::MAX);
                }
            }
            Self::Disc(kinds) => {
                if let Some(model) = &mut kinds[kind] {
                    model.animate(seconds, disc::EVERYWHERE);
                }
            }
        }
    }

    /// How far a kind's model reaches from its origin.
    fn reach(&self, kind: usize) -> Option<f32> {
        match self {
            Self::Packed(kinds) => kinds[kind].as_ref().map(|scene| {
                scene
                    .draws
                    .iter()
                    .map(|d| Vec3::from_array(d.centre).length() + d.radius)
                    .fold(0.0, f32::max)
            }),
            Self::Disc(kinds) => kinds[kind].as_ref().map(disc::Circuit::reach),
        }
    }

    /// The models in view.
    pub fn seen(&self, race: &Race, view: &Mat4, tan: (f32, f32)) -> Vec<Standing> {
        let placed = [
            race.rocket_model_matrices(),
            race.mine_model_matrices(),
            race.bomb_model_matrices(),
            race.cannon_round_model_matrices(),
        ];
        let mut seen = Vec::new();
        for (kind, models) in placed.into_iter().enumerate() {
            let Some(reach) = self.reach(kind) else {
                continue;
            };
            seen.extend(models.into_iter().filter_map(|model| {
                let at = model.w_axis.truncate().to_array();
                let stretch = [model.x_axis, model.y_axis, model.z_axis]
                    .map(|axis| axis.truncate().length())
                    .into_iter()
                    .fold(0.0, f32::max);
                camera::sees_in(view, tan.0, tan.1, at, reach * stretch)
                    .then_some(Standing { kind, model })
            }));
        }
        seen
    }

    /// Draws `standing` as [`Self::seen`] lists it, a kind at a time, its moving parts at
    /// `seconds`: a kind with none in view costs nothing.
    pub fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        standing: &[Standing],
        seconds: f32,
        weight: &mut Weight,
    ) {
        let mut placed = None;
        for &Standing { kind, model } in standing {
            if placed.replace(kind) != Some(kind) {
                self.animate(kind, seconds);
            }
            match self {
                Self::Packed(kinds) => {
                    if let Some(scene) = &kinds[kind] {
                        scene.draw(screen, model, |_| true, weight);
                    }
                }
                Self::Disc(kinds) => {
                    if let Some(weapon) = &kinds[kind] {
                        weapon.draw_moving_at(screen, model, weight);
                    }
                }
            }
        }
    }
}

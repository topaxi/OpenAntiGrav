//! The models of the Bomb's and the Plasma's blasts, the Repulsor's ring and the shields, where
//! and how `oag_raceplay`'s `placed::models` says they stand.

use oag_console_pack as pack;
use oag_core::math::Mat4;
use oag_raceplay::Race;
use n3ds_drive::fx::effect_entry;
use oag_raceplay::port_arming::{EffectModel, shield_file};
use oag_raceplay::weapon_fx::placed::models::{self, Standing, Which};

use crate::eyes;
use crate::gpu;
use crate::moving::Moving;
use crate::scene::{Scene, Textures};

struct Model {
    scene: Scene,
    /// How far from its origin it reaches, unscaled.
    reach: f32,
}

pub struct Blasts {
    /// One per [`EffectModel`]; what the data folder has no file of is not drawn.
    effects: [Option<Model>; EffectModel::ALL.len()],
    shells: Vec<Model>,
    /// Each grid slot's shell among them.
    slots: Vec<Option<usize>>,
}

fn load(file: &str) -> Result<Option<Model>, String> {
    let read = |extension| std::fs::read(format!("{file}.{extension}"));
    let (Ok(packed), Ok(moving)) = (read("pack"), read("move")) else {
        return Ok(None);
    };
    let packed = pack::read(&packed).map_err(|e| e.to_string())?;
    let mut scene = Scene::load(&packed)?;
    scene.set_moving(Moving::read(&moving, packed.draws.len())?);
    let reach = packed
        .draws
        .iter()
        .map(|draw| oag_core::math::Vec3::from_array(draw.centre).length() + draw.radius)
        .fold(0.0, f32::max);
    Ok(Some(Model { scene, reach }))
}

impl Blasts {
    /// The models of a race with `weapons`, the shells of `teams` (one a grid slot), `own`
    /// the person's hull file. What the folder lacks is said in `notes`.
    pub fn load(
        weapons: bool,
        title: &oag_title::Title,
        teams: &[String],
        own: Option<&str>,
        notes: &mut Vec<String>,
    ) -> Result<Self, String> {
        let mut effects: [Option<Model>; EffectModel::ALL.len()] = Default::default();
        let mut shells = Vec::new();
        let mut slots = vec![None; teams.len()];
        if !weapons {
            return Ok(Self {
                effects,
                shells,
                slots,
            });
        }
        let mut missing = Vec::new();
        for (model, into) in EffectModel::ALL.into_iter().zip(&mut effects) {
            // A model the title does not name is in no folder of its.
            if effect_entry(model, title).is_none() {
                continue;
            }
            let file = format!("effect-{}", model.name());
            *into = load(&file)?;
            if into.is_none() {
                missing.push(file);
            }
        }
        let mut loaded: Vec<(&str, Option<usize>)> = Vec::new();
        for (team, slot) in teams.iter().zip(&mut slots) {
            if let Some((_, at)) = loaded.iter().find(|(named, _)| named == team) {
                *slot = *at;
                continue;
            }
            let file = shield_file(team, own);
            let at = match load(&file)? {
                Some(model) => {
                    shells.push(model);
                    Some(shells.len() - 1)
                }
                None => {
                    missing.push(file);
                    None
                }
            };
            loaded.push((team, at));
            *slot = at;
        }
        if !missing.is_empty() {
            notes.push(format!(
                "not drawn, not in the data folder (convert the disc again): {}",
                missing.join(", ")
            ));
        }
        Ok(Self {
            effects,
            shells,
            slots,
        })
    }

    /// Where `which` is kept: among the effects' models or the shells.
    fn place_of(&self, which: Which) -> Option<(bool, usize)> {
        match which {
            Which::Effect(model) => Some((false, model as usize)),
            Which::Shell(slot) => Some((true, self.slots.get(slot).copied().flatten()?)),
        }
    }

    fn model(&self, which: Which) -> Option<&Model> {
        match self.place_of(which)? {
            (false, at) => self.effects[at].as_ref(),
            (true, at) => self.shells.get(at),
        }
    }

    fn model_mut(&mut self, which: Which) -> Option<&mut Model> {
        match self.place_of(which)? {
            (false, at) => self.effects[at].as_mut(),
            (true, at) => self.shells.get_mut(at),
        }
    }

    /// The models in view, for [`Self::draw`].
    pub fn seen(&self, race: &Race, view: &Mat4, fov: f32) -> Vec<Standing> {
        models::standing(race, view.inverse())
            .filter(|stood| {
                self.model(stood.which).is_some_and(|model| {
                    let at = stood.place.w_axis.truncate().to_array();
                    eyes::sees_at(view, at, model.reach * models::stretch(stood.place), fov)
                })
            })
            .collect()
    }

    /// What `stood` draws.
    pub fn draws(&self, stood: &Standing) -> &[pack::Draw] {
        self.model(stood.which).map_or(&[], |m| &m.scene.draws)
    }

    /// Draws each at its own clock; `rows` is the eye's matrix for a model matrix. The
    /// clock's matrices go into the command list, so a model drawn twice keeps both.
    /// Leaves the matrix set.
    pub fn draw(
        &mut self,
        screen: &mut gpu::Gpu,
        standing: &[Standing],
        rows: &dyn Fn(Mat4) -> [[f32; 4]; 4],
    ) {
        screen.unlit();
        for stood in standing {
            let Some(model) = self.model_mut(stood.which) else {
                continue;
            };
            let scene = &mut model.scene;
            scene.animate(stood.clock);
            let which: Vec<usize> = (0..scene.draws.len())
                .filter(|&i| !scene.is_hidden(i))
                .collect();
            screen.times(stood.colour);
            screen.matrix(rows(stood.place));
            scene.draw_moving(
                screen,
                &which,
                &|part| rows(stood.place * part),
                &mut Textures::default(),
            );
        }
        screen.times(None);
    }
}

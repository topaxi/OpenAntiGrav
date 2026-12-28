//! The effects a track file places in its scenery (`[[art.effect]]`), playing in bursts on the
//! scenery clock, and the light a burst throws on a craft: one list drives both, so the sparks
//! and the light never run apart.

use oag_core::math::Vec3;
use oag_fx::psys;
use oag_trackfile::art::effect::Effect;

/// What a track file places, and what the host's hull rig leaves its lights.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Setup {
    /// The effects, in file order.
    pub effects: Vec<Effect>,
    /// The directional lights of the hull's rig, `None` where the host title does not light its
    /// hulls from placed lights.
    pub directionals: Option<usize>,
}

/// The effects and which of them play now.
#[derive(Debug, Clone)]
pub(super) struct Bursts {
    setup: Setup,
    playing: Vec<Option<psys::Playing>>,
}

fn plays(effect: &Effect, seconds: f32) -> bool {
    effect.bursts.as_ref().is_none_or(|b| b.plays_at(seconds))
}

impl Bursts {
    pub(super) fn new(setup: Setup) -> Self {
        Self {
            playing: vec![None; setup.effects.len()],
            setup,
        }
    }

    /// Starts and ends the bursts due at `seconds`. What an ended burst has already thrown
    /// falls on.
    pub(super) fn step(&mut self, stage: &mut psys::Stage, effects: &psys::Library, seconds: f32) {
        for (placed, playing) in self.setup.effects.iter().zip(&mut self.playing) {
            match (plays(placed, seconds), *playing) {
                (true, None) => {
                    let Some(effect) = effects.get(&placed.name) else {
                        continue;
                    };
                    *playing = stage.attach(effect, Vec3::from(placed.position), super::SEVERITY);
                    if let Some(handle) = playing {
                        stage.orient(*handle, Vec3::from(placed.up));
                    }
                }
                (false, Some(handle)) => {
                    stage.release(handle);
                    *playing = None;
                }
                _ => {}
            }
        }
    }

    /// The light of the burst that plays at `seconds`, as the hull's rig takes a placed one.
    #[cfg(feature = "view")]
    pub(super) fn light(
        &self,
        seconds: f32,
    ) -> Option<oag_mesh_render::mesh_render::HullPointLights> {
        use oag_vex::world_lights::{PlacedLight, WorldLight};
        let directionals = self.setup.directionals?;
        let lit: Vec<PlacedLight> = self
            .setup
            .effects
            .iter()
            .filter(|effect| plays(effect, seconds))
            .filter_map(|effect| {
                let light = effect.light?;
                Some(PlacedLight::fixed(WorldLight {
                    position: effect.position,
                    colour: light.colour,
                    inner_radius: light.inner,
                    outer_radius: light.outer,
                    cone: None,
                }))
            })
            .collect();
        (!lit.is_empty())
            .then(|| oag_mesh_render::mesh_render::HullPointLights::from_lights(lit, directionals))
    }
}

//! What each craft stands in: `oag_raceplay::craft_light`, the rule the desktop and the PSP
//! light by too, turned into the craft's space for the vertex shader's four lights
//! (`docs/ghidra/functions/psp-pulse-usa/scene-light.md`).

use oag_core::math::Mat4;
use oag_raceplay::Race;
use oag_raceplay::craft_light::{self, HullRig};

use crate::gpu::Lights;

/// The colour of the extra pass on the craft in `slot` (`HullPointLights::shine_colour`).
pub fn shine(
    rig: &HullRig,
    race: &Race,
    slot: usize,
    before: Option<usize>,
    model: Mat4,
) -> [f32; 3] {
    let at = model.w_axis.truncate();
    let scale = craft_light::light_scale(&race.core, slot, at, before).unwrap_or([255; 4]);
    let clock = race.core.sim.world.tick as f32 * n3ds_drive::TICK_SECONDS as f32;
    rig.points.shine_colour(at.to_array(), clock, scale)
}

/// The lights on the craft in `slot`, whose model matrix is `model`; `before` is
/// [`craft_light::located`]'s answer for it.
pub fn craft(
    rig: &HullRig,
    race: &Race,
    slot: usize,
    before: Option<usize>,
    model: Mat4,
) -> Lights {
    let at = model.w_axis.truncate();
    let scale = craft_light::light_scale(&race.core, slot, at, before).unwrap_or([255; 4]);
    let clock = race.core.sim.world.tick as f32 * n3ds_drive::TICK_SECONDS as f32;
    let lit = rig.craft_light(scale, at.to_array(), clock);
    let axes = [model.x_axis, model.y_axis, model.z_axis].map(|a| a.truncate().normalize_or_zero());
    Lights {
        tinted: false,
        ambient: lit.ambient,
        // The slots past the lit ones are black.
        towards: lit.lights.map(|light| {
            let towards = oag_core::math::Vec3::from_array(light.towards);
            axes.map(|axis| axis.dot(towards))
        }),
        diffuse: lit.lights.map(|light| light.colour),
    }
}

//! What each craft stands in: the circuit's own lights (`n3ds-packer`), dimmed by the
//! light scale the path carries under the craft, as the original dims them in a tunnel, and
//! turned into the craft's space (`docs/ghidra/functions/psp-pulse-usa/scene-light.md`).
//!
//! The circuit's point and spot lights are not here: none reaches a craft on a circuit
//! with three directional lights but three circuits' grids.

use oag_console_pack::moving::Rig;
use oag_core::math::{Mat4, Vec3};
use oag_gameplay::MAX_SHIPS;
use oag_raceplay::Race;

use crate::gpu::Lights;

/// Where each craft stands on the course before the first tick has said: a search of the
/// whole course, too dear for every frame.
pub fn located(race: &Race) -> [Option<usize>; MAX_SHIPS] {
    core::array::from_fn(|slot| {
        let ship = &race.core.sim.world.ships[slot].physics;
        let course = race.core.sim.course()?;
        Some(course.locate(ship.body.position, None)?.index)
    })
}

/// The lights on the craft in `slot`, whose model matrix is `model`; `before` is
/// [`located`]'s answer for it.
pub fn craft(rig: &Rig, race: &Race, slot: usize, before: Option<usize>, model: Mat4) -> Lights {
    let [ambient_scale, directional_scale] = scale(race, slot, before, model.w_axis.truncate());
    // The rig holds the bare colour bytes; the original shifts each by the scale.
    let scaled = |colour: [f32; 3], scale: u8| {
        colour.map(|c| {
            let byte = (c * 255.0 + 0.5) as u32;
            ((byte * u32::from(scale)) >> 8) as f32 / 255.0
        })
    };
    let axes = [model.x_axis, model.y_axis, model.z_axis].map(|a| a.truncate().normalize_or_zero());
    Lights {
        tinted: false,
        ambient: scaled(rig.ambient, ambient_scale),
        towards: rig.towards.map(|towards| {
            let towards = Vec3::from_array(towards);
            axes.map(|axis| axis.dot(towards))
        }),
        diffuse: rig.diffuse.map(|colour| scaled(colour, directional_scale)),
    }
}

/// The ambient and directional scale bytes under the craft, `255` for one the course has
/// not located (`oag_raceplay`'s `ship_hull_scale`, which only its renderer half carries).
fn scale(race: &Race, slot: usize, before: Option<usize>, at: Vec3) -> [u8; 2] {
    let under = || {
        let course = race.core.sim.course()?;
        let index = match race.core.sim.world.ships[slot].standing.course_index {
            Some(index) => index as usize,
            None => before?,
        };
        course.light_scale_at(index, at)
    };
    under().map_or([255; 2], |[ambient, directional, ..]| {
        [ambient, directional]
    })
}

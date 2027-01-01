//! A craft's lights on the GE's four: `oag_raceplay::craft_light` computes them, the chip
//! multiplies them with its normals
//! (`docs/ghidra/functions/psp-pulse-usa/scene-light.md`, "The GE light list").

use oag_raceplay::craft_light::CraftLight;
use psp::sys::{self, GuState, LightComponent, LightType, ScePspFVector3};

const LIGHTS: [GuState; 4] = [
    GuState::Light0,
    GuState::Light1,
    GuState::Light2,
    GuState::Light3,
];

/// The material of a lit hull's vertices, which the lit colour replaces.
pub const MATERIAL: u32 = 0xffff_ffff;

/// Sets the lights of one craft. Lighting itself stays off until [`lit`].
///
/// # Safety
///
/// Inside a frame.
#[inline(never)]
pub unsafe fn set(light: &CraftLight) {
    for (at, state) in LIGHTS.into_iter().enumerate() {
        // SAFETY: the caller's; every pointer is to a local read at once.
        unsafe {
            let Some(one) = light.lit().get(at) else {
                sys::sceGuDisable(state);
                continue;
            };
            sys::sceGuEnable(state);
            let [x, y, z] = one.towards;
            sys::sceGuLight(
                at as i32,
                LightType::Directional,
                LightComponent::DIFFUSE,
                &ScePspFVector3 { x, y, z },
            );
            sys::sceGuLightColor(at as i32, LightComponent::DIFFUSE, abgr(one.colour));
        }
    }
    // SAFETY: the caller's.
    unsafe { sys::sceGuAmbient(0xff00_0000 | abgr(light.ambient)) };
}

/// Turns the chip's lighting on or off for the draws that follow.
///
/// # Safety
///
/// Inside a frame.
pub unsafe fn lit(on: bool) {
    // SAFETY: the caller's.
    unsafe {
        if on {
            sys::sceGuEnable(GuState::Lighting);
        } else {
            sys::sceGuDisable(GuState::Lighting);
        }
    }
}

fn abgr(colour: [f32; 3]) -> u32 {
    let [r, g, b] = colour.map(|c| (c * 255.0 + 0.5) as u32 & 0xff);
    r | g << 8 | b << 16
}

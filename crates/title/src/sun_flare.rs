//! The 2048-lineage sun lens flare (`LensFlare.cpp`): a glow, ten three-quad rings with a
//! chromatic split, and on 2048 an H ray or a six-ray fan, drawn where a circuit's
//! `.EnvSettings` sets `Lighting.Use Lens Flare`
//! (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`).
//!
//! A second law beside Pure's ([`crate::effects::Looks::lens_flare`]): the ring table, the
//! `acos^4` visibility and the trigger differ, so neither switches the other on. 2048 and Omega
//! share the law and differ in how the sun's occlusion is found and where it enters, which is
//! what [`Occlusion`] carries.

use crate::effects::Origin;

/// One title's sun flare: where its textures are and how its occlusion works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunFlare {
    /// The 2x2 atlas of the glow, the rings and the sun disc (`LensflareComponents_256x256`).
    pub atlas: &'static str,
    /// The grey ray strip the six-ray fan samples (`LensflareComponents_Rays`).
    pub rays: &'static str,
    /// The blue ray the H ray samples (`LensflareComponent_Ray2`).
    pub h_ray: &'static str,
    /// How the sun's occlusion is found.
    pub occlusion: Occlusion,
    /// Whether the title reads the five keys Omega adds (`Lens Flare Scale`, `Sun Scale`,
    /// `Brightness`, `Sun Brightness`, `Flicker`); without them the executable's own values hold.
    pub authored_scale: bool,
    /// Whether the title reads `Use Lens Flare H Ray` and draws the H ray (flag set) or the
    /// six-ray fan (flag clear). Omega authors the keys and never reads them.
    pub reads_h_ray: bool,
    /// Where this entry came from.
    pub origin: Origin,
}

/// How a title finds how much of the sun is hidden.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Occlusion {
    /// Omega: the scene's depth in a cone round the sun, weighted by a mask texture and
    /// averaged into one term that multiplies every flare fragment's RGB.
    Cone {
        /// The mask (`Data/tex/SunMask.gnf`), played from the disc.
        mask: &'static str,
        /// The cone's half-angle, radians.
        half_angle: f32,
        /// The `Scale` program's constant, the mask mean's normaliser.
        scale: f32,
        /// What the reduce adds to the scaled mean: the stale `Texture1` sample.
        stale: f32,
    },
    /// 2048: the visible fraction of a primitive out along the sun direction, smoothed per
    /// frame, folded into the alpha base and gating the H ray and the fan.
    Query {
        /// The primitive's distance from the camera along the sun direction.
        distance: f32,
        /// The primitive's size.
        size: f32,
    },
}

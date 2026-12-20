/// A second fog, taken in place of `mesh_render::Fog` by the vertices that carry
/// [`slots::ZONE_TRACK`](super::slots::ZONE_TRACK): the Zone stage's `Lighting.Track Fog
/// colour` and `density` on HD's track-flagged chunks, under HD's curve
/// `exp(-(density * view_depth)^2)` (`docs/ghidra/functions/ps3-hdfury-eu/zone-plain-chunks.md`,
/// "The fog pick"), and Pure's underwater fog on its flagged batches, under the GE's linear ramp
/// (`docs/rendering/water.md`, "Pure: the underwater fog").
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TrackFog {
    /// Fog colour, as the stage authors it.
    pub colour: [f32; 3],
    /// The fog coefficient.
    pub density: f32,
    /// `1.0` where there is a second fog, `0.0` where the flagged vertices keep `mesh_render::Fog`.
    pub authored: f32,
    /// `1.0` for the linear ramp from [`Self::near`] to [`Self::far`] over distance to the eye,
    /// `0.0` for HD's curve over [`Self::density`].
    pub linear: f32,
    /// Distance at which a linear ramp starts.
    pub near: f32,
    /// Distance at which a linear ramp is total.
    pub far: f32,
}

impl TrackFog {
    /// No second fog: the flagged vertices take the scene's `mesh_render::Fog`.
    pub const NONE: Self = Self {
        colour: [0.0; 3],
        density: 0.0,
        authored: 0.0,
        linear: 0.0,
        near: 0.0,
        far: 0.0,
    };

    /// The stage's Track fog.
    #[must_use]
    pub const fn authored(colour: [f32; 3], density: f32) -> Self {
        Self {
            colour,
            density,
            authored: 1.0,
            linear: 0.0,
            near: 0.0,
            far: 0.0,
        }
    }

    /// A linear ramp from `near` to `far`.
    #[must_use]
    pub const fn linear(colour: [f32; 3], near: f32, far: f32) -> Self {
        Self {
            colour,
            density: 0.0,
            authored: 1.0,
            linear: 1.0,
            near,
            far,
        }
    }

    /// This fog towards black, for an additive pass that fades out with distance
    /// rather than into a colour.
    #[must_use]
    pub const fn to_black(self) -> Self {
        Self {
            colour: [0.0; 3],
            ..self
        }
    }
}

//! How a Zone stage change sweeps the world on a title whose transition has
//! been read out of its executable.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`.

/// How a Zone stage change reaches the world on a title whose transition is
/// read: a sphere growing out of the local craft, repainting stage `n - 1`
/// into stage `n` as it passes, beside a colour weight that ramps the rest of
/// the palette (fog, light rig) over the same period.
///
/// # What this is, recovered rather than chosen
///
/// Wipeout HD/Fury's `Environment_UpdateStageBlend` (`0x003da540`,
/// `ps3-hdfury-eu`) keeps four floats per entity beside the stage indices:
/// the sphere radius, its speed, its acceleration and the colour weight. On
/// the frame a stage commits it writes `radius = 0.1`, `speed = start speed`
/// and `weight = 0`; on every later frame, while the game is not paused, it
/// runs `radius += speed` (only while `radius < radius cap`), `speed +=
/// acceleration` and `weight += weight step` (clamped at `1.0`). Per call and
/// never against a timestep. The shader then selects the new stage's colours
/// inside the sphere and the old stage's outside it, with the sphere
/// re-centred on the local craft's position every frame.
///
/// Read statically from the instruction stream and the `.data` image, then
/// reproduced live on RPCS3 at two independent frame counts, to the tenth - see
/// `docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md`,
/// passes thirty and thirty-one. The two schema keys that would author the
/// speed and acceleration (`Transition start speed`, `Transition
/// acceleration`) are developer-only and unauthored on the shipped disc, so
/// the `.data` defaults are what every player saw.
///
/// # Why this is an axis
///
/// 2048's `Zone_UpdateStage` (`0x81044cfc`) runs the same shape on its native
/// circuits with its own numbers: a radius from `0.5` at speed `5` gaining
/// `100` a second until `5000`, a colour weight that follows the radius, and a
/// second, shorter wave every five seconds ([`ZonePulse`]). HD's circuits on
/// 2048 keep HD's (`docs/rendering/2048-zone-growing.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneTransition {
    /// The radius the sphere starts at on the frame a stage commits.
    pub start_radius: f32,
    /// What the sphere grows by on the first frame after the commit.
    pub start_speed: f32,
    /// What the growth itself gains every frame.
    pub acceleration: f32,
    /// Where the radius stops growing. The original tests `radius < cap`
    /// before adding, so it parks one step past this; the difference is one
    /// frame's growth at the end of a ten-second sweep.
    pub radius_cap: f32,
    /// How the colour weight climbs from `0` at the commit to a clamp at `1.0`.
    pub weight: ZoneWeight,
    /// The wave that runs between stage changes, `None` where the title has none.
    pub pulse: Option<ZonePulse>,
}

/// What drives [`ZoneTransition`]'s colour weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ZoneWeight {
    /// This much more every frame: HD/Fury's `0.01`.
    PerFrame(f32),
    /// The sphere's radius times this: 2048's `min(radius * 0.0002, 1)`
    /// (`0x816c6bc8`, written by `Zone_UpdateStage`).
    OfRadius(f32),
}

/// 2048's pulse: the same sphere on the same growth, repainting no stage, every
/// [`Self::every_seconds`] while no stage wave runs (`Zone_UpdateStage`'s cue `ZONE_Pulse`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZonePulse {
    /// A pulse starts when the whole seconds into the zone, divided by this, step: within each
    /// zone and at each zone's start.
    pub every_seconds: f32,
    /// The radius the pulse has faded out at.
    pub fade_radius: f32,
    /// The cue the title posts as a stage wave starts, by its name in the Zone ship bank.
    pub wave_cue: &'static str,
    /// The cue it posts as a pulse starts.
    pub pulse_cue: &'static str,
    /// Whether a race opens with a wave from stage `0` into the grid's stage, posting
    /// [`Self::wave_cue`], with no pulse while it runs (`zone-paint.md`, "The race start").
    pub opens_with_wave: bool,
}

impl ZonePulse {
    /// Which pulse the clock is in, counting from the start of the zone: a pulse starts when
    /// this steps.
    #[must_use]
    pub fn count(&self, seconds_into_zone: f32) -> f32 {
        (seconds_into_zone / self.every_seconds).floor()
    }
}

impl ZoneTransition {
    /// The sphere's radius `frames` frames after a commit, in the closed form
    /// of the per-frame advance above: `start_radius + start_speed * k +
    /// acceleration * k * (k - 1) / 2`, capped.
    ///
    /// With HD/Fury's numbers that is `0.1 + 0.5k + 0.05k(k - 1)`: `164.4` at
    /// `k = 53` and `3288.7` at `k = 252`, both read live off the running
    /// game. The cap is applied to the closed form rather than reproducing the
    /// one-step overshoot the iterated original ends on.
    #[must_use]
    pub fn radius_after(&self, frames: u32) -> f32 {
        let k = frames as f32;
        let radius =
            self.start_radius + self.start_speed * k + self.acceleration * k * (k - 1.0) / 2.0;
        radius.min(self.radius_cap)
    }

    /// The colour weight `frames` frames after a commit, clamped at `1.0`. The new
    /// stage's own share of the palette cross-fade.
    #[must_use]
    pub fn weight_after(&self, frames: u32) -> f32 {
        match self.weight {
            ZoneWeight::PerFrame(step) => (step * frames as f32).min(1.0),
            ZoneWeight::OfRadius(scale) => (scale * self.radius_after(frames)).min(1.0),
        }
    }
}

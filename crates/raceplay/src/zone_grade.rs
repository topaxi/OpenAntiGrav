//! The Zone colour grade: which stage of the `.effectSettings` ladder applies,
//! and what that stage does to the circuit's fog and light rig.
//!
//! # What this is
//!
//! A Zone race escalates. The disc's own `MSC_EVENT_ZONE` text says the top
//! speed rises every ten seconds, and both titles that ship an
//! `.effectSettings` table ship it so the *look* rises with the speed: one
//! full palette per speed class, layered over whichever circuit is racing.
//! [`oag_tables::effectsettings`] reads the file; this is where a stage of it
//! reaches the renderer, on the same path
//! `crate::load::environment::envsettings_fog` already drives from a
//! circuit's own `.envsettings`.
//!
//! # What is recovered and what is not
//!
//! **Recovered (confidence 80-85)**: the runtime shape. HD/Fury keeps a
//! two-entry array whose entry holds a *current* stage at `+0x00`, a
//! *requested* stage at `+0x04` and a blend weight at `+0x18`, and
//! `Environment_UpdateStageBlend` (`0x003da540`, `ps3-hdfury-eu`) is a
//! request/commit pair: when the two indices differ it draws a transition
//! effect, copies `+0x04` into `+0x00` and zeroes the weight. Two independent
//! sites then cross-fade stage `n` against stage `n - 1`, saturating at zero.
//! [`StageBlend`] is those three fields; the sphere the same entry advances
//! beside them is [`Wavefront`]. See
//! `docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md`.
//!
//! **Recovered on both 2048 and HD/Fury: the trigger.** 2048's Zone HUD widget
//! (`Hud_UpdateZoneSpeedClassWidget`, `0x81197d6c`) walks a seventeen-record
//! table of descending **zone-number** thresholds and writes the matched
//! record's index into the per-craft field `Zone_UpdateStage` (`0x81044cfc`)
//! reads, clamps to the table's last row and shows. That table was read out of
//! the executable at `0x8151faf8` this session and is
//! [`oag_title::ZoneStages`]; [`ZoneGrade::show_zone`] is `Zone_UpdateStage`'s
//! own arithmetic, and a 2048 Zone race in this engine now escalates on it.
//! The bands are wide - `0`-`1`, `2`-`8`, `9`-`16`, `17`-`32`, `33`-`39`, then
//! every five to `90` - so the grade steps every few zones rather than every
//! zone.
//!
//! **HD/Fury's own writer of `craftArray[n]->+0x640` was found too, on the
//! same search that recovered its HUD's speed-class table.**
//! `Hud_UpdateZoneSpeedClass` (`0x00049718`) - the function that names the
//! current speed class beside the zone number - walks a fourteen-record
//! `{ u32 zoneThreshold, u32 stringIdPointer }` table
//! (`g_ZoneSpeedClassTable`, `0x00860d44`) and its last instruction is
//! `stw r3, 0x640(r29)`, exactly the field `Environment_UpdateStageBlend`
//! (`0x003da540`) reads on every mode but the three it special-cases (mode
//! `0xe`, which turned out to be *Detonator* rather than Zone, and modes
//! `0xd`/`0x15`, which take a per-viewport entry instead). So HD has the same
//! architecture 2048 does: the HUD widget drives the grade. This is
//! [`oag_title::ZoneStages`] again, HD's own fourteen-record table rather than
//! 2048's seventeen; [`oag_title::RaceDefaults::zone_stages`] is filled in for
//! HD/Fury, and a Zone race on it escalates the same way 2048's does. Full
//! evidence, the three checks against the running game and the reproduce
//! script are in
//! `docs/ghidra/functions/ps3-hdfury-eu/zone-speed-class-table.md`; a
//! 40,000-tick capture confirms the grade actually steps rung for rung in a
//! long race (`docs/formats/psp-audio.md`'s "the two ladders can overlap"
//! section links the same finding from the announcer side).
//!
//! **The transition itself is recovered on HD/Fury and unread on 2048.** A
//! Zone stage change on HD is not a cross-fade in colour space: it is a sphere
//! centred on the local craft whose radius grows every frame, the new stage's
//! colours inside it and the previous stage's outside, beside a colour weight
//! that ramps the fog and rig over a hundred frames. Every number of it is the
//! executable's own - [`oag_hd::race::ZONE_TRANSITION`], read at instruction
//! level and reproduced live on RPCS3 to the tenth - and [`ZoneGrade::follow`]
//! is where it reaches the renderer. 2048 fades the current stage toward the
//! *next* one by a factor (`DAT_816c6bc8`) nothing traced writes, so that
//! title carries no [`oag_title::ZoneTransition`] and [`ZoneGrade::show_zone`]
//! leaves its weight at rest: the stage changes cleanly rather than easing.
//! That is an absence, not a snap chosen for looks.

use std::sync::Arc;

use oag_mesh::mesh::ModelTexture;

use oag_mesh_render::mesh_render;
use oag_tables::effectsettings::{EffectSettings, StagePalette};

/// The two stage indices HD/Fury's own runtime keeps per entity, and the
/// colour weight beside them.
///
/// Named for what the traced code does with them rather than for their
/// offsets: `+0x00` is the stage being shown, `+0x04` the stage asked for, and
/// `+0x18` the weight the cross-fade runs at. The same entry also holds the
/// transition sphere's radius (`+0x08`), speed (`+0x10`) and acceleration
/// (`+0x14`); those are [`Wavefront`]'s, derived per frame rather than stored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageBlend {
    /// `+0x00`: the stage currently applied.
    pub current: u32,
    /// `+0x04`: the stage asked for, committed into [`Self::current`] by
    /// [`ZoneGrade::commit`] when the two differ.
    pub requested: u32,
    /// `+0x18`: the current stage's own share of the cross-fade, `1.0` for the
    /// current stage alone and `0.0` for the stage before it - the convention
    /// [`oag_tables::effectsettings::cross_fade_rgba8`] documents.
    ///
    /// **The direction is answered.** The commit writes `+0x18 =
    /// 0` and every later frame adds `0.01f` to it until it clamps at `1.0`
    /// (`Environment_UpdateStageBlend`, `0x003dd398`; reproduced live), so
    /// the weight is the *new* stage's share, rising from nothing on the
    /// commit frame to the whole palette a hundred frames later. The half of
    /// `cross_fade_rgba8`'s recovered doc that reads `1.0` "at the moment a
    /// stage becomes current" was the stale one. On a title with a read
    /// transition [`ZoneGrade::follow`] derives this every frame; on one
    /// without, it rests at `1.0`.
    pub weight: f32,
}

impl Default for StageBlend {
    /// Stage zero, fully applied, nothing pending - the state HD's own loader
    /// leaves behind, since `Environment_LoadStageTextures` resets `+0x00` to
    /// `0` unconditionally on every load.
    fn default() -> Self {
        Self {
            current: 0,
            requested: 0,
            weight: 1.0,
        }
    }
}

/// Where the stage-transition sphere is this frame: what is outside it, how
/// far it has grown, and what it is centred on.
///
/// **Derived from the race's own zone clock, never counted.** HD/Fury keeps
/// these as per-entity fields it advances once a frame; this port has no
/// per-frame hook that every path shares - a `--screenshot` capture builds
/// its scene after the whole tick loop has run - so instead
/// [`ZoneGrade::follow`] computes the frame count from the zone the stage
/// stepped at and the time since, both of which `World` already carries. The
/// result is the same on the windowed loop, the capture's single sync and a
/// paused race, and adds nothing to `World`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wavefront {
    /// The stage outside the sphere - the one that was showing before the
    /// last step. Equal to [`StageBlend::current`] when no transition is in
    /// flight, which makes the shader's sphere test a no-op.
    pub previous: u32,
    /// Frames since the stage stepped - `k` in `r_k = 0.1 + 0.5k +
    /// 0.05k(k - 1)`. Saturated at [`u32::MAX`] once a transition is
    /// settled.
    pub frames: u32,
    /// The sphere's centre: the local craft's world position, re-read every
    /// frame the way `Scene_PrepareFrame` (`0x003ad8dc`) rewrites
    /// `zoneOrigin` from the craft's transform. Measured live, 92: the
    /// pointer was the player's own craft on 210 of 210 frames and moved on
    /// 207 of 207 consecutive pairs.
    pub origin: [f32; 3],
    /// The sphere's radius this frame by the title's law, in whatever unit
    /// the world is drawn in - see [`oag_hd::race::ZONE_TRANSITION`] for
    /// the one thing about it not measured. Zero on a title with no read
    /// transition.
    pub radius: f32,
}

impl Wavefront {
    /// No transition in flight: `previous == current`, at the cap.
    fn settled(current: u32, radius: f32) -> Self {
        Self {
            previous: current,
            frames: u32::MAX,
            origin: [0.0; 3],
            radius,
        }
    }
}

/// The up bias the glow shader carries, HD's: [`mesh_render::Zone::surface_light_cut`]'s `.z`
/// is a title's distance from it.
const HD_GLOW_UP_BIAS: f32 = 0.5;

/// A title's stage table, plus which stage of it is showing.
#[derive(Debug, Clone)]
pub struct ZoneGrade {
    /// The parsed file, kept whole rather than reduced to the palettes: the
    /// stage *names* are what a report says, and the keys this build does not
    /// draw are still readable rather than dropped on load.
    table: EffectSettings,
    /// The archive entry it was read from, for the load report.
    entry: String,
    /// The highest stage the file names, which is what a request is clamped
    /// to. HD's own runtime clamps too - 2048's `Zone_UpdateStage` clamps to
    /// `0xc`, an exact match against its own thirteen-stage table.
    last_stage: u32,
    /// Which stage applies. See [`StageBlend`].
    blend: StageBlend,
    /// How this title turns a zone number into a stage, where that is
    /// recovered. `None` on every title but 2048 - see the module docs.
    stages: Option<&'static oag_title::ZoneStages>,
    /// How a stage step sweeps the world on this title, where that is read.
    /// `None` on every title but HD/Fury - see [`oag_title::ZoneTransition`]
    /// and [`Self::with_transition`].
    transition: Option<&'static oag_title::ZoneTransition>,
    /// The title's fallback, where the circuit ships no table of its own and the title-wide
    /// one graded it. See [`Self::fallback`].
    fallback: Option<&'static oag_title::ZoneFallback>,
    /// Where the transition sphere is this frame. See [`Wavefront`] and
    /// [`Self::follow`].
    wavefront: Wavefront,
    /// Frames since a pulse started, where one is running ([`oag_title::ZonePulse`]).
    pulse: Option<u32>,
    /// The last step of the zone the bloom answered ([`Self::composite`]).
    burst: Option<crate::zone_composite::Burst>,
    /// The "track" set's per-stage texture, one slot per stage, in stage
    /// order. Empty on a title with no located set, and `None` in any slot
    /// whose entry did not decode. See [`Self::stage_art`].
    ///
    /// Positional and never compacted, for the same reason
    /// [`oag_mesh::mesh::TextureSlots`] is: the index *is* the stage number,
    /// so dropping a slot that failed to decode would silently re-map every
    /// stage above it.
    art: oag_mesh::mesh::TextureSlots,
    /// The "general" set's per-stage texture, `zoneMode<n>.gtf`, on the same
    /// terms as [`Self::art`]. The one a chunk without the track bit samples
    /// - see [`Self::stage_art_pair`].
    scene_art: oag_mesh::mesh::TextureSlots,
    /// Set by [`Self::pin_stage`]: once true, [`Self::show_zone`] is a no-op
    /// for the rest of this grade's life, so `--zone-stage` wins over the
    /// title's own ladder instead of being overwritten by it on the next
    /// frame that steps the zone counter. See [`Self::pin_stage`].
    pinned: bool,
    /// The race runs on one of the title's Zone arenas, whose materials
    /// compile the aniso shape. See [`Self::with_arena`].
    arena: bool,
    /// Every chunk of the frame is lit by the stage's ambient and sun alone. See
    /// [`Self::with_stage_light`].
    stage_lit: bool,
    /// The ambient and sun scales [`Self::with_stage_light`] took.
    surface_scales: [f32; 2],
    /// The scale on `Track.Base Colour Highlight` that makes every craft hull's probe gain.
    /// See [`Self::with_hull_probe_tint`].
    hull_probe_tint_scale: Option<f32>,
    /// The stage is a lap counter's ([`Self::show_stage`]), not a zone ladder's: a
    /// Detonator race. See [`Self::with_lap_stages`].
    lap_stages: bool,
    /// The near plane the visualiser glow's depth factor is built from; `0.0` keeps the
    /// renderer's own window depth. See [`Self::with_glow_window_near`].
    glow_window_near: f32,
    /// The visualiser strip is sRGB-decoded on fetch. See [`Self::with_glow_vis_srgb`].
    glow_vis_srgb: bool,
    /// The glow's up bias. See [`Self::with_glow_up_bias`].
    glow_up_bias: f32,
    /// Whether a track chunk takes the stage's Track fog ([`oag_title::ZoneFrame::track_fog`]).
    track_fog: bool,
}

impl ZoneGrade {
    /// Builds a grade over a parsed table, or `None` for a file that names no
    /// stage at all - which would be a table with nothing to select.
    #[must_use]
    pub fn new(
        entry: String,
        table: EffectSettings,
        stages: Option<&'static oag_title::ZoneStages>,
        art: oag_mesh::mesh::TextureSlots,
        scene_art: oag_mesh::mesh::TextureSlots,
    ) -> Option<Self> {
        let last_stage = *table.stages.keys().next_back()?;
        Some(Self {
            table,
            entry,
            last_stage,
            blend: StageBlend::default(),
            stages,
            transition: None,
            fallback: None,
            wavefront: Wavefront::settled(0, 0.0),
            pulse: None,
            burst: None,
            art,
            scene_art,
            pinned: false,
            lap_stages: false,
            arena: false,
            stage_lit: false,
            surface_scales: [1.0; 2],
            glow_window_near: 0.0,
            glow_vis_srgb: false,
            glow_up_bias: HD_GLOW_UP_BIAS,
            track_fog: false,
            hull_probe_tint_scale: None,
        })
    }

    /// Marks this grade as the title-wide table of `fallback`.
    #[must_use]
    pub fn with_fallback(mut self, fallback: Option<&'static oag_title::ZoneFallback>) -> Self {
        self.fallback = fallback;
        self
    }

    /// The title's fallback where this circuit is graded by it, `None` for a circuit that keeps
    /// its own table.
    #[must_use]
    pub fn fallback(&self) -> Option<&'static oag_title::ZoneFallback> {
        self.fallback
    }

    /// Gives this grade the title's stage-transition law, where the title
    /// has one read. See [`oag_title::RaceDefaults::zone_transition`].
    ///
    /// Without one, a stage step shows the new stage whole on the frame it
    /// steps, which is what the ladder did before any transition was
    /// recovered and remains what 2048 gets.
    #[must_use]
    pub fn with_transition(
        mut self,
        transition: Option<&'static oag_title::ZoneTransition>,
    ) -> Self {
        self.transition = transition;
        self.wavefront = Wavefront::settled(self.blend.current, self.settled_radius());
        self
    }

    /// Marks the race as running on one of the title's Zone arenas.
    ///
    /// HD's four `zone_N` circuits are the only environments whose materials
    /// compile the aniso Zone shader (all 25 of their materials carry
    /// `zoneAnisoPalette`, none `zoneBaseInner`; every racing circuit's carry the
    /// reverse), and the same four take `zonemodedlc3.effectsettings`, the table
    /// that authors the ramps' keys. See
    /// `docs/ghidra/functions/ps3-hdfury-eu/zone-palette-textures.md`, "The port".
    #[must_use]
    pub fn with_arena(mut self, arena: bool) -> Self {
        self.arena = arena;
        self
    }

    /// Whether [`Self::zone_uniform`] is enabled and stage-lit on every stage this grade can
    /// show: the title lights by the stage alone, and every stage up to the last has the
    /// palette and the track art without which the uniform falls back to off. What a pipeline
    /// built against the stage light needs for the whole race.
    #[must_use]
    pub fn lights_every_stage(&self) -> bool {
        self.stage_lit
            && self.table.zone_uv_scale().is_some()
            && (0..=self.last_stage).all(|stage| {
                self.table
                    .stage_palette(stage)
                    .is_some_and(|palette| palette.track_texture_colour.is_some())
                    && self.art_at(stage).is_some()
            })
    }

    /// The title's Zone frame lights every chunk by the stage's ambient and sun alone, with no
    /// lightmap or baked vertex light ([`oag_title::ZoneFrame::lit_by_stage_alone`]), by these
    /// scales of the two ([`oag_title::ZoneFrame::surface_ambient_scale`],
    /// [`oag_title::ZoneFrame::surface_sun_scale`]); `None` where it does not.
    #[must_use]
    pub fn with_stage_light(mut self, scales: Option<[f32; 2]>) -> Self {
        self.stage_lit = scales.is_some();
        self.surface_scales = scales.unwrap_or([1.0; 2]);
        self
    }

    /// Whether a track chunk takes the stage's Track fog ([`oag_title::ZoneFrame::track_fog`]).
    #[must_use]
    pub fn with_track_fog(mut self, on: bool) -> Self {
        self.track_fog = on;
        self
    }

    /// The original's near plane for the visualiser glow's `1 - windowDepth` factor
    /// ([`oag_title::ZoneFrame::glow_window_near`]); `0.0` leaves it the renderer's window depth.
    #[must_use]
    pub fn with_glow_window_near(mut self, near: f32) -> Self {
        self.glow_window_near = near;
        self
    }

    /// The visualiser strip is decoded on fetch ([`oag_title::ZoneFrame::glow_vis_srgb`]).
    #[must_use]
    pub fn with_glow_vis_srgb(mut self, on: bool) -> Self {
        self.glow_vis_srgb = on;
        self
    }

    /// What the glow's up factor takes off the normal's height
    /// ([`oag_title::ZoneFrame::glow_up_bias`]); a title with no Zone frame keeps
    /// [`HD_GLOW_UP_BIAS`].
    #[must_use]
    pub fn with_glow_up_bias(mut self, bias: f32) -> Self {
        self.glow_up_bias = bias;
        self
    }

    /// Whether, and by what scale, the showing stage's `Track.Base Colour Highlight` is the
    /// probe gain every craft hull takes ([`oag_title::ZoneFrame::hull_probe_tint_scale`]).
    #[must_use]
    pub fn with_hull_probe_tint(mut self, scale: Option<f32>) -> Self {
        self.hull_probe_tint_scale = scale;
        self
    }

    /// Marks the stage as a lap counter's, driven by [`Self::show_stage`]: a Detonator race.
    #[must_use]
    pub fn with_lap_stages(mut self) -> Self {
        self.lap_stages = true;
        self
    }

    /// The four `zoneAnisoPalette` ramps and their powers at the showing stage:
    /// Scene and Track at stage `n` (inner) and `max(n - 1, 0)` (outer), as
    /// `Environment_UpdateStageBlend` builds them on a commit. A group whose
    /// stage does not author every key carries a zero ramp, which adds nothing.
    fn aniso(&self) -> ([f32; 4], [mesh_render::ZoneRamp; 4]) {
        use oag_tables::effectsettings::aniso::Group;
        let current = self.blend.current;
        let outer = current.saturating_sub(1);
        let mut power = [0.0; 4];
        let mut ramps = [mesh_render::ZoneRamp::default(); 4];
        let slots = [
            (Group::Scene, current),
            (Group::Scene, outer),
            (Group::Track, current),
            (Group::Track, outer),
        ];
        for (k, (group, stage)) in slots.into_iter().enumerate() {
            let Some(inputs) = self.table.aniso_group(stage, group) else {
                continue;
            };
            power[k] = inputs.power;
            for (texel, [r, g, b]) in ramps[k].texels.iter_mut().zip(inputs.ramp()) {
                *texel = [r, g, b, 0.0];
            }
        }
        (power, ramps)
    }

    /// The radius a settled wavefront reports: the law's cap, or zero on a
    /// title with no law. Either way `previous == current` there, so the
    /// shader's sphere test selects the same colours on both sides.
    fn settled_radius(&self) -> f32 {
        self.transition.map_or(0.0, |law| law.radius_cap)
    }

    /// The wave and pulse cues this grade's law posts, or `None` where the law has no pulse
    /// (every law but 2048's own circuits') or the stage is pinned.
    #[must_use]
    pub fn wave_cues(&self) -> Option<crate::zone_waves::ZoneWaves> {
        if self.pinned {
            return None;
        }
        Some(crate::zone_waves::ZoneWaves {
            stages: self.stages?,
            last_stage: self.last_stage,
            pulse: self.transition?.pulse?,
            opening: self
                .transition
                .filter(|t| t.pulse.is_some_and(|p| p.opens_with_wave))
                .copied(),
        })
    }

    /// Where the transition sphere is this frame. See [`Wavefront`].
    #[must_use]
    pub fn wavefront(&self) -> Wavefront {
        self.wavefront
    }

    /// Leaves the showing stage whole: no transition in flight, weight at
    /// rest, the sphere at its cap.
    fn settle(&mut self) {
        let origin = self.wavefront.origin;
        self.wavefront = Wavefront::settled(self.blend.current, self.settled_radius());
        self.wavefront.origin = origin;
        self.blend.weight = 1.0;
        self.pulse = None;
    }

    /// The zone number the showing stage began at on this title's ladder, or
    /// `None` when the ladder does not put `zone` on the showing stage at
    /// all - which is a grade that has not been pointed at `zone` yet.
    ///
    /// The lowest threshold whose (clamped) stage is the showing one, so a
    /// ladder that keeps stepping past the file's own last stage does not
    /// restart the transition on rungs that change nothing.
    fn stage_start_zone(&self, zone: u16) -> Option<u16> {
        let stages = self.stages?;
        if self.stage_for_zone(zone)? != self.blend.current {
            return None;
        }
        stages
            .records
            .iter()
            .rev()
            .map(|&(at, _)| at)
            .find(|&at| self.stage_for_zone(at) == Some(self.blend.current))
    }

    /// Points the transition at where the race is: derives the frames since
    /// the showing stage stepped from the zone counter and the zone clock,
    /// and re-centres the sphere on the craft.
    ///
    /// Call once a frame after [`Self::show_zone`], with the race's zone
    /// number, its `zone_timer` (seconds accumulated toward the next step),
    /// the fixed timestep and the local craft's world position.
    ///
    /// # The law, and what is assumed
    ///
    /// The original advances its radius, speed and weight **per frame**, on
    /// a variable timestep it never reads (`Environment_UpdateStageBlend`,
    /// thirtieth pass), and freezes them while `g_GamePaused` is set. This
    /// port runs a fixed 60 Hz tick ([ADR-0007]), so a frame here is a tick:
    /// `k` = ticks since the step, which on the shipped defaults puts the
    /// radius at `207` one second in and the weight at `1.0` after 100
    /// ticks. A paused race stops ticking, so the sphere freezes with it, as
    /// measured. **That a PS3 frame and a tick here are the same length is
    /// the one substitution made**, stated rather than measured.
    ///
    /// **The opening stage is shown whole**, except where the law
    /// [`oag_title::ZonePulse::opens_with_wave`] (2048's native circuits): there a wave
    /// runs from stage `0` into the grid's stage on the race's own tick count
    /// (`race_ticks`, which runs through the countdown where the zone clock does not).
    /// The original's front runs on the process clock, so its length past a boot's first
    /// Zone race may be a single frame (`zone-paint.md`, "The race start"); the full
    /// run is **chosen, not measured**. HD's start is unread and settles.
    ///
    /// [ADR-0007]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0007-fixed-timestep-vs-original.md
    pub fn follow(
        &mut self,
        zone: u16,
        seconds_into_zone: f32,
        dt: f32,
        race_ticks: u64,
        origin: [f32; 3],
    ) {
        self.wavefront.origin = origin;
        // No law read on this title, or a `--zone-stage` pin: the showing
        // stage is whole.
        let (Some(law), false) = (self.transition, self.pinned) else {
            self.settle();
            return;
        };
        let Some(start) = self.stage_start_zone(zone) else {
            self.settle();
            return;
        };
        let ticks_per_step = (oag_race::zone::STEP_SECONDS / dt).round();
        let ticks_into_zone = (seconds_into_zone / dt).round();
        let frames = f32::from(zone - start) * ticks_per_step + ticks_into_zone;
        // `as` saturates, and the count is non-negative by construction.
        let frames = frames.max(0.0) as u32;
        let opening =
            start == 0 && self.blend.current != 0 && law.pulse.is_some_and(|p| p.opens_with_wave);
        let race_ticks = u32::try_from(race_ticks).unwrap_or(u32::MAX);
        let frames = if opening { race_ticks } else { frames };
        let waved = (start == 0 && !opening) || law.radius_after(frames) >= law.radius_cap;
        // The last pulse due, held off by the wave of a stage step. None is due at the start of
        // the race.
        let pulse = law.pulse.and_then(|pulse| {
            let due = pulse.count(seconds_into_zone) * pulse.every_seconds;
            let held_off = zone == start && start != 0;
            (!held_off && (zone > 0 || due > 0.0))
                .then(|| (ticks_into_zone - (due / dt).round()).max(0.0) as u32)
                // A step the opening wave was still running at is absorbed.
                .filter(|&age| {
                    !opening || law.radius_after(race_ticks.saturating_sub(age)) >= law.radius_cap
                })
        });
        self.burst = law.pulse.and_then(|_| {
            let burst = |energy, ticks| crate::zone_composite::Burst { energy, ticks };
            (pulse.map(|ticks| burst(0.5, ticks)))
                .or((start > 0 || opening).then(|| burst(1.0, frames)))
        });
        if waved {
            self.settle();
            self.pulse = pulse;
            return;
        }
        self.pulse = None;
        self.wavefront.previous = if opening {
            0
        } else {
            self.stage_for_zone(start - 1).unwrap_or(self.blend.current)
        };
        self.wavefront.frames = frames;
        self.wavefront.radius = law.radius_after(frames);
        self.blend.weight = law.weight_after(frames);
    }

    /// The "track" set's texture for the showing stage, where the title
    /// ships one and it decoded.
    ///
    /// **The set with the art in it**, sampled by every chunk whose own
    /// render-block flags carry the track bit (124 of Talon's Junction's
    /// 983) through the `zoneTexInner`/`zoneTexOuter` shader parameters. The
    /// other 859 sample [`Self::stage_scene_art`], the "general" set: fifteen
    /// byte-identical flat whites whose alpha is 255 everywhere, so a scene
    /// chunk's surface is its `Scene.Texture Colour` flat plus the rim terms.
    /// `mesh.wgsl`'s `zone_sample` picks per fragment; see
    /// [`Self::zone_uniform`] and [`oag_mesh_render::mesh_render::Zone`].
    ///
    /// `None` for a stage past the set, or one whose entry did not decode -
    /// the slots are positional, so a hole stays a hole.
    #[must_use]
    pub fn stage_art(&self) -> Option<&Arc<ModelTexture>> {
        self.art_at(self.blend.current)
    }

    /// The "general" set's texture for the showing stage, on the same terms
    /// as [`Self::stage_art`].
    #[must_use]
    pub fn stage_scene_art(&self) -> Option<&Arc<ModelTexture>> {
        self.scene_art_at(self.blend.current)
    }

    /// [`Self::stage_art`] at an arbitrary stage rather than the showing one
    /// - what [`Self::stage_art_pair`] needs for the stage being swept out.
    fn art_at(&self, stage: u32) -> Option<&Arc<ModelTexture>> {
        self.art.get(stage as usize)?.as_ref()
    }

    /// [`Self::stage_scene_art`] at an arbitrary stage, on the same terms as
    /// [`Self::art_at`].
    fn scene_art_at(&self, stage: u32) -> Option<&Arc<ModelTexture>> {
        self.scene_art.get(stage as usize)?.as_ref()
    }

    /// All four of the showing stage's and the stage being swept out's own
    /// textures, as a drawable binds them - see
    /// [`oag_mesh_render::mesh_render::zone::StageArt`].
    ///
    /// **The Outer pair falls back to the Inner one, per slot** - the same
    /// fallback [`Self::zone_uniform`] already gives its own Outer palette,
    /// `stage_palette(previous).unwrap_or(palette)`. A stage with nothing to
    /// sweep out (no transition read, no previous stage in the ladder, or a
    /// previous stage whose own texture did not decode) must not fall
    /// through to [`mesh_render::zone::StageArt`]'s black placeholder: that
    /// reads as "no texture", and painting the world black outside the
    /// sphere is a worse wrong picture than the sphere test being a no-op,
    /// which is what every other draw before a stage change already is.
    #[must_use]
    pub fn stage_art_pair(&self) -> mesh_render::zone::StageArt {
        let track = self.stage_art().cloned();
        let scene = self.stage_scene_art().cloned();
        let track_outer = self
            .art_at(self.wavefront.previous)
            .cloned()
            .or_else(|| track.clone());
        let scene_outer = self
            .scene_art_at(self.wavefront.previous)
            .cloned()
            .or_else(|| scene.clone());
        mesh_render::zone::StageArt {
            track,
            scene,
            track_outer,
            scene_outer,
        }
    }

    /// How many of this title's per-stage "track" textures decoded, and how
    /// many it numbers.
    #[must_use]
    pub fn stage_art_counts(&self) -> (usize, usize) {
        (self.art.iter().flatten().count(), self.art.len())
    }

    /// The same for the "general" set.
    #[must_use]
    pub fn stage_scene_art_counts(&self) -> (usize, usize) {
        (
            self.scene_art.iter().flatten().count(),
            self.scene_art.len(),
        )
    }

    /// The stage this title's ladder puts zone number `zone` on, clamped to the
    /// rows the loaded file actually names.
    ///
    /// `None` on a title with no recovered ladder, which is every title but
    /// 2048.
    #[must_use]
    pub fn stage_for_zone(&self, zone: u16) -> Option<u32> {
        Some(self.stages?.stage_for(zone)?.min(self.last_stage))
    }

    /// How many zones away the next speed class is, or `None` on the top rung
    /// or a title with no recovered ladder.
    ///
    /// The HUD's "next speed class" bar is drawn beside **the zone number that
    /// class starts at** - an observation of the original -
    /// so this is the row of the ladder it belongs on, counted from the current
    /// one.
    #[must_use]
    pub fn zones_to_next_stage(&self, zone: u16) -> Option<u32> {
        Some(u32::from(self.stages?.next_zone(zone)?.checked_sub(zone)?))
    }

    /// Shows the stage zone number `zone` sits on, and answers whether that
    /// changed the picture.
    ///
    /// **This is `Zone_UpdateStage`'s shape, not
    /// [`Self::commit`]'s.** 2048 assigns the clamped index straight into the
    /// showing stage every frame - there is no request/commit gate on that
    /// title, and no weight reset either, so this sets the weight to rest
    /// rather than reproducing HD's `+0x18 = 0`. The two titles genuinely
    /// differ here; see the module docs.
    ///
    /// A no-op on a title with no recovered ladder, which is how HD/Fury keeps
    /// resting on stage `0` rather than escalating off numbers that are not
    /// its own. Also a no-op once [`Self::pin_stage`] has pinned this grade -
    /// the override wins over the ladder rather than being overwritten by it
    /// on the next call.
    pub fn show_zone(&mut self, zone: u16) -> bool {
        if self.pinned {
            return false;
        }
        let Some(stage) = self.stage_for_zone(zone) else {
            return false;
        };
        if self.blend.current == stage && self.blend.requested == stage {
            return false;
        }
        self.blend.current = stage;
        self.blend.requested = stage;
        self.blend.weight = 1.0;
        true
    }

    /// Shows `stage` (clamped to the file's last), the way a counter that names its
    /// stage directly drives the grade: HD/Fury's Detonator, whose stage-blend source is
    /// the race manager's stage counter rather than a zone ladder
    /// (`Environment_UpdateStageBlend`, mode `0xe`). Answers whether the stage changed.
    /// A no-op once [`Self::pin_stage`] has pinned this grade.
    pub fn show_stage(&mut self, stage: u32) -> bool {
        if self.pinned {
            return false;
        }
        let stage = stage.min(self.last_stage);
        if self.blend.current == stage && self.blend.requested == stage {
            return false;
        }
        self.blend.current = stage;
        self.blend.requested = stage;
        self.blend.weight = 1.0;
        true
    }

    /// [`Self::follow`] for a grade driven by [`Self::show_stage`]: `frames` is the ticks
    /// since the showing stage stepped, `None` for the opening stage, which is shown
    /// whole. The stage swept out is the one below, as the counter only ever steps by one.
    pub fn follow_step(&mut self, frames: Option<u32>, origin: [f32; 3]) {
        self.wavefront.origin = origin;
        let (Some(law), false, Some(frames)) = (self.transition, self.pinned, frames) else {
            self.settle();
            return;
        };
        self.wavefront.previous = self.blend.current.saturating_sub(1);
        self.wavefront.frames = frames;
        self.wavefront.radius = law.radius_after(frames);
        self.blend.weight = law.weight_after(frames);
    }

    /// Drives a lap-staged grade (a Detonator race) for one frame: the stage after
    /// `laps_completed` laps ([`oag_race::Mode::detonator_stage`]), stepped on the tick the
    /// current lap began, `lap_ticks` ago. Answers whether the stage changed.
    pub fn follow_laps(&mut self, laps_completed: u32, lap_ticks: u64, origin: [f32; 3]) -> bool {
        let stepped = self.show_stage(oag_race::Mode::detonator_stage(laps_completed));
        let frames = (laps_completed > 0).then(|| u32::try_from(lap_ticks).unwrap_or(u32::MAX));
        self.follow_step(frames, origin);
        stepped
    }

    /// Drives a Zone Battle grade for one frame: the stage is the player's boost counter
    /// (`rm+0x2dfc`, `Environment_UpdateStageBlend`'s mode `0xd` source), swept from the tick it
    /// stepped. Answers whether the stage changed.
    pub fn follow_boosts(
        &mut self,
        rules: &oag_race::zone_battle::ZoneBattle,
        tick_rate: f32,
        origin: [f32; 3],
    ) -> bool {
        let stepped = self.show_stage(u32::from(rules.stage));
        self.follow_step(rules.ticks_since_stage(tick_rate), origin);
        stepped
    }

    /// Which stage is showing, which is asked for, and at what weight.
    #[must_use]
    pub fn blend(&self) -> StageBlend {
        self.blend
    }

    /// The Detonator mine's and bomb's colours of the stage showing (the committed one: they
    /// snap when it steps), or `None` for a file that does not author them.
    #[must_use]
    pub fn detonator_colours(&self) -> Option<oag_tables::effectsettings::DetonatorColours> {
        self.table.detonator_colours(self.blend.current)
    }

    /// Each stage's `Detonator Mine Colour` bytes `[r, g, b, a]`, stage `0` first, up to
    /// [`Self::last_stage`]; `None` for a stage that does not author it.
    #[must_use]
    pub fn detonator_mine_rgba8(&self) -> Vec<Option<[u8; 4]>> {
        (0..=self.last_stage)
            .map(|stage| {
                self.table.stage_rgba8(
                    stage,
                    oag_tables::effectsettings::key::DETONATOR_MINE_COLOUR,
                )
            })
            .collect()
    }

    /// The highest stage this file names.
    #[must_use]
    pub fn last_stage(&self) -> u32 {
        self.last_stage
    }

    /// Asks for a stage, clamped to the ladder this file actually names.
    ///
    /// **HD/Fury's half of the mechanism, and still unreached by a race**: the
    /// request/commit pair belongs to `Environment_UpdateStageBlend`, whose own
    /// Zone-mode source field has no found writer. 2048 goes through
    /// [`Self::show_zone`] instead, which is that title's own shape. See the
    /// module docs.
    pub fn request_stage(&mut self, stage: u32) {
        self.blend.requested = stage.min(self.last_stage);
    }

    /// Sets the cross-fade weight directly. A race never calls this: on a
    /// title with a read transition [`Self::follow`] derives the weight every
    /// frame, and on one without, [`Self::show_zone`] leaves it at rest. For
    /// tests, and for reading one stage's palette at a chosen mix.
    pub fn set_weight(&mut self, weight: f32) {
        self.blend.weight = weight;
    }

    /// Applies a pending request, the way `Environment_UpdateStageBlend` does:
    /// when the requested stage differs from the current one, it becomes the
    /// current one, the weight resets and the transition sphere restarts at
    /// its first radius with the old stage outside it.
    ///
    /// Answers whether a stage change actually happened, which is what the
    /// traced code gates its transition on. The per-frame advance of that
    /// transition is [`Self::follow`]'s; the call the commit also makes
    /// (`FUN_0067a7d8`) is still unidentified and nothing is invented for it.
    pub fn commit(&mut self) -> bool {
        if self.blend.requested == self.blend.current {
            return false;
        }
        let previous = self.blend.current;
        self.blend.current = self.blend.requested;
        // `+0x18 = 0` at the commit, verbatim: the new stage starts with no
        // share of the palette, and the sphere starts at its first radius
        // with the old stage outside it. See `StageBlend::weight` and
        // `Wavefront`.
        self.blend.weight = 0.0;
        self.wavefront.previous = previous;
        self.wavefront.frames = 0;
        self.wavefront.radius = self.transition.map_or(0.0, |law| law.radius_after(0));
        true
    }

    /// Shows the committed stage whole: the weight at rest and no sphere in
    /// flight. What the loader does to an opening stage and what
    /// [`Self::pin_stage`] does to a pinned one.
    pub fn show_whole(&mut self) {
        self.settle();
    }

    /// The `--zone-stage` development override: commits `stage` whole and
    /// then holds this grade there for the rest of its life.
    ///
    /// **Wins over the ladder, on any title.** [`Self::show_zone`] is called
    /// once a frame from `crate::Scene::sync_zone_grade` and
    /// would otherwise re-derive the stage from the zone counter on the very
    /// next call - `zone 0` already maps to a non-zero stage on both titles
    /// with a recovered ladder (see the module docs), so the override needs
    /// this rather than a one-time commit at load. There is no per-title
    /// branch here: a title with no recovered ladder already leaves
    /// [`Self::show_zone`] a no-op, so pinning changes nothing there beyond
    /// making that explicit.
    pub fn pin_stage(&mut self, stage: u32) {
        self.request_stage(stage);
        self.commit();
        // A pinned stage is shown whole, not mid-transition - the same reason
        // the opening-stage load logic settles after a commit zeroes the
        // weight.
        self.settle();
        self.pinned = true;
        // Once, here, rather than every frame `show_zone` now declines to
        // step - the same "log the edge, not the state" rule
        // `Scene::sync_zone_grade` follows for an actual step.
        log::info!(
            "zone: --zone-stage pins the colour grade to stage {}; the ladder will not step it \
             for the rest of this run",
            self.blend.current,
        );
    }

    /// The palette showing right now: the current stage cross-faded against
    /// the stage the transition is sweeping out at the current weight.
    ///
    /// The stage outside the sphere is [`Wavefront::previous`] - one rung
    /// down the ladder in play, and the showing stage itself when nothing is
    /// in flight, where the cross-fade is the identity whatever the weight.
    #[must_use]
    pub fn palette(&self) -> StagePalette {
        let Some(current) = self.table.stage_palette(self.blend.current) else {
            return StagePalette::default();
        };
        let previous = self
            .table
            .stage_palette(self.wavefront.previous)
            .unwrap_or(current);
        current.cross_fade(previous, self.blend.weight)
    }

    /// The fog this stage authors, or `base` where it authors none.
    ///
    /// **A stage that authors a `Fog density` of zero has no fog**, whatever
    /// the circuit's own fog is and whatever colour the stage carries beside
    /// it. The density is the coefficient of the exp2 curve
    /// ([`mesh_render::Fog::authored_exp2`]), which is one at zero, and the
    /// colour does not stand alone: Detonator stage 2 authors an orange `Fog
    /// colour` with a density of zero, which would be a dense orange haze if
    /// the circuit's density were borrowed for it. Stage `Start` of every
    /// table authors zeros (black, density 0), and Talon's Junction's own
    /// lilac fog (`0.26 0.22 0.38`, density `0.001`) is what drew the far
    /// scenery pale where the original's frame is black (`docs/ghidra/
    /// functions/ps3-hdfury-eu/detonator-look.md`, "Fog"). A stage that
    /// authors neither key leaves the circuit's fog standing. Which of the
    /// `Fog`, `Alt Fog` and `Track Fog` blocks each draw takes is unread;
    /// the primary pair is used, as `.envsettings`' own reader uses its
    /// primary pair.
    #[must_use]
    pub fn fog(&self, base: Option<mesh_render::Fog>) -> Option<mesh_render::Fog> {
        let palette = self.palette();
        let (Some(colour), Some(density)) = (palette.fog_colour, palette.fog_density) else {
            return base;
        };
        if density <= 0.0 {
            return Some(mesh_render::Fog::off());
        }
        Some(mesh_render::Fog::authored_exp2(colour, density))
    }

    /// Whether the Zone race's sky is the stage's gradient dome in place of the circuit's:
    /// the table spells 2048's own `Sky.Horizon Colour`, which only its native circuits' files
    /// do (`docs/rendering/2048-zone-frame.md`, "A native circuit's colours are the stage
    /// table's"). HD's title carries its swap as [`oag_title::RaceDefaults::zone_sky`].
    #[must_use]
    pub fn draws_stage_sky(&self) -> bool {
        use oag_tables::effectsettings::key;
        self.table
            .stage_rgb(self.blend.current, key::SKY_HORIZON_COLOUR_2048)
            .is_some()
    }

    /// Whether `fc01_dummy`'s pixel, `fogColour * (1 - visibility)`, is drawn as black under
    /// the stage's own two fogs: the grade authors both and its title draws the Track one.
    #[must_use]
    pub fn fogs_placeholder(&self) -> bool {
        let palette = self.palette();
        palette.fog_colour.is_some() && self.track_fog().authored > 0.0
    }

    /// The Track fog this stage authors, taken by a track-flagged chunk
    /// (`docs/ghidra/functions/ps3-hdfury-eu/zone-plain-chunks.md`, "The fog pick").
    /// [`oag_mesh::mesh::TrackFog::NONE`] where the table names none or the title has no
    /// [`oag_title::ZoneFrame::track_fog`], so those chunks keep [`Self::fog`].
    #[must_use]
    pub fn track_fog(&self) -> oag_mesh::mesh::TrackFog {
        if !self.track_fog {
            return oag_mesh::mesh::TrackFog::NONE;
        }
        let palette = self.palette();
        match (palette.track_fog_colour, palette.track_fog_density) {
            (Some(colour), Some(density)) => oag_mesh::mesh::TrackFog::authored(colour, density),
            _ => oag_mesh::mesh::TrackFog::NONE,
        }
    }

    /// The circuit's light rig with this stage's colour terms laid over it.
    ///
    /// **A tint, never a rig of its own.** This schema has no `Sun direction`
    /// key at all - checked against the executable's own 73-entry vocabulary,
    /// not just against the shipped files - so a stage can only recolour a
    /// direction some other file already stated. A circuit that authors no
    /// `.envsettings` rig is handed back untouched: there would be nothing to
    /// aim the tinted sun along, and inventing a direction is exactly what
    /// `mesh_render::Light::stand_in` already declares itself to be.
    #[must_use]
    pub fn light(&self, base: mesh_render::Light) -> mesh_render::Light {
        if base.enabled == 0.0 {
            return base;
        }
        let palette = self.palette();
        let graded = mesh_render::Light::authored(
            base.direction,
            palette.sun_colour.unwrap_or(base.sun),
            palette.ambient_colour.unwrap_or(base.ambient),
            palette.prelit_scale.unwrap_or(base.prelit_scale),
            palette.prelit_power.unwrap_or(base.prelit_power),
            // Not in this schema at all, so the circuit's own value stands.
            base.specular_scale,
        );
        let graded = graded.with_output_scale(base.output_scale);
        // `authored` clears Omega's sun lobe colour too; a stage tints the diffuse sun only.
        let [r, g, b, _] = base.sun_specular;
        let graded = graded.with_sun_specular([r, g, b]);
        // The hull tint is the cross-faded stage's, as the original's own stage blend
        // writes it (`docs/ghidra/functions/ps3-hdfury-eu/zone-hull-light.md`).
        let graded = match (
            self.hull_probe_tint_scale,
            palette.track_base_colour_highlight,
        ) {
            (Some(scale), Some(highlight)) => {
                graded.with_hull_probe_tint(highlight.map(|c| c * scale))
            }
            _ => graded,
        };
        // **`authored` clears Omega's prelit flag and bias**, so a graded
        // Omega rig would silently go back to HD's combination. Omega ships no
        // Zone palette today (`zone_palette: None`), so nothing reaches this
        // with the flag set; the carry keeps it that way when one does.
        if base.nova > 0.5 {
            graded.with_nova_prelit(
                graded.prelit_scale[0],
                base.prelit_bias,
                graded.prelit_power[0],
            )
        } else {
            graded
        }
    }

    /// The `float4` HD/Fury hands its shaders as `fogColour`, assembled the
    /// way its own renderer assembles it.
    ///
    /// **This is the one value in this whole table with a traced consumer.**
    /// `Environment_UpdateStageBlend` cross-fades `Scene.Texture Colour` and
    /// `Scene.EQ brightness` and stores them to two separate addresses;
    /// `Scene_PrepareFrame` splats the scalar into the colour's `.w` and
    /// publishes the result as engine shader parameter 7. Confidence 90 on
    /// the binding, 80 on the key attribution - see
    /// `docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md`.
    ///
    /// **Nothing draws it yet, deliberately.** What HD's fragment program
    /// does with `fogColour` is unread, and the authored values are not
    /// fog-shaped - `Scene.Texture Colour` runs to `0.96` here and its
    /// `Track` sibling to `9.0`, which is a multiplier's range. Reported
    /// rather than applied, so the recovered number is visible without a
    /// guess about its meaning standing in for the shader.
    ///
    /// `None` on a file that authors no `Scene.Texture Colour` at all, which
    /// is every 2048 table - that title reauthored the vocabulary.
    #[must_use]
    pub fn scene_tint(&self) -> Option<[f32; 4]> {
        let palette = self.palette();
        let [r, g, b] = palette.scene_texture_colour?;
        // The `.w` is a separate key in the file and the same 16 bytes at
        // runtime; a stage that authors the colour but not the scalar leaves
        // the lane at the zero the struct was reset to.
        Some([r, g, b, palette.scene_eq_brightness.unwrap_or(0.0)])
    }

    /// The Zone shader's own per-stage parameters, for the showing stage.
    ///
    /// # What is fed and what is not
    ///
    /// [`oag_mesh_render::mesh_render::Zone`] carries the rule and the full list of
    /// terms left out; the two values assembled here are:
    ///
    /// - `zoneColourTint.xy`, the file's own title-wide `Texture U scale` /
    ///   `Texture V scale`. `Environment_RegisterStageSchema` (`0x003d0b98`,
    ///   `ps3-hdfury-eu`) registers those two keys directly into shader
    ///   parameter 52's storage, so this is the whole of the binding rather
    ///   than a reading of it. Confidence 85.
    /// - `zoneEffectInner`/`zoneEffectOuter`, the showing stage's
    ///   **`Texture Colour`** - `Track.` and `Scene.` both.
    ///   `Environment_UpdateStageBlend` (`0x003da540`) copies stage `n`'s
    ///   into the inner parameter and stage `n - 1`'s into the outer one.
    ///   Confidence 84.
    ///
    /// **Both groups, and the chunk decides which it reads.** HD publishes
    /// these parameters twice and the two publications are paired: one binds
    /// the `zoneMode*` textures beside the `Scene.*` colours, the other binds
    /// `zoneModeTrack*` beside the `Track.*` ones (read out of
    /// `FUN_003ff860`'s two blocks, confidence 85), and which block a chunk
    /// goes through is bit 0 of its own render-block flags in the
    /// `.rcsmodel` - `oag_rcs::rcsmodel::Mesh::is_track`, set on 124 of
    /// Talon's Junction's 983 chunks. [`mesh_render::Zone::track`] and
    /// [`mesh_render::Zone::scene`] carry one group each and `mesh.wgsl`
    /// selects per fragment. It matters: `Scene.Texture Colour` is authored
    /// black on stage `Start` and its `Track` sibling is `9.0` there, which
    /// is a dark environment around a lit road - the original's own opening
    /// frame. Binding the track group to every chunk would draw the whole
    /// circuit in the road's colours.
    ///
    /// **Two stages' own palettes, not [`Self::palette`]'s cross-fade.** The
    /// original does not blend these in colour space at all: it hands the
    /// shader both stages - the showing one as `zone*Inner`, the one being
    /// swept out as `zone*Outer` - and picks between them per pixel with a
    /// sphere test against `zoneOrigin` and `zoneColourTint.w`. Those are
    /// [`mesh_render::Zone::origin`] and [`mesh_render::Zone::radius`] here,
    /// from [`Self::wavefront`]; the outer pair is [`Wavefront::previous`]'s
    /// palette, and equal to the inner pair whenever nothing is in flight.
    ///
    /// `enabled` is `0.0`, and the whole term disappears, unless the file
    /// authors the UV scale *and* the stage authors `Track.Texture Colour`
    /// *and* the stage's track texture decoded. A missing input draws
    /// nothing. The scene group is not part of that gate: a stage authoring
    /// no `Scene.*` key, or whose general texture did not decode, draws its
    /// scene chunks black - which is what `Start` authors anyway - and the
    /// load report says so.
    #[must_use]
    pub fn zone_uniform(&self) -> mesh_render::Zone {
        /// An authored rgb as a `float4` with an unused `.w`, or all-zero
        /// where the stage authors none.
        fn rgb0(colour: Option<[f32; 3]>) -> [f32; 4] {
            let [r, g, b] = colour.unwrap_or([0.0; 3]);
            [r, g, b, 0.0]
        }
        /// One publication's three parameters from its three keys.
        ///
        /// `effect.w` scales the visualiser glow: `EQ brightness`, `0.0` on
        /// `Start` and `20.0` from `Sub Venom` on for the track group.
        /// `base`/`base_alt` are `zoneBase*`/`zoneBaseAlt*`, the two rim-lit
        /// summands of the surface: `zoneBase.rgb * rim^10 +
        /// zoneBaseAlt.rgb * rim^5`, both exponents inline literals in the
        /// microcode. **Not a separate family.** These are consumed by
        /// 20,084 of the 20,214 Zone-bearing fragment blocks on the disc -
        /// more than `zoneTexInner` is - and co-occur with a sampled
        /// `zoneTex*` in 18,032 of them. Every one of the twelve racing
        /// circuits carries this shape and nothing else. See
        /// `oag_mesh_render::mesh_render::Zone` for the census and the second,
        /// arena-only shape it is not. Zero where the stage authors nothing,
        /// which is the identity on a summand.
        fn group(
            texture_colour: Option<[f32; 3]>,
            eq_brightness: Option<f32>,
            base_colour_highlight: Option<[f32; 3]>,
            base_colour: Option<[f32; 3]>,
        ) -> mesh_render::ZoneSet {
            let [r, g, b] = texture_colour.unwrap_or([0.0; 3]);
            mesh_render::ZoneSet {
                effect: [r, g, b, eq_brightness.unwrap_or(0.0)],
                base: rgb0(base_colour_highlight),
                base_alt: rgb0(base_colour),
            }
        }
        /// Both of one stage's publications.
        fn groups(palette: &StagePalette) -> (mesh_render::ZoneSet, mesh_render::ZoneSet) {
            (
                group(
                    palette.track_texture_colour,
                    palette.track_eq_brightness,
                    palette.track_base_colour_highlight,
                    palette.track_base_colour,
                ),
                group(
                    palette.scene_texture_colour,
                    palette.scene_eq_brightness,
                    palette.scene_base_colour_highlight,
                    palette.scene_base_colour,
                ),
            )
        }
        let off = self.stage_colours();
        let (Some(uv_scale), Some(palette)) = (
            self.table.zone_uv_scale(),
            self.table.stage_palette(self.blend.current),
        ) else {
            return off;
        };
        if palette.track_texture_colour.is_none() || self.stage_art().is_none() {
            return off;
        }
        // The stage outside the sphere; the showing stage's own palette where
        // the previous one is not in the file, so the test selects the same
        // colours on both sides rather than a black one outside.
        let outer = self
            .table
            .stage_palette(self.wavefront.previous)
            .unwrap_or(palette);
        let (track, scene) = groups(&palette);
        let (track_outer, scene_outer) = groups(&outer);
        let [x, y, z] = self.wavefront.origin;
        let (aniso_power, aniso) = self.aniso();
        mesh_render::Zone {
            uv_scale,
            enabled: 1.0,
            radius: self.wavefront.radius,
            origin: [x, y, z, 1.0],
            track,
            scene,
            track_outer,
            scene_outer,
            aniso_power,
            shape: [
                if self.arena { 1.0 } else { 0.0 },
                self.glow_window_near,
                if self.glow_vis_srgb { 1.0 } else { 0.0 },
                if self.stage_lit { 1.0 } else { 0.0 },
            ],
            aniso,
            surface_light_cut: [
                1.0 - self.surface_scales[0],
                1.0 - self.surface_scales[1],
                HD_GLOW_UP_BIAS - self.glow_up_bias,
                0.0,
            ],
            ..off
        }
    }

    /// [`mesh_render::Zone::default`] with the showing stage's 2048 Zone
    /// colours and the light they take filled in, or untouched where the
    /// table authors none of it (every HD table: they spell different keys).
    ///
    /// The colours cross-fade from the stage a wave is sweeping out at the wave's weight, over the
    /// whole world at once (`Zone_UpdateStage`'s `0x816c6bc8`); only the growing surface changes
    /// at the front ([`crate::zone_growing`]).
    fn stage_colours(&self) -> mesh_render::Zone {
        let mut zone = mesh_render::Zone::default();
        let Some(light) = self.table.zone_lighting() else {
            return zone;
        };
        let colours = self.table.zone_colours(self.blend.current);
        if colours.iter().all(Option::is_none) {
            return zone;
        }
        let outgoing = self.table.zone_colours(self.wavefront.previous);
        let weight = self.blend.weight;
        for (slot, (colour, old)) in
            (zone.stage_colours.iter_mut()).zip(colours.iter().zip(outgoing))
        {
            // A slot the stage does not author draws black, the identity for
            // a surface that is a sum of terms times its colour.
            if let Some(c) = colour {
                let lane = |c: &oag_tables::effectsettings::ZoneColour| {
                    let [r, g, b] = c.colour;
                    [r, g, b, c.emissive]
                };
                let (new, old) = (lane(c), old.as_ref().map_or(lane(c), lane));
                *slot = std::array::from_fn(|i| new[i] * weight + old[i] * (1.0 - weight));
            }
        }
        let [ar, ag, ab] = light.ambient;
        let [sr, sg, sb] = light.sun;
        let [dx, dy, dz] = light.direction;
        // `w` 1 switches the term on.
        zone.stage_light = [[ar, ag, ab, 1.0], [sr, sg, sb, 0.0], [dx, dy, dz, 0.0]];
        if let Some(cube) = self.table.zone_cube(self.blend.current) {
            let old = self
                .table
                .zone_cube(self.wavefront.previous)
                .unwrap_or(cube);
            for (slot, (new, old)) in zone.cube.iter_mut().zip(cube.stops.iter().zip(old.stops)) {
                let [r, g, b] = std::array::from_fn(|i| {
                    (new[i] * weight + old[i] * (1.0 - weight)).clamp(0.0, 1.0)
                });
                *slot = [r, g, b, 0.0];
            }
            zone.cube[0][3] = cube.emissive * weight + old.emissive * (1.0 - weight);
        }
        if let Some(paint) = self.table.zone_paint(self.blend.current) {
            let [r, g, b] = paint.scene;
            zone.background = [r, g, b, 0.0];
        }
        let [x, y, z] = self.wavefront.origin;
        zone.origin = [x, y, z, 1.0];
        if let Some(grown) = crate::zone_growing::surface(
            &self.table,
            self.blend.current,
            self.last_stage,
            self.front(),
        ) {
            zone.growing_palette = grown.palette;
            zone.growing = grown.factors;
            zone.fin = grown.fin;
        }
        zone
    }

    /// What the equaliser surfaces of a 2048 native circuit read this frame
    /// ([`mesh_render::Zone::eq`]): the showing stage's bar and background colours and the
    /// sixteen band levels, or `None` where the table authors no equaliser.
    ///
    /// The original lays the song's own `.fft` row there and noise where the song has none
    /// (`docs/ghidra/functions/vita-2048-eu-v104/zone-equaliser.md`); the live analyser's
    /// bands stand in for both.
    #[must_use]
    pub fn equaliser_uniform(&self, spectrum: &[f32]) -> Option<[[f32; 4]; 11]> {
        let eq = self.table.zone_equaliser(self.blend.current)?;
        let colour = |c: [f32; 3]| [c[0], c[1], c[2], 0.0];
        let mut out = [[0.0; 4]; 11];
        for (slot, c) in out.iter_mut().zip(eq.bar.into_iter().chain(eq.background)) {
            *slot = colour(c);
        }
        out[6] = [eq.mid, eq.background_mid, 0.0, 0.0];
        for (band, level) in spectrum.iter().take(16).enumerate() {
            out[7 + band / 4][band % 4] = level.clamp(0.0, 1.0);
        }
        Some(out)
    }

    /// What 2048's composite draws a Zone frame with: on a circuit the title's fallback grades,
    /// the fallback's own program; on a native circuit, the table's outline, or `None` where the
    /// table authors none.
    #[must_use]
    pub fn composite(&self) -> Option<oag_post::wo_composite::Zone> {
        if let Some(composite) = self.fallback.and_then(|f| f.composite) {
            return Some(crate::zone_composite::lineage(composite));
        }
        crate::zone_composite::constants(
            &self.table,
            (self.wavefront.previous, self.blend.current),
            self.blend.weight,
            self.burst,
        )
    }

    /// What the growing surface is doing this frame.
    fn front(&self) -> crate::zone_growing::Front {
        use crate::zone_growing::Front;
        if self.wavefront.previous != self.blend.current {
            return Front::Wave {
                radius: self.wavefront.radius,
                previous: self.wavefront.previous,
            };
        }
        let running = self.transition.zip(self.pulse);
        running
            .and_then(|(law, frames)| Some((law.radius_after(frames), law.pulse?.fade_radius)))
            .filter(|(radius, fade)| radius < fade)
            .map_or(Front::Rest, |(radius, fade)| Front::Pulse {
                radius,
                strength: (fade - radius) / fade,
            })
    }

    /// Whether the table paints `fc01_dummy`'s surfaces: 2048's native circuits.
    #[must_use]
    pub fn paints_growing(&self) -> bool {
        self.table.zone_paint(self.blend.current).is_some() && self.table.zone_lighting().is_some()
    }

    /// The two colours the visualiser lookup is written with: the cross-faded `EQ colour tint`
    /// for the bar segments and `EQ analogue colour tint` for the smooth slots
    /// (`Environment_UpdateStageBlend`, `docs/ghidra/functions/ps3-hdfury-eu/zone-equaliser.md`,
    /// "The colours"; read live against the lookup's texels, confidence 90). `None` where the stage
    /// authors no `EQ colour tint`; a stage with no analogue tint leaves its smooth slots dark.
    #[must_use]
    pub fn eq_tints(&self) -> Option<mesh_render::zone::EqTints> {
        let palette = self.palette();
        let [r, g, b, _] = palette.eq_colour_tint?;
        Some(mesh_render::zone::EqTints {
            bars: [r, g, b],
            smooth: palette
                .eq_analogue_colour_tint
                .map(|[r, g, b, _]| [r, g, b]),
        })
    }

    /// The equaliser target's bar colour: [`Self::palette`]'s cross-faded `EQ colour tint`,
    /// which `Environment_UpdateStageBlend` blends from stage `n` and the stage before
    /// (`docs/ghidra/functions/ps3-hdfury-eu/zone-equaliser.md`, "The colours"; read live,
    /// confidence 90).
    #[must_use]
    pub fn equaliser_tint(&self) -> Option<[u8; 4]> {
        self.palette().eq_colour_tint
    }

    /// The equaliser style of the requested stage, see [`crate::zone_equaliser::style`].
    #[must_use]
    pub fn equaliser_style(&self) -> Option<u8> {
        crate::zone_equaliser::style(self.blend.requested)
    }

    /// What the load report says about this table.
    #[must_use]
    pub fn describe(&self) -> String {
        let stages = self.table.stages.len();
        let first = self
            .table
            .stages
            .values()
            .next()
            .map_or("?", |stage| stage.name.as_str());
        let last = self
            .table
            .stages
            .values()
            .next_back()
            .map_or("?", |stage| stage.name.as_str());
        let ladder = match self.stages {
            _ if self.lap_stages => format!(
                "stepping one stage per completed lap from stage {} (Detonator's stage counter)",
                self.blend.current,
            ),
            Some(stages) => format!(
                "escalating off this title's own {}-record zone-number ladder, starting on \
                 stage {} ({})",
                stages.records.len(),
                self.blend.current,
                stages.class_for(0).unwrap_or("?"),
            ),
            None => format!(
                "resting on stage {} because what selects a stage during a race is not \
                 recovered on this title",
                self.blend.current,
            ),
        };
        // The one recovered binding, reported so a load says what the
        // original's shader would receive even though nothing draws it.
        let tint = match self.scene_tint() {
            Some([r, g, b, w]) => {
                format!("; fogColour would read [{r}, {g}, {b}, {w}] from Scene.Texture Colour")
            }
            None => String::new(),
        };
        // What the Zone material term will actually add, so a load says
        // whether it draws and, when it does not, which input was missing.
        let zone = {
            let uniform = self.zone_uniform();
            let (decoded, named) = self.stage_art_counts();
            let (scene_decoded, scene_named) = self.stage_scene_art_counts();
            if uniform.enabled > 0.0 {
                let [r, g, b, _] = uniform.track.effect;
                let [sr, sg, sb, _] = uniform.scene.effect;
                let [u, v] = uniform.uv_scale;
                // A stage whose `Texture Colour` is black multiplies that
                // group's texture term out. Said plainly rather than reported
                // as a draw, because it is the file's own statement and not a
                // failure: `Start` authors Scene that way, so its environment
                // is dark around a lit road.
                let describe = |group: &str, [r, g, b]: [f32; 3]| {
                    if [r, g, b] == [0.0; 3] {
                        format!(
                            "{group} chunks black, this stage authoring {group}.Texture Colour black"
                        )
                    } else {
                        format!("{group} chunks zoneEffect [{r}, {g}, {b}]")
                    }
                };
                format!(
                    "; the Zone recolour draws {} and {}: stage {} art of {decoded}/{named} \
                     track and {scene_decoded}/{scene_named} scene, zone UV scale [{u}, {v}]",
                    describe("Track", [r, g, b]),
                    describe("Scene", [sr, sg, sb]),
                    self.blend.current,
                )
            } else if self.paints_growing() {
                "; the road and the scenery in the stage's growing paint".to_string()
            } else {
                let missing = if self.table.zone_uv_scale().is_none() {
                    "the file authors no Texture U/V scale"
                } else if self.stage_art().is_none() {
                    "this stage has no decoded texture"
                } else {
                    "this stage authors no Track.Texture Colour"
                };
                format!("; the Zone recolour draws nothing - {missing}")
            }
        };
        format!(
            "{}: the Zone colour grade, {stages} stage(s) from {first} to {last}; \
             {ladder}{tint}{zone}",
            self.entry
        )
    }
}

#[cfg(test)]
mod tests;

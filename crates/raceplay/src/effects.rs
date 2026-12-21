//! Every craft's exhaust, the particle stage the disc's own effects play on,
//! and the sparks a contact throws.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;

mod vertices;

/// Where a trail-hit burst sits on a struck craft: on its hull, facing the
/// contact.
///
/// The original parents the system to the nearest of ten attachment nodes at
/// `craft + 0x79d0..+0x79f4`, so it rides the ship. This engine has no such
/// nodes, so it puts the burst on the craft's own bounding sphere in the
/// direction of the contact - where the nearest of those nodes would be - and
/// re-spawns it every tick, which is what makes it follow.
///
/// **`reach` unconditionally, never the distance to the contact.** Clamping to
/// `min(|contact - centre|, reach)` was the second wrong answer here, and it is
/// a no-op precisely when it matters: the burst only fires when the craft is
/// *within* reach of the ribbon, so the clamp always picked the distance and
/// left the burst sitting on the trail - which is exactly how it looked.
pub(super) fn hull_contact_point(centre: Vec3, contact: Vec3, reach: f32) -> Vec3 {
    (contact - centre)
        .try_normalize()
        .map_or(centre, |direction| centre + direction * reach)
}

/// Every `Data\Psys` effect this race loads, and what triggers it.
///
/// **The list is the trigger set, not the asset set.** There are 35 effects on
/// the PSP disc, 41 on the PS2 one and 82 on HD's; what decides whether one
/// appears here is whether the *executable's* reason for playing it has been
/// recovered, because an effect with no recovered trigger would just be this
/// engine guessing when to fire it. `crates/raceplay/tests/psys_inventory_ground_truth.rs`
/// holds every effect on the PSP and PS2 discs against this list and fails if
/// one is neither played nor explicitly recorded as having no recovered
/// trigger; on HD it only checks that every name here is really on the disc -
/// see that test's `mod hd` doc comment for why the fuller three-bucket sweep
/// does not run there yet.
///
/// **The two [`Trigger::TrailHitship`] variants are the one exception**, and a
/// narrow one: their consumer, spawner and colour select are all read, and
/// only the geometric *test* - which runs in the `Trails` SPU job - is not.
/// Nothing about the effect is invented, only the moment it fires, and
/// [`crate::RaceView::advance_trail_hits`] names each approximation. The red variant is
/// authored only in HD's Fury archive (`DATA06`) - the inventory test's
/// `hd::the_red_hit_spark_variant_is_only_in_the_fury_archive` pins the disc's
/// own archive membership, independent of the executable's variant-select
/// instruction engine-trail.md reads.
///
/// **It is derived, and a superset across titles.** Every name any title's
/// [`oag_title::Effects`] table carries, each once. A race loads only its own
/// title's names - [`oag_title::Effects::names`] - and resolves each
/// [`Trigger`] to its loaded effect once, in [`EffectHandles`]. An entry
/// absent from the mounted archives is reported by the loader and skipped, so
/// naming a PS2-only effect costs a PSP race one report line and nothing
/// else.
pub const RACE_EFFECTS: RaceEffects = RaceEffects;

/// The names [`RACE_EFFECTS`] holds, derived once from the titles' tables. A
/// unit type behind a `const` so the list reads as the array it replaced:
/// `RACE_EFFECTS.iter()`, `.contains(..)`, `for name in RACE_EFFECTS`.
#[derive(Debug, Clone, Copy)]
pub struct RaceEffects;

static RACE_EFFECT_NAMES: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| {
    let mut names: Vec<&'static str> = Vec::new();
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
    ] {
        for name in title.effects.names() {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
});

impl RaceEffects {
    /// Every name, in first-seen order.
    pub fn iter(self) -> std::slice::Iter<'static, &'static str> {
        RACE_EFFECT_NAMES.iter()
    }

    /// Whether `name` is one of them.
    #[must_use]
    pub fn contains(self, name: &&str) -> bool {
        RACE_EFFECT_NAMES.contains(name)
    }

    /// How many there are.
    #[must_use]
    pub fn len(self) -> usize {
        RACE_EFFECT_NAMES.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(self) -> bool {
        RACE_EFFECT_NAMES.is_empty()
    }
}

impl IntoIterator for RaceEffects {
    type Item = &'static str;
    type IntoIter = std::iter::Copied<std::slice::Iter<'static, &'static str>>;

    fn into_iter(self) -> Self::IntoIter {
        RACE_EFFECT_NAMES.iter().copied()
    }
}

impl Race {
    /// Whether any of the craft's own authored hull points is inside the
    /// ribbon - the trail-hit test.
    ///
    /// **The hull's own points, not a sphere around it.** This first tested the
    /// craft's centre against the ribbon within
    /// [`RaceView::hull_reach`] + [`FIN_HALF_WIDTH`](exhaust::hd::FIN_HALF_WIDTH),
    /// and a player reported the sparks firing before the craft touched the
    /// trail: that reach is the origin-to-nozzle distance, about half a hull
    /// *length*, so as a radius it reaches well past a hull that is far
    /// narrower than it is long. The `Ship Collision Fx` locators are points on
    /// the hull itself, so asking whether one of *them* is within the ribbon's
    /// measured half-width is both tighter and made of authored data. A hull
    /// that authors none falls back to the sphere.
    #[doc(hidden)]
    #[must_use]
    pub fn trail_touches_for_tests(&self, slot: usize, owner: usize) -> bool {
        self.view.trail_touches(&self.core, slot, owner)
    }

    /// [`RaceView::hull_reach`] for one slot, for the test that measures how much
    /// tighter the anchor test is than the sphere it replaced.
    #[doc(hidden)]
    #[must_use]
    pub fn hull_reach_for_tests(&self, slot: usize) -> f32 {
        self.view.hull_reach[slot]
    }

    /// One craft's HD trail geometry this frame, empty unless this race's
    /// ribbon is HD's own tube (and then until the ring fills).
    ///
    /// The brightness handed down is `intensity * speed_ramp` - the product
    /// HD's `EngineFlare_Update` writes into the trail block every frame,
    /// and both factors are the same quantities [`Exhaust`] already tracks
    /// with HD's own constants (rise 0.25/s, fall 0.5/s; floor 100 km/h,
    /// span 500).
    #[must_use]
    pub fn hd_trail_vertices(&self, slot: usize) -> Vec<oag_fx::exhaust::TrailVertex> {
        let mut out = Vec::new();
        self.extend_hd_trail_vertices(&mut out, slot);
        out
    }

    /// [`Self::hd_trail_vertices`], appended to a list the caller owns - the
    /// form the renderer uses, for the reason
    /// [`oag_fx::exhaust::Exhaust::extend_trail_vertices`] gives.
    pub fn extend_hd_trail_vertices(
        &self,
        out: &mut Vec<oag_fx::exhaust::TrailVertex>,
        slot: usize,
    ) {
        if !self.view.hd_trail_active {
            return;
        }
        let exhaust = &self.view.exhaust[slot];
        // HD's ramp, not Pulse's: the gained speed field saturates it near
        // 400 km/h, so a craft at pace trails at or near full brightness -
        // see `hd::RibbonLaw::speed_ramp` and the live table on engine-trail.md.
        let law = self.view.hd_trail[slot].law();
        let brightness = exhaust.intensity() * law.speed_ramp(exhaust.speed_kmh());
        let s01 = law.speed01(
            exhaust.speed_kmh(),
            if exhaust.engine_on() { 1.0 } else { 0.0 },
        );
        self.view.hd_trail[slot].extend_vertices(
            out,
            self.trail_head_of(slot),
            brightness,
            s01,
            self.view.hd_trail_red[slot],
        );
    }

    /// Whether this race draws HD's trail tube instead of the PSP ribbon.
    #[must_use]
    pub fn hd_trail_active(&self) -> bool {
        self.view.hd_trail_active
    }

    /// One craft's HD flame blends, for the flare model's group scales.
    #[must_use]
    pub fn hd_flame_of(&self, slot: usize) -> &exhaust::hd::Flame {
        &self.view.hd_flame[slot]
    }

    /// One craft's sprite-flare quad: `Engine_Flare_Rich.gtf` at the nozzle,
    /// a 4:1 streak sized and faded by `EngineFlare_RenderTick`'s own law
    /// (`oag_fx::exhaust::hd::Sprite`). Empty off HD, where no locator
    /// exists, for the craft the camera follows, and when the nozzle faces
    /// away from the eye.
    ///
    /// **Never for the viewing player's own craft.** The original's draw
    /// tests the craft's owning local player against the current view and
    /// turns the player's own craft away before any of the fade math -
    /// measured on every one of 30 frames for the player and none of 210 for
    /// the seven AI crafts (`docs/ghidra/functions/ps3-hdfury-eu/
    /// engine-trail.md`, "Tenth session", confidence 92). The craft this
    /// engine's one view belongs to is slot 0: [`Race::view`] frames
    /// [`SimRace::ship`], which is `ships[0]`, and a `CameraOverride` pose is
    /// still that player's view, so slot 0 is skipped under one too.
    #[must_use]
    pub fn hd_sprite_quad(
        &self,
        slot: usize,
        right: Vec3,
        up: Vec3,
        view_projection: Mat4,
    ) -> SpriteQuad {
        if !self.view.hd_trail_active
            || slot == FOLLOWED_SLOT
            || self.view.hd_sprite[slot].tuning().has_query()
        {
            return SpriteQuad::default();
        }
        let Some(nozzle) = self.view.nozzle_of(&self.core, slot) else {
            return SpriteQuad::default();
        };
        // The camera's forward and position, both read out of the view
        // matrix: `right` and `up` are its rows 0 and 1, and for an
        // orthonormal basis row 2 is the camera's own +Z, which looks
        // backward - so the view direction is its negation.
        let camera = self.view.view(&self.core);
        let forward = -Vec3::new(camera.x_axis.z, camera.y_axis.z, camera.z_axis.z);
        let eye = camera.inverse().w_axis.truncate();
        // The hull's axis as this draw places it (`RaceView::body_between`).
        let nozzle_axis = -self.view.body_between(&self.core, slot).forward();
        let sprite = &self.view.hd_sprite[slot];
        let Some(fade) = sprite.fade(
            (nozzle - eye).length(),
            exhaust::hd::sprite_view_dot(forward, nozzle_axis),
        ) else {
            return SpriteQuad::default();
        };
        // The half-height is in the tuning file's model space, as `Flare
        // Radius` is - `nozzle` already carries the craft's 0.75 global scale
        // through `model_matrix_of`, so the size needs the same factor or it
        // draws larger than the hull it sits on (engine-trail.md, "Eighth
        // session").
        let mut half_height = sprite.half_height(fade) * exhaust::CRAFT_ROW_SCALE;
        // 2048 clamps the bottom edge's length on screen, after the divide.
        let edge = right * (half_height * exhaust::hd::SPRITE_ASPECT);
        let corner = |side: f32| {
            let clip = view_projection * (nozzle + edge * side - up * half_height).extend(1.0);
            clip.truncate() / clip.w
        };
        let edge_ndc = (corner(1.0) - corner(-1.0)).truncate().length();
        half_height = sprite.tuning().clamped_half_height(half_height, edge_ndc);
        exhaust::hd::sprite_quad(nozzle, right, up, half_height, fade).into()
    }

    /// 2048's sprite flares for this view: what the law holds before the visibility query
    /// (the query, `Opacity Max`, the size and its clamp follow on the GPU, in
    /// `oag_fx::sun_flare`), or `None` where the title draws its sprite as HD does or no craft
    /// has one. `skip` names the crafts the scene draws none for (a wreck).
    #[must_use]
    pub fn sprite_flares(
        &self,
        projection: Mat4,
        skip: impl Fn(usize) -> bool,
    ) -> Option<oag_fx::sun_flare::Sprites> {
        let tuning = self.view.hd_sprite[0].tuning();
        if !self.view.hd_trail_active || !tuning.has_query() {
            return None;
        }
        let camera = self.view.view(&self.core);
        let forward = -Vec3::new(camera.x_axis.z, camera.y_axis.z, camera.z_axis.z);
        let eye = camera.inverse().w_axis.truncate();
        // Off the lens the view draws with, so speed, the player's FOV setting and a split's
        // shape all reach the window.
        let view_scale = tuning.view_scale(1.0 / projection.y_axis.y);
        let crafts: Vec<_> = (0..self.core.sim.ship_count() as usize)
            .filter(|&slot| slot != FOLLOWED_SLOT && slot < oag_fx::sun_flare::MAX_SPRITES)
            .filter(|&slot| !skip(slot))
            .filter_map(|slot| {
                let centre = self.view.nozzle_of(&self.core, slot)?;
                let axis = -self.view.body_between(&self.core, slot).forward();
                let sprite = &self.view.hd_sprite[slot];
                let tick = self.core.sim.world.tick;
                let clock = self
                    .view
                    .flare_delays
                    .get(slot)
                    .copied()
                    .flatten()
                    .map_or(0.0, |law| super::flare_start::clock(&law, tick));
                let base = sprite.base_alpha(
                    (centre - eye).length(),
                    exhaust::hd::sprite_view_dot(forward, axis),
                    clock,
                    view_scale,
                )?;
                // The node's forward row: the model's nose as the hull is drawn, its scale on it.
                let row = self
                    .view
                    .ship_model_matrix_of(&self.core, slot)
                    .transform_vector3(Vec3::Z);
                let velocity = self.core.sim.world.ships[slot].physics.body.linear_velocity;
                Some(oag_fx::sun_flare::SpriteCraft {
                    slot,
                    centre,
                    probe: exhaust::hd::sprite_query_centre(centre, row, velocity),
                    base,
                    jitter: sprite.jitter(),
                })
            })
            .collect();
        Some(oag_fx::sun_flare::Sprites {
            law: oag_fx::sun_flare::SpriteLaw {
                radius_min: tuning.radius_min,
                radius: tuning.radius,
                jitter_span: tuning.radius_jitter,
                opacity_max: tuning.opacity_max,
                size_clamp: tuning.size_clamp.unwrap_or(f32::MAX),
                scale: exhaust::CRAFT_ROW_SCALE,
                aspect: exhaust::hd::SPRITE_ASPECT,
                cutoff: exhaust::hd::SPRITE_QUERY_CUTOFF,
                occluder_radius: tuning.occluder_radius,
            },
            crafts,
        })
    }

    /// Turns every craft's glow on, for a picture that stands for a moment mid-race
    /// (a posed capture runs no tick, so its grid clock says nothing).
    pub fn light_engine_glows(&mut self) {
        self.view
            .hd_sprite
            .iter_mut()
            .for_each(exhaust::hd::Sprite::start_now);
    }

    /// Whether this title's sprite flare skips a destroyed craft.
    #[must_use]
    pub fn sprite_hidden_on_a_wreck(&self) -> bool {
        self.view.hd_sprite[0].tuning().hidden_on_a_wreck()
    }

    /// One craft's shield shell, by slot.
    #[must_use]
    pub fn shield_of(&self, slot: usize) -> &ShipShield {
        &self.view.shield[slot]
    }

    /// The **player's** exhaust animation state.
    ///
    /// Slot 0, which is what every capture and every pinned exhaust number is
    /// taken against. [`Self::exhaust_of`] is the one to reach for when drawing
    /// the field.
    #[must_use]
    pub fn exhaust(&self) -> &Exhaust {
        &self.view.exhaust[0]
    }

    /// One craft's exhaust animation state.
    ///
    /// Indexed by ship slot, the player at 0. A slot past [`RaceSim::ship_count`]
    /// holds a cold `Exhaust` that nothing advances - drawn, it would be an
    /// invisible flare at whatever pose an unused ship slot carries, so a caller
    /// iterating the field bounds itself by `ship_count` the way the hull draw
    /// does.
    ///
    /// # Panics
    ///
    /// If `slot` is not a ship slot.
    #[must_use]
    pub fn exhaust_of(&self, slot: usize) -> &Exhaust {
        &self.view.exhaust[slot]
    }

    /// Held throttle on the original's `0..=100` scale, for
    /// [`Race::force_boost_state`]'s synthetic warmup.
    ///
    /// **This constant exists because a `1.0` here was a 100x bug**, found by
    /// the first numeric comparison of our exhaust state against a capture's
    /// (`oag-game --trace-out` against `data/traces/pad0-boost.csv`). The live
    /// path at [`Race::tick`] passes `ship.thrust`, and
    /// `oag_physics::ship::Ship::thrust` is documented as the raw `0..=100`
    /// throttle the original stores at `craft+0x2b8` - the capture reads
    /// `throttle = 100` at the compared tick. Passing `1.0` charged the boost
    /// accumulator at `1/3000` per tick instead of `100/3000`, so a posed frame
    /// never left the speed ramp's floor: `0.5436` against the original's
    /// saturated `1.0000`, an error that did **not** move when the pose age was
    /// corrected, which is what proved it was the code rather than the
    /// parameter.
    ///
    /// A named constant rather than a bare `100.0` so the scale is stated where
    /// it is used; the two are easy to confuse precisely because
    /// `ShipControls::thrust` on the *input* side is `0.0..=1.0`.
    const FULL_THRUST: f32 = 100.0;

    /// Drives the exhaust to the state a speed pad entry `age` seconds ago
    /// would leave it in - `CaptureOptions::pose_boost`.
    ///
    /// Replays [`Exhaust::advance`] at the fixed step rather than poking
    /// fields: enough ticks of full thrust to reach `entry_intensity`,
    /// [`Exhaust::boost`] on the entry edge, then `age` more seconds of the
    /// same advance, so the flare size, the plume reveal timer and the flicker
    /// generator all sit exactly where a real crossing puts them.
    ///
    /// `entry_intensity` is `None` for a saturated ramp, which is what a craft
    /// that has been racing for four seconds or more actually has. **Pass the
    /// measured value when comparing against a capture taken after a
    /// teleport**: `psp-drive.py place` leaves the flare's ramp wherever the
    /// craft's idle time left it. That is not a cosmetic difference -
    /// intensity sets the flare's resting half-size through
    /// `(i * 0.6 + 0.4) * 2.5` (`1.2` against a saturated `2.5`) and every one
    /// of the ribbon's three staggered layer alphas - so a saturated render
    /// against an unsaturated capture differs in *state* before it differs in
    /// anything a renderer does.
    ///
    /// Matching only the entry value is enough to match the whole curve,
    /// because the ramp climbs at the same recovered `0.25`/s on both sides
    /// through the posed age. **That rate is now confirmed numerically**: the
    /// capture's own per-tick rise reads `0.0041708`, and `0.25 / 59.94` is
    /// `0.0041708`.
    ///
    /// **Pass the intensity of the tick *before* the pad fires, not the entry
    /// tick's.** [`Exhaust::boost`] arms the timer and the *next* `advance`
    /// is the entry tick - it both decays `boost_timer` by one step and raises
    /// intensity by one step, which is exactly what the capture's entry row
    /// already shows (`boost_timer` reads `0.783316`, i.e. `0.8 - dt`, not
    /// `0.8`). So passing the entry row's own intensity counts that tick twice.
    /// Measured on `pad0-boost.csv` tick 62: the entry row's `0.1292277` lands
    /// `+0.0080` high, the row before it (`0.1250567`) lands `+0.0003` - and
    /// that remainder is the fixed-60 Hz against variable-59.94 Hz difference
    /// [ADR-0007](../../../docs/architecture/adr/0007-fixed-timestep-vs-original.md)
    /// accepts, not a model error.
    ///
    /// `speed` is `None` for the racing `120` units/s. It reaches the picture
    /// only through the speed ramp's floor on the boost accumulator, so it
    /// matters when a capture's speed is far from that.
    pub fn force_boost_state(
        &mut self,
        age: f32,
        entry_intensity: Option<f32>,
        speed: Option<f32>,
    ) {
        let speed = speed.unwrap_or(120.0);
        // Whole ticks, then a **short final tick** for the remainder, so the
        // ramp lands exactly on `target` instead of up to one tick past it.
        //
        // `ceil` overshoots: a capture comparison measured `intensity` `+0.0041` high,
        // one whole tick of `INTENSITY_RISE * dt`, purely from rounding the warmup
        // up. Still a replay of `advance` rather than a poked field - the
        // principle this function is built on - because a shortened step is
        // something the original's own variable timestep does anyway.
        let target = entry_intensity.unwrap_or(1.0).clamp(0.0, 1.0);
        let ticks = target / exhaust::INTENSITY_RISE / self.core.sim.dt;
        // **The player's, and only the player's.** A pose comparison is against
        // one captured craft; posing the whole field would put seven opponents
        // into a boost the capture says nothing about.
        let (player, rng) = (&mut self.view.exhaust[0], &mut self.view.exhaust_rng[0]);
        for _ in 0..(ticks.floor() as u32) {
            player.advance(self.core.sim.dt, Self::FULL_THRUST, speed, rng);
        }
        let remainder = (ticks - ticks.floor()) * self.core.sim.dt;
        if remainder > 0.0 {
            player.advance(remainder, Self::FULL_THRUST, speed, rng);
        }
        player.boost(exhaust::BOOST_SECONDS);
        // The zoom-streak pulse at the same age, so a posed frame shows the ring at the
        // `E` a paused capture of the original shows that long after the trigger.
        if let Some(pulse) = &mut self.view.zoom {
            pulse.pose_boost(age, self.core.sim.dt);
        }
        let aged = (age / self.core.sim.dt).round() as u32;
        for _ in 0..aged {
            player.advance(self.core.sim.dt, Self::FULL_THRUST, speed, rng);
        }

        // **A posed frame otherwise has no ribbon at all, and that silently
        // wrecks a boost comparison.** `Trail_DrawRibbon` refuses to draw until
        // its ring is full, our [`Exhaust::trail_ready`] reproduces that, and a
        // `--pose-from --ticks 0` capture never runs a tick that would push a
        // sample - so every posed frame before this was missing the one element
        // that carries the exhaust's colour. Measured on the first real pad
        // capture: the original's rear reads magenta (mean `(224, 164, 217)`,
        // peaks near `(252, 109, 214)`, red and blue both far above green) over
        // 6,355 pixels of one frame, against 491 pixels of blue-dominant violet
        // `(180, 141, 229)` in ours - and most of that difference was the
        // missing ribbon, not the flare or the plume.
        //
        // The history is laid down straight, back along the nozzle's own axis at
        // `speed * dt` per sample, oldest pushed first. That is exactly what a
        // real run produces here: a speed pad sits on a straight, and over the
        // ten ticks a full ring spans the captured positions are collinear to
        // far below a pixel. It is a *capture* approximation and nothing in the
        // game uses it - a real race pushes one true sample per tick from
        // `Race::tick`.
        if let Some(nozzle) = self.nozzle() {
            let back = -self.core.ship().physics.body.forward();
            self.view.exhaust[0].clear_trail();
            for k in (0..self.view.exhaust[0].trail_samples_kept()).rev() {
                let behind = back * (speed * self.core.sim.dt * k as f32);
                self.view.exhaust[0].push_trail(nozzle + behind, back);
            }
            // The HD tube on the same straight-line terms, when it is the
            // ribbon this race draws.
            if self.view.hd_trail_active && !self.view.no_ribbon[0] {
                let up = self.core.ship().physics.body.up();
                let s01 = self.view.hd_trail[0]
                    .law()
                    .speed01(self.view.exhaust[0].speed_kmh(), 1.0);
                self.view.hd_trail[0].clear();
                self.view.hd_trail[0].aim(-back);
                for k in (0..exhaust::hd::SAMPLES).rev() {
                    let behind = back * (speed * self.core.sim.dt * k as f32);
                    self.view.hd_trail[0].push(nozzle + behind, up, s01);
                }
            }
        }
    }
}

impl RaceSim {
    /// Ticks of exhaust history a race shot's warm-up lays down: the intensity's full climb
    /// ([`exhaust::INTENSITY_RISE`] per second from cold) plus a full HD tube, so the plume has
    /// reached the level a craft already racing holds and both ribbons are full.
    #[must_use]
    pub fn field_warm_up_ticks(&self) -> u32 {
        (1.0 / exhaust::INTENSITY_RISE / self.dt).ceil() as u32 + exhaust::hd::SAMPLES as u32
    }
}

impl Race {
    /// Gives every craft the exhaust history of a craft that has been flying at `velocities[slot]`
    /// - `--field-warmup`, for a race shot of a mid-race frame of the original.
    ///
    /// A posed capture runs no tick, so a craft has no trail and a cold plume however fast the
    /// original's was flying. This replays the exhaust alone (no physics, AI, pad, lap or
    /// weapon step, no clock) for `ticks` steps, each craft on a straight path that ends exactly
    /// on the pose it holds now, at its captured velocity, so `trail_head_of` and the drawn hull
    /// agree and nothing but the exhaust has moved.
    ///
    /// **And the trail-hit burst with it.** A craft the capture caught inside a rival's ribbon
    /// carries the original's burst on its nose, re-raised every frame it stays inside
    /// (`docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`, "The trail-hit burst, measured").
    /// On an HD race each replayed tick therefore also runs the effect stage and then
    /// [`crate::RaceView::advance_trail_hits`], in the order a real tick runs them, so a posed frame shows
    /// the burst at the age a racing frame would. Off HD the stage is left alone.
    ///
    /// **Chosen, not measured:** the straight path and the fixed heading (the original's craft
    /// had curved), and full thrust for every craft: the player's throttle reads 100 in the
    /// capture, an opponent's is not read from RAM. The velocities are read.
    ///
    /// `boost_age` is the player's boost, as `--pose-boost` states it: seconds since the pad was entered (the flare's
    /// timer counts *down* from [`exhaust::BOOST_SECONDS`], so the original's remaining `t` is an age of `0.8 - t`).
    /// It arms [`Exhaust::boost`] on the player's exhaust that many ticks before the replay ends, so the plume's reveal
    /// timer, the flare and the ribbon's layers run on the same warmed trail a real crossing leaves, where
    /// [`Self::force_boost_state`] clears that trail and lays a straight one. `None` leaves every craft unboosted.
    pub fn warm_up_field(&mut self, velocities: &[Vec3], ticks: u32, boost_age: Option<f32>) {
        let count = (self.core.sim.world.ship_count as usize).min(velocities.len());
        let at: Vec<Vec3> = (0..count)
            .map(|slot| self.core.sim.world.ships[slot].physics.body.position)
            .collect();
        // What the replay borrows from each craft and hands back, so the frame is drawn
        // from the craft the capture posed and not from one flying at the replay's speed.
        let before: Vec<(Vec3, f32)> = (0..count)
            .map(|slot| {
                let ship = &self.core.sim.world.ships[slot].physics;
                (ship.body.linear_velocity, ship.thrust)
            })
            .collect();
        for slot in 0..count {
            self.view.exhaust[slot] = Exhaust::new();
            self.view.clear_trails(slot);
        }
        // `force_boost_state`'s order: arm, then `aged` advances (the first is the entry tick).
        let aged = boost_age.map(|age| (age / self.core.sim.dt).round() as u32);
        for behind in (0..ticks).rev() {
            if aged == Some(behind + 1) {
                self.view.exhaust[0].boost(exhaust::BOOST_SECONDS);
            }
            for slot in 0..count {
                let ship = &mut self.core.sim.world.ships[slot].physics;
                ship.body.position =
                    at[slot] - velocities[slot] * (self.core.sim.dt * behind as f32);
                ship.body.linear_velocity = velocities[slot];
                ship.thrust = Self::FULL_THRUST;
            }
            if self.view.trail_hits_on() {
                self.view.advance_stage(self.core.sim.dt);
            }
            self.view.advance_exhausts(&self.core);
            self.view.advance_trail_hits(&self.core);
        }
        if aged == Some(0) {
            self.view.exhaust[0].boost(exhaust::BOOST_SECONDS);
        }
        if let (Some(age), Some(pulse)) = (boost_age, &mut self.view.zoom) {
            pulse.pose_boost(age, self.core.sim.dt);
        }
        for (slot, (velocity, thrust)) in before.into_iter().enumerate() {
            let ship = &mut self.core.sim.world.ships[slot].physics;
            ship.body.linear_velocity = velocity;
            ship.thrust = thrust;
        }
    }

    /// The circuit's placed effects.
    #[must_use]
    pub fn scenery_fx(&self) -> &super::scenery_fx::SceneryFx {
        &self.view.scenery_fx
    }

    /// The pool the rocket effects play in.
    #[must_use]
    pub fn stage(&self) -> &psys::Stage {
        &self.view.stage
    }

    /// Whether this source authors an engine flare as a particle effect, and
    /// it loaded.
    ///
    /// The renderer asks this to decide whether to draw
    /// [`oag_fx::exhaust`]'s procedural flare quad: drawing both would
    /// put an invented glow on top of the authored one, which is the exact
    /// thing `CLAUDE.md`'s do-not-invent rule forbids. The trail ribbon and
    /// the boost plume are unaffected - the PS2's effect is the *flare*, and
    /// neither of those has an authored counterpart on either disc.
    #[must_use]
    pub fn engine_flare_effect(&self) -> bool {
        self.view.handles.get(Trigger::EngineFlare).is_some()
    }

    /// How many spark bursts the contact rule has triggered.
    ///
    /// Independent of whether an effect was loaded to play them - see
    /// [`RaceView::sparks_ignitions`].
    #[must_use]
    pub fn spark_ignitions(&self) -> u32 {
        self.view.contact.ignitions
    }

    /// The collision sparks' current particle pool.
    #[must_use]
    pub fn sparks(&self) -> &psys::System {
        &self.view.contact.sparks
    }
}

impl SimRace {
    /// Whether the player's craft is mid-explosion.
    ///
    /// A *level*, like [`Self::shield_is_up`] and for the same reason:
    /// `Ship_SetState`'s case 4 opens `~BLOWUP` with a handle and keeps it at
    /// `craft+0xcac`, so it is a held voice rather than a one-shot. See
    /// [zone-mode.md](../../../docs/ghidra/functions/psp-pulse-usa/zone-mode.md).
    ///
    /// **Where the original releases that handle is unread**, so this port ties
    /// the voice to the state's own recovered `0.5 s` - the shortest lifetime
    /// the evidence supports, and stated rather than assumed. If the original
    /// turns out to hold it through state 5 as well, this predicate is the one
    /// line that changes.
    #[must_use]
    pub fn craft_is_exploding(&self) -> bool {
        // HD's destruction is `EXPLBIG_PC` and `~SHIP_DESTROYED`, never `~BLOWUP`
        // (`destroyed_cues`).
        // A Zone end plays `shipdestroy` and no other cue (`zone-destroy.md`, row Z5).
        matches!(
            self.sim.destroyed.sound,
            oag_title::destroyed::DestroyedSound::Blowup
                | oag_title::destroyed::DestroyedSound::BlowupAndBlasts
        ) && self.sim.zone_end().is_none()
            && self.ship().physics.craft_state == oag_physics::CraftState::Destroyed
    }
}

impl RaceSim {
    /// Whether `slot`'s craft is blowing up: the level the pad's explosion
    /// pattern rises on.
    #[must_use]
    pub fn craft_destroyed(&self, slot: usize) -> bool {
        self.world
            .ships
            .get(slot)
            .is_some_and(|ship| ship.physics.craft_state == oag_physics::CraftState::Destroyed)
    }
}

impl SimRace {
    /// Whether an Autopilot pickup is currently active under a person this
    /// machine's speakers are for ([`Self::heard_here`]).
    ///
    /// A *level*, the same shape [`Self::shield_is_up`] already is:
    /// `Ship_FireHeldWeapon`'s case 6 opens `~AUTOPILOT` with a handle at
    /// `entity+0x58`, so the voice's lifetime is this timer's, not an edge's.
    /// See [`oag_gameplay::cue::Cue::Autopilot`] and
    /// `docs/ghidra/functions/psp-pulse-usa/autopilot.md`'s
    /// "`Ship_FireHeldWeapon` opens both cues" section.
    #[must_use]
    pub fn autopilot_is_active(&self) -> bool {
        (0..oag_gameplay::MAX_PLAYERS).any(|slot| {
            self.sim.world.person_flown(slot)
                && self.heard_here(slot)
                && self.sim.world.ships[slot].autopilot_timer > 0.0
        })
    }
}

impl Race {
    /// Where the Quake wave is on the road, while one travels: the point
    /// [`oag_gameplay::cue::Cue::QuakeTravel`] is heard from.
    #[must_use]
    pub fn quake_point(&self) -> Option<oag_core::math::Vec3> {
        self.view.quake_point
    }

    /// The road's lift under the Quake wave this frame (at the draw alpha, see
    /// `between_ticks::road`), or
    /// [`QuakeWave::off`](oag_mesh_render::mesh_render::QuakeWave::off) with none in flight:
    /// what `Scene::quake` carries. It displaces only the surfaces whose vertex
    /// carries `quake`, which Wipeout HD's, 2048's and Omega's material readers mark.
    #[must_use]
    pub fn quake_wave(&self) -> oag_mesh_render::mesh_render::QuakeWave {
        self.view.quake_surface_drawn(&self.core)
    }

    /// The `+Y` of the Quake wave's effect frame, while one travels.
    #[must_use]
    pub fn quake_frame_up(&self) -> Option<oag_core::math::Vec3> {
        self.stage().up_of(self.view.quake_effect?)
    }

    /// Where the Quake wave's effect sits, while one travels: the road
    /// midpoint [`Self::quake_point`], plus the title's `QuakeLook::lift`.
    #[must_use]
    pub fn quake_anchor(&self) -> Option<oag_core::math::Vec3> {
        self.stage().anchor_of(self.view.quake_effect?)
    }

    /// The full-screen wash a detonation or the Quake is drawing this frame in the view being
    /// drawn, as `RGBA`, or `None` with none (and on a source that draws none).
    ///
    /// **The player's view alone.** The wash is one state, started and faded from the player's
    /// own events and camera (its falloff is measured from the player's eye), so another local
    /// seat's view does not wear it: before, the player's explosion or respawn washed every
    /// view of a split. **Chosen, not measured**: a seat has no wash of its own yet.
    ///
    /// **Never the view through a portal pair**: that is the world at the exit, and the
    /// wash is drawn once, over the view the portal's surface is in.
    #[must_use]
    pub fn screen_wash(&self) -> Option<[f32; 4]> {
        if self.view.viewpoints.through_portal() {
            return None;
        }
        let flash = match self.view.extra_viewpoint() {
            Some(_) => None,
            None => self.view.screen_flash.as_ref().and_then(|f| f.colour()),
        };
        // A module's `screen-fill` is the view's own slot's, so a seat wears its own.
        let fill = self
            .core
            .sim
            .extension_fill(self.view.viewed_slot(&self.core));
        match (flash, fill) {
            (flash, None) => flash,
            (None, fill) => fill,
            // Both are additive washes (colour times alpha added over the picture), so
            // together they are the sum, at full alpha.
            (Some(flash), Some(fill)) => {
                let add = |c: usize| flash[c] * flash[3] + fill[c] * fill[3];
                Some([add(0).min(1.0), add(1).min(1.0), add(2).min(1.0), 1.0])
            }
        }
    }
}

impl SimRace {
    /// Whether `slot`'s shield pickup is currently up.
    ///
    /// A *level*, not an edge, and that is what `~SHIELD` wants:
    /// `Shield_Activate` opens a looping voice with a handle and the shield's
    /// own expiry releases it, so the voice's lifetime is exactly this
    /// predicate's. The same timer gates the collision sparks - see
    /// [`Race::tick`] - so "the shell is up" is one fact read in two places.
    #[must_use]
    pub fn shield_is_up(&self, slot: usize) -> bool {
        self.sim
            .world
            .ships
            .get(slot)
            .is_some_and(|ship| ship.physics.shield_pickup_timer > 0.0)
    }
}

impl RaceSim {
    /// The track's speed-pad trigger volumes.
    ///
    /// Empty on a track that authors none, which is an ordinary state rather than
    /// a failure - see [`SimSetup::speedup_pads`].
    #[must_use]
    pub fn speedup_pads(&self) -> &[oag_vex::pads::PadVolume] {
        &self.speedup_pads
    }

    /// Seconds each weapon pad has left before it can hand out another
    /// pickup - `0.0` (or less) means armed and ready. Empty on a track with
    /// no weapon pads, or when the mode disarms them (`RaceSim::weapon_pads`'s
    /// own doc comment has why an empty list is the disarmed state rather
    /// than a per-tick check).
    ///
    /// One entry per weapon pad, in the track file's own node order - the
    /// same order `oag_mesh::mesh::Model::node_vertex_ranges` walks the
    /// weapon pad model in, which is what lets a caller pair position `i`
    /// here with that list's `i`-th vertex range.
    #[must_use]
    pub fn weapon_pad_refresh_left(&self) -> &[f32] {
        &self.weapon_pad_refresh_left
    }
}

impl Race {
    /// The player's `engine_flare` locator in **world** space, or `None` when the
    /// ship model carries no `Engine Flare` node.
    ///
    /// Composed through [`Race::ship_model_matrix`], which is the only correct
    /// route: the locator is authored in `.vex` model space, so it has to pick up
    /// [`MODEL_YAW`] exactly as the hull's vertices do. A nozzle built from
    /// `body.forward()` instead would be a half-turn out and would sit on the
    /// ship's nose.
    #[must_use]
    pub fn nozzle(&self) -> Option<Vec3> {
        self.view.nozzle_of(&self.core, 0)
    }

    /// Puts the player's craft on `position` and `orientation`, and carries its engine ribbon
    /// with it (the same rigid move, from the pose the craft has now).
    ///
    /// A posed capture that runs the clock and then restores the pose it started from would
    /// otherwise leave the ribbon hanging off the pose the craft had turned to. A wake's points are
    /// left in the air as the craft passes, so only this tick's goes along.
    pub fn place_player(&mut self, position: Vec3, orientation: Quat) {
        let body = &mut self.core.sim.world.ships[FOLLOWED_SLOT].physics.body;
        let turn = orientation * body.orientation.inverse();
        let from = body.position;
        body.position = position;
        body.orientation = orientation;
        self.view.exhaust[FOLLOWED_SLOT].move_rigidly(turn, from, position);
        if let Some(wake) = &mut self.view.wakes[FOLLOWED_SLOT] {
            wake.move_newest(turn, from, position);
        }
    }
}

/// The slot the one view belongs to: [`Race::view`] is built around
/// [`SimRace::ship`], which is `ships[0]`.
pub(super) const FOLLOWED_SLOT: usize = 0;

/// The exhaust flicker seed for one craft.
///
/// Slot 0 is [`EXHAUST_SEED`] itself and an opponent is that plus its slot, so
/// eight craft side by side on the grid do not flicker in lockstep. Adjacent
/// seeds are safe to use this way because `Rng::new` runs a SplitMix64 expansion
/// over the seed before the first draw, which is what decorrelates them; a raw
/// LCG would need a stride instead.
pub(super) fn exhaust_seed(slot: usize) -> u64 {
    EXHAUST_SEED + slot as u64
}

/// [`Race::hd_sprite_quad`]'s six vertices, or none, held in place and read as a slice.
#[derive(Clone, Copy, Debug, Default)]
pub struct SpriteQuad(Option<[oag_mesh::mesh::GpuVertex; 6]>);

impl From<[oag_mesh::mesh::GpuVertex; 6]> for SpriteQuad {
    fn from(quad: [oag_mesh::mesh::GpuVertex; 6]) -> Self {
        Self(Some(quad))
    }
}

impl std::ops::Deref for SpriteQuad {
    type Target = [oag_mesh::mesh::GpuVertex];

    fn deref(&self) -> &Self::Target {
        self.0.as_ref().map_or(&[], |quad| &quad[..])
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// One craft's `Ship Muzzle` locator in **world** space, through the same model
    /// matrix as [`Self::nozzle_of`]; `None` when its hull authors none. The
    /// locator is the simulation's (`oag_gameplay::world::Ship::muzzle`, where the
    /// bolt itself is released); the drawn matrix adds the display roll and lean.
    #[must_use]
    pub fn muzzle_of(&self, core: &SimRace, slot: usize) -> Option<Vec3> {
        let local = core.sim.world.ships.get(slot)?.muzzle?;
        Some(
            self.ship_model_matrix_of(core, slot)
                .transform_point3(local),
        )
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Advances every active craft's exhaust and lays down its trail sample.
    ///
    /// The original updates the exhaust inside the per-craft update, so all eight
    /// flares ramp, flicker and trail on their own state; this is that fan-out.
    /// A craft's ramp follows *its* thrust and *its* speed, so an opponent
    /// coasting into a corner dims while the leader on the straight does not.
    ///
    /// **Slot order, and slot 0 first.** Each craft draws from its own generator
    /// ([`exhaust_seed`]), so the order cannot change what any of them sees - but
    /// the player's stream is the one captures are pinned against, and keeping it
    /// first keeps the tick's shape the same as when the player was the only
    /// craft with a flare at all.
    ///
    /// The trail sample is one per tick, which is what `Trail_Update` does per
    /// frame - it takes no `dt` at all. The direction is the nozzle's own
    /// backwards axis, so a segment keeps the orientation the craft had when it
    /// was laid down rather than swinging with the current pose as the ship
    /// turns.
    ///
    /// **Zone mode does not read `ship.thrust` for this.** Confirmed live: the
    /// original shows a lit flare and a full trail with no button held at all,
    /// which `ship.thrust` alone cannot explain - it is the raw accelerate-button
    /// state `oag_physics::controls::update` writes every tick, and Zone's
    /// `Environment::auto_speed` (`crates/physics/src/forces.rs`) replaces the
    /// throttle entirely at the force law without touching it. Left wired to the
    /// button, `crates/raceplay/tests/zone_ground_truth.rs`'s
    /// `zone_speed_is_automatic_but_exhaust_intensity_still_follows_the_accelerate_button`
    /// caught exhaust intensity pinned at exactly `0.0` for 300 ticks at 374 km/h.
    /// So this mirrors `oag_physics::engine::engine`'s own four-corner gate -
    /// `grounded > 0.0` - rather than the button, which is the same condition the
    /// force law is already using to decide whether the auto-speed thrust applies
    /// this tick.
    pub(super) fn advance_exhausts(&mut self, core: &SimRace) {
        self.advance_zoom(core);
        for slot in 0..core.sim.world.ship_count as usize {
            if !core.sim.world.ships[slot].in_world() {
                continue;
            }
            let ship = &core.sim.world.ships[slot].physics;
            // Where the craft is drawn, so the reach below measures the nozzle against the
            // hull on the same pose while a correction glides out.
            let position = self.drawn_position(core, slot);
            let thrust = if core.sim.zone.is_some() && ship.grounded > 0.0 {
                oag_physics::controls::CONTROL_MAX
            } else {
                ship.thrust
            };
            let speed = ship.body.linear_velocity.length();
            let back = -ship.body.forward();
            self.exhaust[slot].advance(core.sim.dt, thrust, speed, &mut self.exhaust_rng[slot]);
            self.advance_wake(core, slot, position, thrust);
            if self.hd_trail_active {
                // HD's flame blends: the boost side opens on the same 0.2
                // gate the plume reveal reads - HD's own `DAT_008b2ff4` is
                // the PSP's `BOOST_GATE` value exactly.
                self.hd_flame[slot].advance(
                    thrust / oag_physics::controls::CONTROL_MAX,
                    self.exhaust[slot].boost_timer() > exhaust::BOOST_GATE,
                );
                let rng = &mut self.exhaust_rng[slot];
                self.hd_sprite[slot].advance(|| rng.next_f32());
                // And the engine light's jitter, off its own stream - see
                // `race::engine_light`.
                self.advance_engine_light_jitter(slot);
            }
            if let Some(nozzle) = self.nozzle_of(core, slot) {
                // How far this hull reaches from its own origin, in world
                // units: the trail-hit test's stand-in for the bounding sphere
                // HD hands its SPU job. Taken here because the nozzle is
                // already in hand and it is the one authored point on the hull
                // this engine knows the world position of.
                self.hull_reach[slot] = (nozzle - position).length();
                self.exhaust[slot].push_trail(nozzle, back);
                if self.hd_trail_active && !self.no_ribbon[slot] {
                    // HD's tube wants the craft's *up* (fin 0's axis) and the
                    // normalised speed its scroll and stretch ride on. The
                    // throttle share of `speed01` is authored against a 0..1
                    // throttle; this engine's thrust input is effectively
                    // binary, so on/off is the whole of it here.
                    let s01 = self.hd_trail[slot].law().speed01(
                        self.exhaust[slot].speed_kmh(),
                        if thrust > 0.0 { 1.0 } else { 0.0 },
                    );
                    self.hd_trail[slot].aim(-back);
                    self.hd_trail[slot].push(
                        nozzle,
                        core.sim.world.ships[slot].physics.body.up(),
                        s01,
                    );
                }
            }
        }
    }

    /// Fires `WO_TRAIL_HITSHIP` on a craft that has flown into a trail.
    ///
    /// **The mechanism is read; the test is not.** Wipeout HD's `Trails` SPU
    /// job raises a per-trail flag (bit 61 of the trail block's `+0x11d0`),
    /// `Trail_SpawnHitEffect` consumes it once a frame and spawns the system
    /// on the craft involved, and the red variant is chosen by the same
    /// `craft + 0x7d2c` byte that reddens the ribbon. All of that is
    /// decompiled (`docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`).
    /// What runs inside the SPU job is not, so **three things here are this
    /// engine's**, named rather than buried:
    ///
    /// 1. **The test.** A craft counts as in a trail when its centre comes
    ///    within its own [`RaceView::hull_reach`] plus the ribbon's measured
    ///    half-width of that trail's centre line
    ///    ([`exhaust::hd::Tube::nearest`]). Both terms are measured - the
    ///    reach from the craft's own authored nozzle locator, the half-width
    ///    from the running game - but that a sphere against a centre line is
    ///    the original's test is an assumption, taken because the SPU job is
    ///    handed exactly one bounding-sphere-shaped vec4 per craft and nothing
    ///    per fin. **A reach in the wrong space is what this got wrong first**:
    ///    `mesh::Model::radius` is a model-space AABB half-extent reading 69 to
    ///    379 on HD's hulls, which put every craft inside every trail from tick
    ///    0, fired 24 bursts on the grid and then never re-armed for the rest
    ///    of the race.
    /// 2. **The rate: every tick a craft is inside - measured.** A breakpoint
    ///    on the spawn call (`0x002e3b98`) in a running race fired once per
    ///    frame while the player sat in a rival's ribbon: 2.0 units of travel
    ///    between hits at 121.6 units a second. `WO_TRAIL_HITSHIP` is a
    ///    one-shot (duration 1 tick, 16 particles of 0.2..0.5 units), so the
    ///    stream is the re-firing.
    /// 3. **The attachment point.** The original picks the nearest of ten hull
    ///    nodes at `craft + 0x79d0..+0x79f4` and *parents* the system to it, so
    ///    the burst rides the ship. This engine has no such nodes, so it takes
    ///    the point on the intruder's own bounding sphere facing the contact -
    ///    where the nearest of ten hull nodes would be - and re-spawns it every
    ///    tick, which is what makes it follow. **Spawning at the contact point
    ///    on the ribbon was the first attempt and is wrong**: it reads as sparks
    ///    on the trail rather than on the craft, which is how it was caught.
    ///
    /// **Which craft it lands on, and whose colour, measured live.** The node
    /// the burst parents to belongs to the intruder (the trail block's
    /// `+0x11f0`; its `+0xe4` is the player's craft in the breakpoint run),
    /// while the variant byte is read off the craft at `+0x1204`, the ribbon's
    /// owner. So the burst plays on the intruder in the *owner's* colours, and
    /// carries the intruder's velocity (see the `play_carried_expendable` call below).
    ///
    /// A craft is never tested against its own trail: its nozzle *is* the head
    /// sample, so it would be permanently inside it.
    pub(super) fn advance_trail_hits(&mut self, core: &SimRace) {
        if !self.trail_hits_on() {
            return;
        }
        self.force_trail_sparks(core);
        for owner in 0..core.sim.world.ship_count as usize {
            if !core.sim.world.ships[owner].in_world() || !self.trail_ready(owner) {
                continue;
            }
            for intruder in 0..core.sim.world.ship_count as usize {
                if intruder == owner || !core.sim.world.ships[intruder].in_world() {
                    continue;
                }
                let at = core.sim.world.ships[intruder].physics.body.position;
                let hit = self.trail_touches(core, intruder, owner);
                let bit = 1u8 << intruder;
                if hit {
                    self.trail_inside[owner] |= bit;
                } else {
                    self.trail_inside[owner] &= !bit;
                    self.trail_hit_rest[owner] &= !bit;
                    continue;
                }
                // **The trail's owner picks the colour, measured.** At the call
                // (`0x002e3b88`) the variant byte is read off the craft at the
                // trail block's `+0x1204`, which a live run showed is the
                // ribbon's owner, while the node it parents to is the
                // intruder's (`+0x11f0`): sparks on the intruder, in the
                // ribbon's colours.
                let trigger = if self.hd_trail_red[owner] > 0.5 {
                    Trigger::TrailHitshipRed
                } else {
                    Trigger::TrailHitship
                };
                if !self.trail_hit_due(trigger, owner, bit) {
                    continue;
                }
                let Some(effect) = self.handles.get(trigger).cloned() else {
                    continue;
                };
                // **On the hull, not on the ribbon.** The original parents the
                // system to the nearest of ten attachment nodes on the craft
                // (`craft + 0x79d0..+0x79f4`), so it rides the ship; putting it
                // at the contact point on the ribbon instead reads as sparks on
                // the *trail*, which is what this did first and what a player
                // spotted. This engine has no equivalent of those nodes, so it
                // takes the point on the craft's own bounding sphere facing the
                // contact - the place the nearest of ten hull nodes would be -
                // and re-spawns it every tick, which is what makes it follow.
                let contact = self.trail_nearest(owner, at).map_or(at, |(on, _)| on);
                let point = self
                    .spark_anchor_of(core, intruder, owner)
                    .unwrap_or_else(|| hull_contact_point(at, contact, self.hull_reach[intruder]));
                // Neutral severity: the spawn passes none (`0x002c9108(.., 0, 0,
                // 0)`). The float the original carries in (`+0x11dc`, the
                // contact's sample index over 54, measured) lands as `1 - f1` on
                // instance `+0x40`/`+0x4c`, whose HD consumer is unread, so it
                // is not applied here. The craft's own velocity is: its
                // particles inherit it times the record's `+0x4d0`
                // ([`psys::Stage::play_carried_expendable`]), so the burst keeps up with the
                // hull instead of piling up behind it. Expendable: a craft in a
                // trail holds about thirty instances at the every-tick rate, and
                // a detonation or pickup burst must not lose its slot to them.
                let velocity = core.sim.world.ships[intruder].physics.body.linear_velocity;
                self.stage
                    .play_carried_expendable(&effect, point, 1.0, velocity);
            }
        }
    }

    /// Whether the burst for the craft `bit` names, inside `owner`'s trail, fires this tick.
    ///
    /// Every tick when the title plays its own burst. A mod's burst on the trigger
    /// is an enhancement of this project's and fires every other tick, starting with the first tick inside: half HD's
    /// rate still reads as a stream and keeps the stage's instances for the effects the
    /// original does draw.
    fn trail_hit_due(&mut self, trigger: Trigger, owner: usize, bit: u8) -> bool {
        if !self.handles.is_lent(trigger) {
            return true;
        }
        let rest = &mut self.trail_hit_rest[owner];
        let due = *rest & bit == 0;
        *rest ^= bit;
        due
    }

    /// `--trail-sparks`: the burst, every tick, on the player's own ribbon.
    ///
    /// **A verification aid for the *drawing*, and the two failures it
    /// separates are real ones this hit in order.** The trigger fires a handful
    /// of times in a whole race and almost never in front of the camera, so
    /// "I saw nothing" cannot tell a burst that never played from one that
    /// played and drew nothing.
    ///
    /// Everything but the *placement* and the *rate* is the real path - the same
    /// effect and the same [`hd_trail_red`](RaceView::hd_trail_red) colour select.
    /// The rate is HD's every tick, also where a mod's burst fires every
    /// other tick for a real hit ([`crate::RaceView::trail_hit_due`]).
    /// The placement is the one thing chosen rather than derived: two units
    /// above the player's nozzle, which is on screen and clear of the exhaust
    /// plume. Three alternatives were measured and each looks like nothing or
    /// like the plume - at the nozzle it lands inside the plume; eight units
    /// back along the ribbon it sits at the camera's near plane; and letting
    /// the real pairwise path through with the distance test bypassed spawns it
    /// on whichever rival's ribbon is nearest, which when the player leads is a
    /// hundred units behind. **So this placement is for looking at, and says
    /// nothing about where a real hit lands.**
    fn force_trail_sparks(&mut self, core: &SimRace) {
        if !self.trail_sparks {
            return;
        }
        // The same gate the real path has: a craft with no nozzle locator has
        // no trail either, so there is nothing to demonstrate.
        if self.nozzle_of(core, 0).is_none() {
            return;
        }
        // The real placement, with only the contact *direction* chosen: on the
        // hull, facing straight up, so it is on screen and clear of the exhaust
        // plume. What appears under the flag is therefore anchored exactly as a
        // real hit is - see [`hull_contact_point`].
        let body = core.sim.world.ships[0].physics.body;
        // The real placement with only the contact *direction* chosen: the
        // craft's own topmost authored spark anchor, so the burst is on the
        // hull exactly as a real hit is and still clear of the exhaust plume.
        let above = body.position + body.up() * 10.0;
        let probe = self.spark_anchor_of(core, 0, 0).unwrap_or_else(|| {
            hull_contact_point(body.position, above, self.hull_reach[0].max(1.0))
        });
        let trigger = if self.hd_trail_red[0] > 0.5 {
            Trigger::TrailHitshipRed
        } else {
            Trigger::TrailHitship
        };
        let Some(effect) = self.handles.get(trigger).cloned() else {
            return;
        };
        self.stage
            .play_carried_expendable(&effect, probe, 1.0, body.linear_velocity);
    }

    /// Whether this race tests for trail hits: HD's tube (HD, 2048 and Omega), or a mod's burst
    /// on the trigger. Without either a Pulse or Pure race leaves the whole path inert.
    fn trail_hits_on(&self) -> bool {
        self.hd_trail_active || self.handles.get(Trigger::TrailHitship).is_some()
    }

    /// Whether `owner`'s trail has a centre line to test against: HD's tube once seeded, or the
    /// title's own ribbon once its ring is full.
    fn trail_ready(&self, owner: usize) -> bool {
        if self.hd_trail_active {
            self.hd_trail[owner].ready()
        } else {
            self.exhaust[owner].trail_ready()
        }
    }

    /// The closest point on `owner`'s trail centre line to `point`, and how far it is. **The
    /// title's own trail**: HD's tube where the race draws it, the PSP-preset ribbon otherwise.
    /// The ribbon's line ends where it is drawn below [`exhaust::TRAIL_HIT_MIN_BRIGHTNESS`] of
    /// its head's brightness, so a mod's burst never fires in the part nobody can see
    /// (`docs/formats/pulse-absent-effects.md`, "Trail-hit burst reach"); HD's tube is whole.
    fn trail_nearest(&self, owner: usize, point: Vec3) -> Option<(Vec3, f32)> {
        if self.hd_trail_active {
            self.hd_trail[owner].nearest(point)
        } else {
            self.exhaust[owner].trail_nearest(point)
        }
    }

    /// How far `owner`'s trail reaches either side of its centre line: HD's measured half-width,
    /// or the PSP ribbon's drawn width at its head.
    fn trail_half_width(&self, owner: usize) -> f32 {
        if self.hd_trail_active {
            exhaust::hd::FIN_HALF_WIDTH
        } else {
            self.exhaust[owner].trail_half_width()
        }
    }

    fn trail_touches(&self, core: &SimRace, slot: usize, owner: usize) -> bool {
        let bounds = if self.hd_trail_active {
            self.hd_trail[owner].bounds()
        } else {
            self.exhaust[owner].trail_bounds()
        };
        let Some((low, high)) = bounds else {
            return false;
        };
        let half_width = self.trail_half_width(owner);
        // A point farther than `reach` from the box holding the whole ribbon is farther than
        // `reach` from the ribbon, so `nearest` (53 segments) is asked only of a point that
        // could pass: the same answer, and most pairs on a spread-out field are far apart.
        // The unit of slack keeps float rounding in `nearest` on the same side.
        let near = |point: Vec3, reach: f32| {
            (point.clamp(low, high) - point).length() <= reach + 1.0
                && self
                    .trail_nearest(owner, point)
                    .is_some_and(|(_, away)| away <= reach)
        };
        let at = core.sim.world.ships[slot].physics.body.position;
        let Some(anchors) = self.spark_anchors.get(slot).filter(|a| !a.is_empty()) else {
            return near(at, self.hull_reach[slot] + half_width);
        };
        if !self.hd_trail_active {
            // A PSP-preset ribbon is a thin line (0.2..0.55 wide) down the middle of where the
            // owner flew, and a hull's authored anchors are its edges: a craft flying along it
            // has the line through its middle and no anchor within a ribbon's width of it. So
            // the craft is in the trail when the line passes within the hull's own cross-section,
            // the farthest an anchor sits from the hull's axis. **Chosen, not measured**: no
            // test is read for this ribbon.
            let radius = anchors
                .iter()
                .fold(0.0f32, |far, a| far.max(a.x.hypot(a.y)));
            return near(at, radius + half_width);
        }
        let matrix = model_matrix_of(&core.sim.world.ships[slot]);
        anchors
            .iter()
            .any(|local| near(matrix.transform_point3(*local), half_width))
    }

    /// The craft's own authored hull spark anchor nearest `contact`, in world
    /// space, or `None` where the hull authors none.
    ///
    /// **Nearest to the *ribbon*, not to a contact point derived from the
    /// craft's centre.** `Trail_HitShipEffect` parents the burst to the nearest
    /// of ten nodes at `craft + 0x79d0..+0x79f4`, measured against a point the
    /// decompiler lost - so which point is unread. Measuring against
    /// `Tube::nearest(craft centre)` was the third wrong placement here: when a
    /// craft is *inside* a ribbon that point sits essentially at its own
    /// centre, so the choice among anchors is near-arbitrary, and on Assegai it
    /// landed at the tail. Asking each anchor how far *it* is from the ribbon
    /// does not fix it either: a craft already inside a trail has the ribbon
    /// running through it end to end, so every anchor's distance is just its
    /// lateral offset and nose and tail score alike.
    ///
    /// **So the contact is taken at the hull's leading edge**, where a craft
    /// driving forward meets a trail. That point is derived - the nose, as the
    /// mirror of the authored nozzle offset in [`RaceView::hull_reach`] - because
    /// the point the original measures its ten nodes against is one the
    /// decompiler lost. Everything else is the disc's: the anchors, and the
    /// nearest-of rule. The `Ship Collision Fx` locators are the
    /// original's own hull spark anchors and very likely the same ten nodes -
    /// see `docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`. Two placements were tried before this and both were wrong on
    /// screen: the contact point itself put the sparks on the *trail*, and a
    /// point at [`RaceView::hull_reach`] along the direction of the contact put
    /// them anchored to the craft but floating clear of the hull, because that
    /// reach is about half a hull *length* and the direction, when a craft is
    /// inside a ribbon, is a near-arbitrary perpendicular offset amplified to
    /// five units. An authored anchor has neither problem.
    #[must_use]
    pub fn spark_anchor_of(&self, core: &SimRace, slot: usize, owner: usize) -> Option<Vec3> {
        let anchors = self.spark_anchors.get(slot)?;
        let matrix = model_matrix_of(&core.sim.world.ships[slot]);
        // Where the craft *drives into* the ribbon: the point on it nearest the
        // hull's leading edge, not nearest the hull's centre. A craft already
        // inside a trail has the ribbon running through it end to end, so a
        // contact taken at the centre is equidistant from nose and tail and the
        // pick among anchors is a coin toss - which is how Assegai ended up
        // sparking from its own exhaust.
        let body = core.sim.world.ships[slot].physics.body;
        let nose = body.position + body.forward() * self.hull_reach[slot];
        let contact = self.trail_nearest(owner, nose)?.0;
        anchors
            .iter()
            .map(|local| matrix.transform_point3(*local))
            .min_by(|a, b| {
                (*a - contact)
                    .length_squared()
                    .total_cmp(&(*b - contact).length_squared())
            })
    }

    /// How the PSP-preset ribbon's colours reach the screen on this disc: the PS2's
    /// law when the title's `ps2_trail` rule applies to the disc's platform.
    #[must_use]
    pub fn trail_law(&self) -> exhaust::TrailLaw {
        exhaust::TrailLaw::for_ps2(self.ps2_trail)
    }

    /// Advances every craft's shield shell, and starts the fade on the tick its
    /// timer runs out.
    ///
    /// **Driven off `shield_pickup_timer` rather than off a second flag**, so
    /// the picture cannot disagree with the simulation about whether a craft is
    /// protected. The original has the same single source: `Shield_Update`
    /// (`0x08861630`) is what both lowers the fire flag and calls the visual's
    /// deactivate, in that order, on the tick the countdown reaches zero.
    ///
    /// The shell is **not** hidden here - `ShipShield::deactivate` starts a fade
    /// the shell finishes on its own, which is the original's arrangement and
    /// the reason a shield dissolves rather than blinking out. So a shell
    /// outlives its craft's protection by a few frames, on purpose.
    ///
    /// Runs over every slot rather than the active ones: an inactive craft's
    /// shell has nothing to draw it, and skipping the advance would freeze a
    /// mid-fade shell for a craft that comes back.
    pub(super) fn advance_shields(&mut self, core: &SimRace) {
        for slot in 0..MAX_SHIPS {
            // A Zone Battle's ABSORB shield comes up in the sim alone; this raises its shell.
            if core
                .zone_battle_spend_age(slot, oag_race::zone_battle::ai::Spend::Absorb)
                .is_some_and(|age| age <= core.sim.dt * 1.5)
            {
                self.shield[slot].activate();
            }
            if core.sim.world.ships[slot].physics.shield_pickup_timer <= 0.0 {
                self.shield[slot].deactivate();
            }
            self.shield[slot].advance(core.sim.dt);
        }
    }

    /// Runs the circuit's placed effects one step on the scenery clock - see
    /// `race::scenery_fx`.
    pub(super) fn advance_scenery_fx(&mut self, core: &SimRace, dt: f32) {
        let seconds = core.sim.world.tick as f32 / 60.0;
        self.scenery_fx.advance(&self.effects, dt, seconds);
        self.advance_weather(core, dt);
    }

    /// One craft's `engine_flare` locator in **world** space.
    ///
    /// [`crate::Race::nozzle`] one slot over. The *model-space* locator is the same for
    /// every craft while the whole field wears the player's hull; what differs is
    /// the matrix it is carried through, which is that craft's own pose.
    ///
    /// # Panics
    ///
    /// If `slot` is not a ship slot.
    #[must_use]
    pub fn nozzle_of(&self, core: &SimRace, slot: usize) -> Option<Vec3> {
        let local = self.nozzle_local_of(slot)?;
        Some(
            self.ship_model_matrix_of(core, slot)
                .transform_point3(local),
        )
    }

    /// The `engine_flare` locator in **model space** - the pivot a transform
    /// composed with the craft's own matrix wants, where [`Self::nozzle_of`]
    /// is the world-space point the trail is laid from. Mixing the two up
    /// scales the flame about a point hundreds of units away.
    #[must_use]
    pub fn nozzle_local_of(&self, slot: usize) -> Option<Vec3> {
        self.nozzles.get(slot).copied().flatten()
    }
}

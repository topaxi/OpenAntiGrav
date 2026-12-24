//! The chase camera's authored parameters: the sign convention the disc's own
//! offset carries, and one `<ExternalCamera*>` block as [`ChaseParams`].
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/camera.rs`.

use super::*;

/// The near plane every race projection uses, in world units.
#[cfg(feature = "view")]
pub const NEAR_PLANE: f32 = 1.0;

/// Converts the disc's `pos_length` into the one
/// [`ChaseParams::pos_length`] documents.
///
/// The two conventions differ by a sign, and this is the only place that is
/// reconciled.
///
/// `oag_render::camera::chase` documents `pos_length` as a **positive distance
/// behind** and computes the eye as `position - forward * pos_length`. The disc
/// stores a **signed offset along forward**: every `<ExternalCameraFar>` and
/// `<ExternalCameraClose>` block observed has it negative, and the *close* camera's
/// value is the smaller magnitude of the two, which is what "closer behind the
/// ship" looks like under that reading and is not consistent with any other.
///
/// Passing the file's value through unchanged puts the eye that far **in front** of
/// the ship, aimed at a point `lookat_length` further ahead still, so the ship is
/// behind the camera and nothing of it is drawn. `chase.rs` records that exact
/// mistake as "obvious on screen, so this one is cheap to check once there is a ship
/// to look at" - this is that check, and the negation is its answer.
///
/// Confidence **80**: the geometry admits no other reading and both external blocks
/// of every team agree, but nothing has been compared against the original running,
/// and the fix arguably belongs in `oag-render`'s documented convention rather than
/// here.
#[must_use]
pub(super) fn chase_pos_length(from_disc: f32) -> f32 {
    -from_disc
}

/// [`chase_params`] with the craft scale a `mode` race on `title` flies ([`craft_scale`]).
#[must_use]
pub fn chase_params_for(
    block: handling::ExternalCamera,
    title: &oag_title::Title,
    mode: oag_race::Mode,
) -> ChaseParams {
    ChaseParams {
        craft_scale: craft_scale(title, mode),
        ..chase_params(block)
    }
}

/// The chase rig's craft scale for a `mode` race on `title`: the title's Detonator
/// scale in that mode, the `0.75` every racing title writes otherwise (see
/// [`chase_params`]).
#[must_use]
pub fn craft_scale(title: &oag_title::Title, mode: oag_race::Mode) -> f32 {
    match (mode, title.race.detonator) {
        (oag_race::Mode::Detonator, Some(detonator)) => detonator.camera_scale,
        _ => oag_physics::hover::TARGET_GLOBAL_SCALE,
    }
}

/// What the drawn hull's matrix is scaled by on top of the `0.75` its model carries, for a `mode`
/// race on `title`: the title's Detonator hull scale over that `0.75`, `1.0` everywhere else
/// (`oag_title::Detonator::hull_scale`).
#[cfg(feature = "view")]
#[must_use]
pub fn hull_draw_factor(title: &oag_title::Title, mode: oag_race::Mode) -> f32 {
    match (mode, title.race.detonator.and_then(|d| d.hull_scale)) {
        (oag_race::Mode::Detonator, Some(scale)) => scale / oag_physics::hover::TARGET_GLOBAL_SCALE,
        _ => 1.0,
    }
}

/// One `<ExternalCamera*>` block as the renderer's [`ChaseParams`].
///
/// Both external views go through this, so [`chase_pos_length`] is applied to
/// exactly one of them never and to both of them always: a second transcription
/// of the seven fields is how the close view would end up with the far view's
/// sign convention.
///
/// # The rig carries the craft's global `0.75` scale, and does not pre-multiply it
///
/// `oag_physics::hover::TARGET_GLOBAL_SCALE` is a **world scale on craft-space
/// geometry**, not a suspension tuning knob, and the external camera rigs are one
/// of the places the original applies it. A camera reading a scale out of the
/// physics crate looks odd, which is why it is spelled out here:
///
/// - It is one global, `DAT_08ab0e1c`, set to a literal `0.75` in the craft
///   constructor (`FUN_08840c74`, the store at `0x08841000`). The **same** global
///   is read by `Ship_HoverFourCorner`'s four probe corners, by the `<Misc>` hull
///   dimensions on their way into the collider, by the initial body position, and
///   by both camera rigs in `Ship_UpdateCameraRigs` - which end with
///   `eye = shipPos + (eye - shipPos) * 0.75` and the same line for the look-at
///   point. Confidence **85**.
/// - `fov` and the two springs are **not** scaled: they are not lengths.
///
/// **It goes in [`ChaseParams::craft_scale`] rather than into the four offsets,
/// and that is a correction, not a preference.** Scaling the eye-and-look-at pair
/// about the ship and scaling the four offsets are the same thing for the aim
/// point, which is rigid, and are **not** the same thing for the eye, which is
/// sprung: the original scales *after* writing its spring state back, so the
/// state it keeps is unscaled, while a pre-multiplied offset set keeps a scaled
/// one - and the ship those two are measured from has moved in between. Over the
/// 150 ticks of `data/traces/pad0-boost.csv` that is `0.121` RMS against `0.008`.
/// See `crates/raceplay/tests/chase_camera_ground_truth.rs`.
///
/// Three independent numbers agree that the scale belongs here at all. The
/// authored close block times `0.75` is `11.643` units from the craft; a static
/// probe of the original in that view measured `11.643`; and a 150-tick capture
/// of the original measured `11.571`-`11.674` across 40-154 units/s. The far
/// block lands on `14.562` against a measured `14.562`. Before this scale existed
/// here the eye sat `15.5` and `19.4` units out, which is the framing difference
/// `docs/ghidra/functions/psp-pulse-usa/camera.md` recorded as an unexplained
/// factor of three quarters and this closes.
///
/// # Every racing title scales its external eye by the same `0.75`
///
/// The value is not Pulse PSP's alone, so [`oag_physics::hover::TARGET_GLOBAL_SCALE`]
/// is the right number for every title this crate races. Read statically
/// from each binary's own rig and craft constructor (nothing but
/// Pulse PSP and Pulse PS2 were observed running, so the rest are readings, not measurements):
///
/// | Title | Where the `0.75` is written | The rig that scales by it | Confidence |
/// | --- | --- | --- | ---: |
/// | Pulse PSP | `0x08ab0e1c`, `Craft_Construct`, `0x08841000` | `Ship_UpdateCameraRigs` `0x08845ed0` | 85, and **measured** live (eye `(-11.25, +3.0)`) |
/// | Pulse PS2 | `0x0027e8cc`, `Craft_Construct` `0x00150d20`, `0x00150f64` | `Ship_UpdateCameraRigs` `0x00158568` | 95, and **measured** live on PCSX2 (eye `(-11.25, +3.0)`) |
/// | Pure PSP | `Craft_Construct` `0x089261ac`, `0x08926290` | `Ship_UpdateCameraRigs` `0x0892a7d0` | 85 |
/// | HD / Fury | object `0x008c15e0` `+0x44`, both craft constructors | `Ship_UpdateCameraRigs` `0x000d80e0` | 80 |
/// | 2048 | `0x8151fdd0`, both craft constructors | `Ship_UpdateCameraRigs` `0x811bd89a` | 78 |
///
/// The pages are `docs/ghidra/functions/<binary>/camera.md`. That retires the
/// hypothesis that HD and 2048, whose authored offsets are a quarter smaller than
/// Pulse's, run at `1.0`: their authored distance is *also* what the scale shrinks,
/// so their eye sits 8.3 to 9.6 units back, as it does here.
///
/// **One mode differs.** HD's and 2048's constructors write `0.7` instead of `0.75` when
/// the game mode is `14` (Detonator); [`craft_scale`] applies it from the title's
/// `oag_title::Detonator::camera_scale`. The Pulse and Pure scale does not vary by mode.
///
/// **`<InternalCamera>` is deliberately *not* scaled** - see
/// `oag_render::camera::internal`. The original's internal rig reads this global
/// nowhere, and the cockpit eye was measured at `+3.000` against an authored
/// `length` of `3`. Counterintuitive next to the two external blocks, and
/// measured twice, so it stays.
///
/// `pub` so that `crates/raceplay/tests/chase_camera_ground_truth.rs` compares the
/// **shipped** conversion against the original's own camera rather than a second
/// transcription of it - which would pass while the game rendered something
/// else.
#[must_use]
pub fn chase_params(block: handling::ExternalCamera) -> ChaseParams {
    ChaseParams {
        fov: block.fov,
        lookat_height: block.lookat_height,
        lookat_length: block.lookat_length,
        pos_height: block.pos_height,
        pos_length: chase_pos_length(block.pos_length),
        spring_horiz: block.spring_horiz,
        spring_vert: block.spring_vert,
        craft_scale: oag_physics::hover::TARGET_GLOBAL_SCALE,
        view_sheared: false,
    }
}

#[cfg(feature = "view")]
/// The chase camera's view of a ship.
///
/// Three vectors rather than a ship, because `oag-render` may not see a gameplay
/// type; that is rule 1 of `docs/architecture/workspace-layout.md`.
pub(super) fn target_of(ship: &Ship) -> Target {
    let body = &ship.physics.body;
    Target {
        position: body.position,
        forward: body.forward(),
        up: body.up(),
    }
}

#[cfg(feature = "view")]
impl Race {
    /// [`Self::view`] without the impact shake: where the camera is really
    /// pointed this tick.
    ///
    /// What [`Self::view_shake_rotation`] is measured against, and so what the
    /// motion blur takes the shake out of its velocities with: see
    /// [`Self::lens_screen_motion`]. Blended inside a draw the way
    /// [`Self::view`] is, by the same alpha and on the same snaps.
    #[must_use]
    pub fn view_unshaken(&self) -> Mat4 {
        let view = match self.extra_view_unshaken() {
            Some(view) => view,
            None => self.view.lens_sampled(self.view.view_between(
                &self.core,
                self.view.tick_view_unshaken(&self.core),
                |previous| previous.unshaken,
            )),
        };
        self.view.viewpoints.eye_view(view)
    }

    /// The impact shake as a rotation in view space, `view() * view_unshaken()^-1`:
    /// `shaken view = rotation * unshaken view`. Exactly [`Mat4::IDENTITY`]
    /// with no shake active or under a camera override, which the shake does
    /// not reach.
    #[must_use]
    pub fn view_shake_rotation(&self) -> Mat4 {
        let shaking = match self.view.extra_viewpoint() {
            Some(slot) => self
                .view
                .viewpoints
                .shake_of(slot)
                .is_some_and(|s| s.active()),
            None => self.view.camera_override.is_none() && self.view.contact.shake.active(),
        };
        if !shaking {
            return Mat4::IDENTITY;
        }
        self.view.view(&self.core) * self.view_unshaken().inverse()
    }

    /// How far the camera's lens moved the picture since the previous frame, as
    /// a clip-space map for the motion blur: a pixel's clip position `c` goes to
    /// where the same direction sat then under the lens alone,
    /// `previous_projection * previous_shake * shake^-1 * projection^-1`, where
    /// `shake` is this tick's [`Self::view_shake_rotation`] and the two
    /// `previous_` matrices are what the last frame stored. The lens is the
    /// impact shake and the field of view: the boost kick and the speed widen
    /// of [`crate::RaceView::vertical_fov`], and the player's own setting.
    /// [`Mat4::IDENTITY`] exactly when neither tick shook and the projection did
    /// not change.
    ///
    /// **The velocity buffer itself stays true screen motion** - the temporal
    /// upscaler reprojects its history with it, and that has to follow the
    /// lens - so it is the blur that takes this out. The shake turns the view
    /// by up to six degrees in one tick, a velocity buffer reads that as the
    /// world flying past, and the first frame of a hard hit smeared whole,
    /// which the original does not do. The boost kick widens the field by up to
    /// about five per cent of its tangent in one tick, and the buffer read that
    /// as everything rushing toward the middle of the screen: the player's own
    /// craft, the nearest thing to the screen's edge that holds still under the
    /// chase camera, smeared its hull back over the track on every speed pad.
    /// Neither a turn about the eye nor a change of field moves a pixel by an
    /// amount that depends on its depth - only on where it is on screen - which
    /// is why one matrix describes the whole frame.
    #[must_use]
    pub fn lens_screen_motion(
        &self,
        projection: Mat4,
        previous_projection: Mat4,
        previous_shake: Mat4,
    ) -> Mat4 {
        let shake = self.view_shake_rotation();
        if shake == Mat4::IDENTITY
            && previous_shake == Mat4::IDENTITY
            && projection == previous_projection
        {
            return Mat4::IDENTITY;
        }
        previous_projection * previous_shake * shake.inverse() * projection.inverse()
    }

    /// Arms the player's camera shake as a wall hit of `severity` would
    /// (`0..=1`, `Side::Elsewhere`), for `--force-shake`: a verification aid, so
    /// a capture can show a hard hit without producing one. The shake's phase
    /// draw is its own seeded stream, so the same call twice shakes the same.
    pub fn force_shake(&mut self, severity: f32) {
        self.view.contact.shake.arm(
            severity.clamp(0.0, 1.0),
            oag_render::camera::shake::Side::Elsewhere,
            &mut self.view.contact.shake_rng,
        );
    }

    /// Sets the boost's field-of-view kick to `open` (`0..=1`, fully open at 1)
    /// in one step, for `--force-boost-kick`: a verification aid, so a capture
    /// can widen the field on a still craft and show the lens change alone. The
    /// kick is view state, so the craft is not boosted, and the next tick closes
    /// it again at the usual rate. Widens nothing under
    /// [`oag_display::display::BoostFovKick::OFF`].
    pub fn force_boost_kick(&mut self, open: f32) {
        self.view.boost_kick = open.clamp(0.0, 1.0);
    }

    /// Raises a HUD message line - `id` is a language-table id, `good` its
    /// colour. See [`oag_hud::messages`], and `RaceStage::tick_messages` for the
    /// one thing the windowed game raises.
    pub fn raise_message(&mut self, id: &str, good: bool) {
        let slot = self.core.player_slot();
        self.view.huds[slot].messages.push(id, good);
    }

    /// Turns on the lap-crossing lines (a perfect lap, a new lap record, the
    /// final lap) and the split gap, comparing laps against `stored_best_ticks`:
    /// the best lap on this circuit, mode and class as it stood at load. All of
    /// it is the title's own routine ([`oag_title::HudArt::lap_hud`]): its ids,
    /// its tint, its gap wording and its split table. Off for a title whose HUD
    /// has no message slots (`oag_title::HudArt::message_slots`) or whose
    /// routine nobody has read, and the lines alone are off where the title's
    /// table lacks their ids, so no line queues and no `MESSAGE` cue plays for
    /// words nothing draws.
    pub fn watch_laps(&mut self, hud: &oag_hud::Assets, stored_best_ticks: Option<u32>) {
        self.watch_laps_by(LapArt::of(hud), stored_best_ticks);
    }

    /// [`Self::watch_laps`] from what it reads of the HUD assets, kept by a race stage to arm a
    /// second race of the same load (a replay watched from the end menu).
    pub fn watch_laps_by(&mut self, laps: LapArt, stored_best_ticks: Option<u32>) {
        let LapArt {
            art,
            lines,
            xp_travel,
        } = laps;
        let fade_rate = art
            .pickup_fade
            .map_or(0.0, |fade| f32::from(fade.rate_percent) * 0.01);
        for slot_hud in &mut self.view.huds {
            slot_hud.pickup_fade_rate = fade_rate;
            slot_hud.incoming_enabled = art.incoming_warnings;
            slot_hud.wrong_way_art = Some(art.wrong_way);
            slot_hud.xp.travel = xp_travel;
        }
        for hud in &mut self.view.huds {
            hud.lap_watch = None;
        }
        self.view.split_gap = None;
        let Some(mut lap_hud) = art.lap_hud.filter(|_| art.message_slots) else {
            return;
        };
        if let Some(voices) = self.view.sounds.lineage_voices {
            lap_hud.race_voices = Some(voices);
        }
        for hud in &mut self.view.huds {
            hud.messages.set_tint(lap_hud.tint);
        }
        for hud in &mut self.view.huds {
            hud.lap_watch =
                lines.then(|| super::lap_messages::LapWatch::new(lap_hud, stored_best_ticks));
        }
        self.view.split_gap = Some(super::split_gap::SplitGap::new(lap_hud.gap));
    }

    /// Stops the lap watch announcing a record: the race's mode keeps no stored best lap.
    pub fn forget_stored_lap_best(&mut self) {
        for watch in self
            .view
            .huds
            .iter_mut()
            .filter_map(|hud| hud.lap_watch.as_mut())
        {
            watch.forget_stored_best();
        }
    }

    /// The time, in ticks, of a lap that has just become the race's best, once:
    /// what HD's Speed Lap medal block tests (`Craft_UpdateLapProgress`,
    /// `0x000e553c`). `None` on a title with no lap watch.
    pub fn take_new_best_lap(&mut self) -> Option<u32> {
        let slot = self.core.player_slot();
        self.view.huds[slot].lap_watch.as_mut()?.take_new_best()
    }

    /// The announcer's line for finishing `place`th, where the title and the race's mode post
    /// one as the results page opens.
    #[must_use]
    pub fn place_voice(&self, place: u8) -> Option<oag_gameplay::cue::Cue> {
        let slot = self.core.player_slot();
        self.view.huds[slot]
            .lap_watch
            .as_ref()?
            .place_voice(self.core.sim.world.mode(), place)
    }

    /// The title's in-race Speed Lap medal rule, when it has one
    /// ([`oag_title::lap_hud::SpeedLapMedal`]).
    #[must_use]
    pub fn speed_lap_medal_rule(&self) -> Option<oag_title::lap_hud::SpeedLapMedal> {
        let slot = self.core.player_slot();
        self.view.huds[slot].lap_watch.as_ref()?.speed_lap_medal()
    }
}

#[cfg(feature = "view")]
impl SimRace {
    /// Queues `cue` for the player, to sound with this tick's.
    pub fn raise_cue(&mut self, cue: oag_gameplay::cue::Cue) {
        let slot = self.player_slot();
        self.sim
            .cues
            .push(oag_gameplay::cue::CueEvent::new(cue, slot));
    }
}

#[cfg(feature = "view")]
impl Race {
    /// Sets the HUD line that stays up for the rest of the race - the best
    /// medal earned so far. See [`oag_hud::messages::MessageBoard::set_standing`].
    pub fn set_standing_message(&mut self, id: &str) {
        let slot = self.core.player_slot();
        self.view.huds[slot].messages.set_standing(id);
    }

    /// The HUD `<ImageModel>`s up now: Detonator's medal the score has reached, and Zone
    /// Battle's bar effects ([`oag_hud::zone_battle::effects::Effects::shown`]).
    #[must_use]
    pub fn hud_models_shown(&self) -> Vec<oag_hud::zone_battle::effects::ModelShown> {
        use oag_hud::zone_battle::effects::ModelShown;
        let seconds = self.clock_seconds();
        let medal = self.detonator_medal().and_then(|medal| {
            oag_hud::DETONATOR_MEDAL_WIDGETS
                .iter()
                .find(|(m, _)| *m == medal)
                .map(|(_, name)| (*name, None))
        });
        let effects = self.view.huds[self.core.player_slot()].bar_effects.shown();
        medal
            .into_iter()
            .chain(effects.into_iter().map(|(name, look)| (name, Some(look))))
            .map(|(name, look)| ModelShown {
                name,
                seconds,
                look,
            })
            .collect()
    }

    /// The viewed craft's drawn lean, which the HUD slides by ([`oag_hud::sway`]).
    #[must_use]
    pub fn steer_lean_follower(&self) -> f32 {
        let slot = self.core.player_slot();
        self.core.sim.world.ships[slot].physics.steer_lean_follower
    }

    /// The Detonator medal the HUD shows now: the best the score has reached against
    /// [`Self::set_medal_targets`]. The same answer the readout carries.
    #[must_use]
    pub fn detonator_medal(&self) -> Option<oag_tables::race_campaign::Medal> {
        let score = self.core.sim.detonator_score()?;
        super::detonator_hud::medal(score, self.view.medal_targets)
    }

    /// Gives the race the campaign cell's medal targets at the difficulty it is raced at, so a
    /// Detonator HUD can show the medal the score has reached and a Zone HUD its badge. `None`,
    /// a race with no cell, shows none. View state: nothing here reaches the simulation or its
    /// hash.
    pub fn set_medal_targets(
        &mut self,
        targets: Option<oag_tables::race_campaign::MedalTargets>,
        rung: oag_tables::race_campaign::Difficulty,
    ) {
        self.view.medal_targets = targets;
        self.view.medal_rung = rung;
    }

    /// Sets the zone the HUD writes after the zone's number. View state.
    pub fn set_zone_target(&mut self, target: Option<u32>) {
        self.view.zone_target = target;
    }
}

#[cfg(feature = "view")]
impl RaceSim {
    /// Puts the craft in `slot` into the destroyed sequence, for
    /// `--force-wreck`: state 4 with its explosion timer, which is what
    /// `Ship_Damage`'s depletion does (`oag_physics::damage`), so the
    /// `Destroyed` to `Eliminated` edge and everything keyed on it run as they
    /// do in a race. A verification aid and nothing else; a slot that is not
    /// racing is left alone.
    pub fn force_destroy(&mut self, slot: usize) {
        let state = &mut self.world.ships[slot].physics;
        if state.craft_state == oag_physics::CraftState::Racing {
            state.craft_state = oag_physics::CraftState::Destroyed;
            state.state_timer = oag_physics::damage::DESTROYED_DURATION;
        }
    }

    /// Throws the craft in `slot` sideways to its right at 600 units a second, for
    /// `--force-wall-slide`, so it meets a wall where the circuit has one on that side: the wall
    /// contact that follows is the simulation's own. A verification aid and nothing
    /// else; a slot that is not racing is left alone.
    pub fn force_wall_slide(&mut self, slot: usize) {
        let ship = &mut self.world.ships[slot].physics;
        if ship.craft_state == oag_physics::CraftState::Racing {
            let side = ship.body.right();
            ship.body.linear_velocity += side * 600.0;
        }
    }
}

#[cfg(feature = "view")]
impl Race {
    /// The authored sections the craft and the camera are in, for PVS culling.
    ///
    /// [`UNPLACED`] means "do not trust this", which the visibility set turns
    /// into *draw everything*. Three things produce it, and all three are
    /// states where culling to a section would be most likely to be visibly
    /// wrong:
    ///
    /// - **The track has no spline**, so nothing can be located at all.
    /// - **The point is off the track**, more than
    ///   [`OFF_TRACK_HALF_WIDTHS`] half-widths from the nearest sample. This is
    ///   the case that matters: a craft that has fallen off, gone airborne over
    ///   a gap or been knocked into scenery is usually still inside some
    ///   authored box and would otherwise get a confidently wrong answer. See
    ///   that constant for why the lookup's own out-of-range fallback does not
    ///   cover this.
    /// - **A respawn is in flight** ([`RESPAWN_COOLDOWN_TICKS`]), where the
    ///   craft teleports and the camera spring is still catching up, so neither
    ///   position describes the shot for several frames.
    ///
    /// The craft and the camera are located independently, so the common case
    /// of a camera swinging off the racing line while the craft is fine
    /// degrades only the camera's half.
    #[must_use]
    pub fn visibility_sections(&self) -> (u8, u8) {
        // The viewed craft's, because this places the camera being drawn: the seat's on a
        // network client, not slot 0's. An opponent recovering across the circuit must not
        // blank the shot.
        let slot = self.view.viewed_slot(&self.core);
        if self.core.sim.respawn_cooldown[slot] > 0 {
            return (UNPLACED, UNPLACED);
        }
        let ship = self.viewed_ship();
        // The simulation already located the craft this tick and left the
        // sample index in `Ship::segment`, so the craft's half is a table read
        // rather than a second scan of the whole track. Doing it again here
        // would cost more per frame than the culling it enables saves.
        // `u16::MAX` is the never-located sentinel, and it is out of range of
        // any real table, so the bounds check covers both.
        let Some(index) = self.core.sim.located_sample(ship) else {
            return (UNPLACED, UNPLACED);
        };
        let craft = self.core.sim.section_of(index, ship.physics.body.position);
        // The camera is a chase spring a few units behind, so it is a few
        // samples away in the same table. See `Spline::nearest_within` for why
        // a local search is allowed to miss.
        let camera = match self.core.sim.spline.nearest_within(
            self.view.camera_position(&self.core),
            index,
            CAMERA_SEARCH_SAMPLES,
        ) {
            Some((camera_index, _, _)) => self
                .core
                .sim
                .section_of(camera_index, self.view.camera_position(&self.core)),
            None => UNPLACED,
        };
        (craft, camera)
    }

    /// What may be drawn this frame. **Everything while photo mode is open**, on every title
    /// and over the director's camera too: a shot must not lose scenery to a visibility set
    /// that was authored for a craft in a race (the draws still go through the frustum test).
    /// Otherwise the one row of the section a station camera is placed by
    /// ([`crate::RaceView::station_camera_section`]) or the pre-race flyby's camera stands in
    /// ([`Self::flyby_camera_section`]), or the craft's and the camera's own sections with
    /// padding for every other camera ([`Self::visibility_sections`]), narrowed to the view.
    pub(super) fn visible_set(
        &self,
        visibility: &super::visibility::TrackVisibility,
        view_projection: &Mat4,
    ) -> VisibleSet {
        if self.view.photo.is_some() {
            return VisibleSet::everything();
        }
        match self
            .view
            .station_camera_section(&self.core)
            .or_else(|| self.flyby_camera_section())
        {
            Some(section) => visibility.set_exact(section, view_projection),
            None => {
                let (craft, camera) = self.visibility_sections();
                visibility.set(craft, camera, view_projection)
            }
        }
    }

    /// The section the draws are masked with during the pre-race flyby: that of the spline
    /// sample nearest the camera, wherever on the circuit that is, `None` outside the flyby.
    ///
    /// The render-view publisher (`FUN_08882cbc`) locates the camera itself on the AI track
    /// with no cursor and publishes the located section, the row the draws are masked with.
    /// The camera flies far from the craft and the racing line, so the craft's window and
    /// half-width test of [`Self::visibility_sections`] read [`UNPLACED`], which drew every
    /// section: Platinum Rush's building then shows the coplanar panes of a group the
    /// original's row leaves out (`docs/gameplay/race-intro.md`, "The flyby is masked by the
    /// section under its camera").
    #[must_use]
    pub fn flyby_camera_section(&self) -> Option<u8> {
        if !self.view.in_intro() {
            return None;
        }
        let (_, sample, _) = self
            .core
            .sim
            .spline
            .nearest(self.view.camera_position(&self.core))?;
        Some(sample.section_id)
    }
}

#[cfg(feature = "view")]
impl RaceSim {
    /// The section of the craft in `slot`, or [`UNPLACED`] where it cannot be told.
    pub(super) fn section_of_slot(&self, slot: usize) -> u8 {
        let ship = &self.world.ships[slot];
        let Some(index) = self.located_sample(ship) else {
            return UNPLACED;
        };
        self.section_of(index, ship.physics.body.position)
    }

    /// The spline sample under a craft: the one the last tick left in `Ship::segment`, or, **before any tick has
    /// run**, the nearest sample to where it stands. A posed capture runs no tick and a race's first frame is drawn
    /// before its first, so `segment` is still its start value, `0`, far from where the pose put the craft; the
    /// craft read as [`UNPLACED`] and the visible set fell to *draw everything*. On
    /// `pulse-psp-race/talons-alongside` the terrain and mountains the original's mask leaves out were drawn over
    /// the tunnel's ceiling. Read only: `segment` stays as the tick left it.
    ///
    /// **Only at tick 0.** Once a tick has run a craft that reads [`UNPLACED`] is off the track, airborne or under a
    /// stretch that crosses itself, and a global scan could take it to the wrong stretch (the bridge above the
    /// road): that stays *draw everything*, as [`Race::visibility_sections`] documents.
    fn located_sample(&self, ship: &oag_gameplay::Ship) -> Option<usize> {
        self.located_from(ship, usize::from(ship.segment))
    }
}

#[cfg(feature = "view")]
impl RaceSim {
    /// [`Self::located_sample`] from `index`, where the simulation last had the craft.
    fn located_from(&self, ship: &oag_gameplay::Ship, index: usize) -> Option<usize> {
        if index < self.spline.len()
            && self.section_of(index, ship.physics.body.position) != UNPLACED
        {
            return Some(index);
        }
        if self.world.tick > 0 {
            return None;
        }
        let (index, _, _) = self.spline.nearest(ship.physics.body.position)?;
        Some(index)
    }

    /// The section of the sample at `index`, or [`UNPLACED`] when `position` is
    /// too far from it to trust. See [`Race::visibility_sections`].
    pub(super) fn section_of(&self, index: usize, position: Vec3) -> u8 {
        let Some(sample) = self.spline.sample(index) else {
            return UNPLACED;
        };
        let distance = (Vec3::from_array(sample.pos) - position).length();
        let half_width = sample.half_width_left.max(sample.half_width_right);
        if distance > half_width * OFF_TRACK_HALF_WIDTHS {
            return UNPLACED;
        }
        sample.section_id
    }
}

#[cfg(feature = "view")]
impl Race {
    /// The camera the per-frame `LodGroup` switch runs from this frame: the
    /// unjittered view, the field [`crate::RaceView::projection`] is built from in
    /// degrees, and the player's preset. See `oag_mesh::mesh::LodEye`.
    #[must_use]
    pub fn lod_eye(
        &self,
        aspect: f32,
        setting: oag_display::display::Fov,
    ) -> oag_mesh::mesh::LodEye {
        oag_mesh::mesh::LodEye {
            view: self.view.view(&self.core),
            fov_degrees: self
                .view
                .vertical_fov(&self.core, aspect, setting)
                .to_degrees(),
            detail: self.view.model_detail,
        }
    }

    /// The vertical field in degrees the picture is drawn with at `aspect` and the player's
    /// `setting`: the lens's own field with the speed widen, the setting and the window's fit
    /// ([`crate::RaceView::vertical_fov`]).
    #[must_use]
    pub fn drawn_fov_degrees(&self, aspect: f32, setting: oag_display::display::Fov) -> f32 {
        self.view
            .vertical_fov(&self.core, aspect, setting)
            .to_degrees()
    }

    /// The original's `g_camera_fov_degrees` for this view: the authored field plus the speed
    /// widen, before the player's setting and the window's fit. `ViewCull_ViewDepth` multiplies
    /// every list-B depth by this over 65 (`docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`,
    /// "The list-B queue key").
    #[must_use]
    pub fn camera_fov_degrees(&self) -> f32 {
        self.view
            .vertical_fov(
                &self.core,
                AUTHORED_ASPECT,
                oag_display::display::Fov::AUTHORED,
            )
            .to_degrees()
    }
}

/// The last two steps of every view's vertical field of view: the boost kick, then the fit to
/// the window's aspect. `authored` has already passed the player's setting.
///
/// The kick is composed *after* the setting, so a player who has widened the field gets the
/// same proportional kick rather than a fixed number of degrees. The zero case returns the
/// input untouched rather than through `atan(tan(x))`, for the reason `Fov::apply` gives:
/// every capture taken before this effect existed has to stay bit-identical.
#[cfg(feature = "view")]
pub(super) fn finish_vertical_fov(
    authored: f32,
    offset_deg: f32,
    kick: f32,
    gain: f32,
    aspect: f32,
) -> f32 {
    // A module's `fov-offset`: zero skips the arithmetic, so a race with none is bit-identical.
    let authored = if offset_deg == 0.0 {
        authored
    } else {
        (authored + offset_deg.to_radians())
            .clamp(FOV_GUARD_DEG.0.to_radians(), FOV_GUARD_DEG.1.to_radians())
    };
    let kicked = crate::boost_kicked_fov(authored, kick, gain);
    oag_render::camera::fit_vertical_fov(kicked, AUTHORED_ASPECT, aspect)
}

#[cfg(feature = "view")]
impl RaceView {
    /// The craft the chase camera follows, at the pose it is drawn at: the simulation's plus
    /// the correction glide ([`crate::correction`]), so the hull and the camera that frames it
    /// move together. The camera follows this machine's seat ([`SimRace::player_slot`]), not
    /// slot 0. A craft in a transit is followed onto its seat and on from there
    /// ([`crate::transit_camera`]).
    pub(super) fn camera_target(&self, core: &SimRace) -> Target {
        self.followed(core, self.chase_slot(core))
    }

    /// Where the camera is and what it is aimed at, as a view matrix.
    ///
    /// This is the one place a [`CameraOverride`] takes effect: everything else
    /// that needs the camera - the PVS eye, the fog eye - derives from this
    /// matrix through [`Self::camera_position`], so overriding here overrides
    /// everywhere at once, and a consumer that read the chase camera directly
    /// instead would silently miss the override.
    ///
    /// [`RaceView::shake`] applies to both the external and the internal view and
    /// not to an override: `Camera_ArmShake`'s `camera` argument is the
    /// per-craft camera object both tripods share, not a property of one view,
    /// but an override exists to reproduce a captured pose exactly and the
    /// shake's phase is randomised, so a matched-pose comparison must not see
    /// it. See `oag_render::camera::shake`.
    ///
    /// The shake turns the camera about its own up and forward as it stands in
    /// `base` this tick, in the original's own order and sense: see
    /// `oag_render::camera::shake`, measured against the running original.
    ///
    /// Inside the window's draw this is blended from the previous tick toward
    /// this one by the draw alpha - see [`super::between_ticks`]. Everywhere
    /// else it is this tick's camera exactly.
    #[must_use]
    pub fn view(&self, core: &SimRace) -> Mat4 {
        let view = match self.extra_view(core) {
            Some(view) => view,
            None => self.lens_sampled(
                self.view_between(core, self.tick_view(core), |previous| previous.view),
            ),
        };
        self.viewpoints.eye_view(view)
    }

    /// `view` through the lens sample an accumulated depth of field frame is drawn with
    /// ([`crate::photo::LensShift`]), or `view` itself with none.
    fn lens_sampled(&self, view: Mat4) -> Mat4 {
        let shift = match &self.photo {
            Some(photo) => photo.shift(),
            None => self.picture.as_ref().and_then(|picture| picture.shift()),
        };
        match shift {
            Some(shift) => shift.apply(view),
            None => view,
        }
    }

    /// Whether the look-back view is live: the button is held, the player's craft has not
    /// finished, and no camera that takes the view over is running.
    ///
    /// `PlayerStatus_Update` (`0x0883b3b8`) swaps to the backward rig only while
    /// `Ship_State` is 0 or 1 (before the start and racing), and refuses it while the
    /// object at `0x08ab10d8` is active (`+0x2c & 2`), which the intro and photo mode read;
    /// ours takes every override (intro, finish director, photo mode) and the destroy camera
    /// as that refusal. See `docs/ghidra/functions/psp-pulse-usa/look-back.md`.
    #[must_use]
    pub fn looking_back(&self, core: &SimRace) -> bool {
        self.look_back[core.player_slot()]
            && self.camera_override.is_none()
            && self.destroy_camera_now().is_none()
            && !core.sim.world.race[core.player_slot()].finished
    }

    /// [`Self::view`] as this tick leaves it, never blended.
    pub(super) fn tick_view(&self, core: &SimRace) -> Mat4 {
        let base = self.tick_view_unshaken(core);
        if self.camera_override.is_some() {
            return base;
        }
        // The camera turned about its own up and forward, the eye fixed:
        // see `oag_render::camera::shake::Shake::apply`.
        self.contact.shake.apply(base)
    }

    /// [`crate::Race::view_unshaken`] as this tick leaves it, never blended.
    pub(super) fn tick_view_unshaken(&self, core: &SimRace) -> Mat4 {
        if let Some(over) = &self.camera_override {
            return over.view();
        }
        // The player's destroyed craft: the circuit's own camera, not a rig on
        // the craft - see `race::destroy_camera`.
        if let Some(destroyed) = self.destroy_camera_now() {
            return destroyed.view();
        }
        let target = self.camera_target(core);
        if self.looking_back(core) {
            // Rigid and snapped, as the original swaps the published tripod: see
            // `oag_render::camera::backward`. The chase eye below keeps advancing while held,
            // so letting go snaps back to a live chase view.
            let ship = core.ship();
            return oag_render::camera::backward::view(
                target,
                &self.backward_params,
                ship.physics.roll_phase,
                ship.physics.steer_lean,
                self.look_back_lift(core, core.player_slot()),
            );
        }
        if self.camera_view == oag_display::display::CameraView::Internal {
            // Rigid, so there is no per-tick state to advance and nothing to
            // snap: the cockpit is bolted to the hull. The roll phase rides
            // along so the cockpit view rolls with the manoeuvre too - see
            // `oag_render::camera::internal::view`. A Quake's wave lifts the eye
            // where `RaceView::cockpit_quake_lift` says; the simulation's height is
            // computed either way, for the hit gate.
            let quake_lift = self.cockpit_quake_lift(core);
            oag_render::camera::internal::view(
                target,
                &self.internal_params,
                core.ship().physics.roll_phase,
                core.ship().physics.camera_lean,
                quake_lift,
            )
        } else {
            crate::weapons::ridden_view(
                self.camera.view(target, &self.chase_params),
                self.wave_ride(core, core.player_slot()),
            )
        }
    }

    /// The camera's own world position, from the view matrix it produces.
    ///
    /// A view matrix is the inverse of the camera's world transform, so
    /// inverting it back and taking the translation column is the camera's
    /// position. Read out rather than tracked separately so it cannot drift
    /// from what is actually being rendered.
    #[must_use]
    pub fn camera_position(&self, core: &SimRace) -> Vec3 {
        self.view(core).inverse().w_axis.truncate()
    }

    /// The projection for a viewport of the given aspect ratio, with the
    /// player's field-of-view setting applied.
    ///
    /// **`<ExternalCameraFar fov>`'s unit is vertical degrees**, settled
    /// at confidence 94 against `g_camera_fov_degrees`
    /// (`0x08b34310`) on the running game, and read here as such.
    /// `oag_render::camera::projection` still names its parameter
    /// `fov_radians` precisely so that the conversion has to be written at a call
    /// site rather than assumed in a library. The value read from the disc is
    /// printed in the load report, so the assumption is checkable by whoever looks.
    ///
    /// The value is also authored for **one** viewport shape, the PSP's own, which
    /// is the only one the original ever renders into. A window narrower than that
    /// goes through [`oag_render::camera::fit_vertical_fov`], which holds the
    /// horizontal field the authored shape would have had instead of cropping the
    /// sides away; at the PSP's aspect and anything wider it is the authored value
    /// unchanged. That is a presentation choice and is documented as one.
    ///
    /// `setting` is a **percentage of that authored value** and is applied
    /// *before* the fit, so the two compose in the order a reader would expect:
    /// the player widens the field the disc asked for, and the result is then
    /// fitted to whatever shape the window is. At
    /// [`Fov::AUTHORED`](oag_display::display::Fov::AUTHORED) - the default - nothing
    /// is applied at all and this is the projection every capture under
    /// `data/traces/` was taken with.
    ///
    /// `near` is 1.0 rather than something tiny: track half-widths are tens of
    /// units, so a near plane at 0.01 spends the depth range on nothing and
    /// z-fights in the distance.
    ///
    /// # The field widens with speed, and that is the original's own behaviour
    ///
    /// `Ship_UpdateCameraRigs` adds `craft+0x790` to both tripod fovs every
    /// frame, and that term is `0.075 * dot(forward, velocity)` **additive
    /// degrees**. Implemented here as [`SPEED_FOV_GAIN_DEG`], which carries the
    /// evidence: verified live against `g_camera_fov_degrees` to a worst
    /// residual of 0.0007 degrees over 19 samples. See
    /// `docs/rendering/projection-vs-the-original.md`.
    ///
    /// [`RaceView::boost_kick`] is a different thing and is **not** a port of it:
    /// the original's term is present with no boost at all, is driven by speed
    /// rather than by a pad, and adds degrees where `BoostFovKick` multiplies a
    /// tangent. The two compose, in that order.
    ///
    /// **A matched-pose comparison still needs `--camera-fov`.**
    /// [`oag_gameplay::spawn::Ship::place_at`] resets the body, so a posed craft
    /// has zero velocity and this term contributes exactly `0` - the posed frame
    /// renders at the authored field whatever the captured tick's speed was.
    /// Pass the fov computed from that tick's own forward velocity. A
    /// fixed fov instead misregisters by 1.12-1.26x depending on the tick's speed.
    #[must_use]
    pub fn projection(
        &self,
        core: &SimRace,
        aspect: f32,
        far: f32,
        setting: oag_display::display::Fov,
    ) -> Mat4 {
        self.viewpoints
            .eye_projection(oag_render::camera::projection(
                self.vertical_fov(core, aspect, setting),
                aspect,
                NEAR_PLANE,
                far,
            ))
    }

    /// The vertical field of view, in radians, that [`Self::projection`] is
    /// built from - every term that doc lists, composed in its order.
    ///
    /// Its own function so the per-frame `LodGroup` switch reads the same
    /// field the picture is drawn at: `LodGroup_SelectChild` scales a
    /// group's depth by `g_camera_fov_degrees / 65`, which at the default
    /// setting and the authored aspect is this value in degrees. See
    /// `oag_mesh::mesh::LodGroups::child_at`.
    #[must_use]
    pub fn vertical_fov(
        &self,
        core: &SimRace,
        aspect: f32,
        setting: oag_display::display::Fov,
    ) -> f32 {
        if let Some(fov) = self.extra_vertical_fov(core, aspect, setting) {
            return fov;
        }
        // An overridden fov stands in for the authored one and still passes
        // through the player's setting, whose default is identity; it exists to
        // match a captured frame's own field exactly, so it must sit at the
        // same point in the chain as the value it replaces. (It settled the
        // authored unit once; that unit is now recovered, and the flag's job is
        // matched-pose comparison - see `Options::fov_deg`.)
        // Each view authors its own fov, in the same unit at the same aspect, so
        // the live one is whichever perspective is being rendered - a cockpit
        // framed with the chase view's field would be the wrong picture with the
        // right camera.
        let view_fov = if self.looking_back(core) {
            self.backward_params.fov
        } else if self.camera_view == oag_display::display::CameraView::Internal {
            self.internal_params.fov
        } else {
            self.chase_params.fov
        };
        let authored_fov = self
            .camera_override
            .as_ref()
            .and_then(|over| over.fov_deg)
            .or(self.fov_override)
            .unwrap_or(view_fov);
        // The original's speed widen, added to the authored degrees before
        // anything else - which is where `Ship_UpdateCameraRigs` adds it, and it
        // is additive degrees rather than a tangent multiplier. Composed
        // *before* the player's setting so a widened field scales the whole
        // thing proportionally, the same order the boost kick argues for below.
        //
        // It is deliberately not skipped for a `camera_override`: the override
        // stands in for the authored value and this is a separate physical
        // effect. It costs nothing in the calibration path either, because
        // `Ship::place_at` resets the body, so a posed craft has zero velocity
        // and the term is exactly `0` - which is why matching a captured frame
        // still means passing `--camera-fov` computed from that frame's own
        // forward velocity.
        // Both speed terms at the draw alpha, so the field widens smoothly
        // between ticks along with the camera - see `super::between_ticks`.
        let forward_speed =
            self.camera_scalar_between(core, core.tick_forward_speed(), |previous| {
                previous.forward_speed
            });
        let boost_kick =
            self.camera_scalar_between(core, self.boost_kick, |previous| previous.boost_kick);
        // The destroy camera zooms to frame the wreck, with no speed widen:
        // `FUN_08880c04` writes `g_camera_fov_degrees` from its own field.
        let widened_deg = match self.destroy_camera_now() {
            Some(destroyed) if self.camera_override.is_none() => {
                destroyed.fov.clamp(FOV_GUARD_DEG.0, FOV_GUARD_DEG.1)
            }
            _ if self.looking_back(core) && !self.backward_params.speed_widen => authored_fov,
            _ => crate::speed_widened_fov_deg(authored_fov, forward_speed),
        };
        let authored = setting.apply(widened_deg.to_radians());
        // At the draw alpha with the speed terms, so a module's ramp does not step at the tick.
        let offset = self.camera_scalar_between(
            core,
            core.sim.extension_fov_offset(core.player_slot()),
            |previous| previous.fov_offset,
        );
        finish_vertical_fov(
            authored,
            offset,
            boost_kick,
            self.boost_fov_kick.gain(),
            aspect,
        )
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// The section of the craft the picture frames ([`Self::framed_slot`]), [`UNPLACED`] where
    /// it cannot be told. A person's craft is located by the tick in `Ship::segment`; an
    /// opponent's `segment` is never written, and its driver's index on its own line, mapped
    /// to the sample table, is where the simulation has it (photo mode's subject is usually
    /// one).
    pub(super) fn section_of_framed(&self, core: &SimRace) -> u8 {
        let slot = self.framed_slot(core);
        let ship = &core.sim.world.ships[slot];
        let index = if core.sim.world.person_flown(slot) {
            core.sim.located_sample(ship)
        } else {
            let line = usize::try_from(ship.driver.index).unwrap_or(usize::MAX);
            core.sim.located_from(
                ship,
                core.sim.sample_index_for(slot, line).unwrap_or(usize::MAX),
            )
        };
        index.map_or(UNPLACED, |index| {
            core.sim.section_of(index, ship.physics.body.position)
        })
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// The one section the draws are masked with when the camera stands on an authored station
    /// rather than on the craft, `None` for every other camera.
    ///
    /// `Camera_UpdateSpectatorView` publishes the section of the craft in `cam+0x1e4`
    /// (`cam+0x1e8`, through `FUN_08878644`) in every mode, and the visible set the draws are
    /// masked with is that section's row alone (`FUN_0891e908`; no padding, no second source).
    /// The destroy camera and the director's cameras sit hundreds of units from the craft,
    /// where the camera's own section cannot be told from the craft's spline window and was
    /// falling to [`UNPLACED`], which draws everything: Talon's Junction's station 0 sits
    /// inside a tube whose inside the original's mask leaves out.
    #[must_use]
    pub fn station_camera_section(&self, core: &SimRace) -> Option<u8> {
        if self.extra_viewpoint().is_some() || self.photo.is_some() {
            return None;
        }
        self.drawn_craft_of_a_station_camera(core)
            .map(|slot| core.sim.section_of_slot(slot))
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// The craft the camera draws when it stands on an authored station: the destroy camera's
    /// wreck (the player) or the director's drawn craft. `None` for every other camera.
    fn drawn_craft_of_a_station_camera(&self, core: &SimRace) -> Option<usize> {
        if let Some(director) = &self.finish_camera
            && director.is_imposed()
            && let Some(slot) = director.drawn_slot()
        {
            return Some(slot);
        }
        (self.camera_override.is_none() && self.destroy_camera_now().is_some())
            .then(|| core.player_slot())
    }
}

/// What [`Race::watch_laps`] reads of a race's HUD assets: the title's art, and whether the
/// language's table has the three lap lines' ids.
#[cfg(feature = "view")]
#[derive(Debug, Clone, Copy)]
pub struct LapArt {
    art: &'static oag_title::HudArt,
    lines: bool,
    /// How far 2048's `+N` line rises on this layout ([`oag_hud::xp_popup::travel`]).
    xp_travel: Option<f32>,
}

#[cfg(feature = "view")]
impl LapArt {
    /// Read off `hud`.
    #[must_use]
    pub fn of(hud: &oag_hud::Assets) -> Self {
        let lines = hud.art.lap_hud.is_some_and(|lap_hud| {
            hud.context().is_some_and(|cx| {
                [
                    lap_hud.perfect_lap,
                    lap_hud.new_lap_record,
                    lap_hud.final_lap,
                ]
                .iter()
                .all(|id| cx.strings.get(id).is_some())
            })
        });
        let xp_travel = hud
            .context()
            .and_then(|cx| oag_hud::xp_popup::travel(cx.layout, cx.hud_line_height));
        Self {
            art: hud.art,
            lines,
            xp_travel,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::craft_scale;
    #[cfg(feature = "view")]
    use super::hull_draw_factor;
    use oag_race::Mode;

    /// `0.7` in a Detonator race on a title that offers one, `0.75` in every other race.
    #[test]
    fn detonator_pulls_the_chase_rig_in_where_the_title_has_it() {
        assert_eq!(craft_scale(oag_hd::TITLE, Mode::Detonator), 0.7);
        assert_eq!(craft_scale(oag_2048::TITLE, Mode::Detonator), 0.7);
        assert_eq!(craft_scale(oag_hd::TITLE, Mode::TimeTrial), 0.75);
        assert_eq!(craft_scale(oag_pulse::TITLE, Mode::Detonator), 0.75);
    }

    #[cfg(feature = "view")]
    /// HD's Detonator hull is drawn at `0.63` over the model's `0.75`; every other race, and a
    /// title whose Detonator hull scale is not measured (2048, Omega), keeps the model's own.
    #[test]
    fn the_detonator_hull_scale_is_the_titles_where_it_is_measured() {
        assert!((hull_draw_factor(oag_hd::TITLE, Mode::Detonator) - 0.84).abs() < 1e-6);
        assert_eq!(hull_draw_factor(oag_hd::TITLE, Mode::TimeTrial), 1.0);
        assert_eq!(hull_draw_factor(oag_hd::TITLE, Mode::Zone), 1.0);
        assert_eq!(hull_draw_factor(oag_2048::TITLE, Mode::Detonator), 1.0);
        assert_eq!(hull_draw_factor(oag_omega::TITLE, Mode::Detonator), 1.0);
        assert_eq!(hull_draw_factor(oag_pulse::TITLE, Mode::Detonator), 1.0);
    }
}

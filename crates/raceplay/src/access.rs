//! The small reads and writes on a running race: the display and control
//! settings a menu changes under it, and the accessors everything outside asks
//! for.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;

/// How long after release a Plasma does not probe on a title that has not measured the firing
/// craft's box, in seconds (chosen, not measured): between the last slow age and the first
/// riding one of Pulse's recorded bolts, so a tick of rounding cannot move it.
const UNMEASURED_PLASMA_PROBE_WINDOW: f32 = 0.04;

/// The launch scale a title's `*_at_display_scale` field picks.
fn launch_scale(at_display_scale: bool) -> oag_weapons::projectile::LaunchScale {
    if at_display_scale {
        oag_weapons::projectile::LaunchScale::DisplayScaled
    } else {
        oag_weapons::projectile::LaunchScale::Unscaled
    }
}

/// The flight's probe lengths for a title's.
fn probe_lengths(
    lengths: oag_title::weapons::ProbeLengths,
) -> oag_weapons::projectile::ProbeLengths {
    oag_weapons::projectile::ProbeLengths {
        rocket: lengths.rocket,
        missile: lengths.missile,
        plasma: lengths.plasma,
        shuriken: lengths.shuriken,
    }
}

/// The flight's open-air arm for a title's.
fn rocket_open_air(
    arm: oag_title::weapons::RocketOpenAir,
) -> oag_weapons::projectile::RocketOpenAir {
    use oag_title::weapons::RocketOpenAir;
    match arm {
        RocketOpenAir::Falls => oag_weapons::projectile::RocketOpenAir::Falls,
        RocketOpenAir::TurnsAlongNormal => oag_weapons::projectile::RocketOpenAir::TurnsAlongNormal,
    }
}

/// The flight's Plasma fall axis for a title's.
fn plasma_fall(axis: oag_title::weapons::PlasmaFall) -> oag_weapons::projectile::PlasmaFall {
    use oag_title::weapons::PlasmaFall;
    match axis {
        PlasmaFall::AlongCarriedNormal => oag_weapons::projectile::PlasmaFall::AlongCarriedNormal,
        PlasmaFall::WorldY => oag_weapons::projectile::PlasmaFall::WorldY,
    }
}

/// The blast's Bomb reach for a title's.
fn bomb_reach(reach: oag_title::weapons::BombReach) -> oag_weapons::projectile::BombReach {
    use oag_title::weapons::BombReach;
    match reach {
        BombReach::Everyone => oag_weapons::projectile::BombReach::Everyone,
        BombReach::AllButLayer => oag_weapons::projectile::BombReach::AllButLayer,
    }
}

/// The flight's Missile endings for a title's.
fn missile_endings(
    endings: oag_title::weapons::MissileEndings,
) -> oag_weapons::projectile::missile::Endings {
    use oag_title::weapons::{MissileCharge, MissileWall};
    use oag_weapons::projectile::missile::{LaidCharge, WallEnding};
    oag_weapons::projectile::missile::Endings {
        life_seconds: endings.life_seconds,
        glances: endings.glances,
        wall: match endings.wall {
            MissileWall::ClockCue => WallEnding::ClockCue,
            MissileWall::GlanceCue => WallEnding::GlanceCue,
        },
        laid_charge: match endings.laid_charge {
            MissileCharge::Ends => LaidCharge::Ends,
            MissileCharge::FliesOn => LaidCharge::FliesOn,
        },
    }
}

/// The flight's probe rule for a title's own-craft box. A title that has not measured it keeps a
/// Plasma off the probe for [`UNMEASURED_PLASMA_PROBE_WINDOW`] seconds (chosen).
#[must_use]
pub(crate) fn own_craft_probe_for(
    own_box: oag_title::weapons::OwnCraftBox,
) -> oag_weapons::projectile::OwnCraftProbe {
    use oag_title::weapons::OwnCraftBox;
    use oag_weapons::projectile::OwnCraftProbe;
    match own_box {
        OwnCraftBox::Falls => OwnCraftProbe::CraftBox,
        OwnCraftBox::Holds => OwnCraftProbe::CraftBoxHolds,
        OwnCraftBox::Absent => OwnCraftProbe::NoBox,
        OwnCraftBox::PlasmaWindow => OwnCraftProbe::PlasmaWindow(UNMEASURED_PLASMA_PROBE_WINDOW),
    }
}

impl RaceSim {
    /// How many craft are in play, the player included.
    #[must_use]
    pub fn ship_count(&self) -> u8 {
        self.world.ship_count
    }

    /// Chooses which control scheme maps the pilot's buttons.
    ///
    /// A setter for the same reason `set_boost_fov_kick` is one: it is a
    /// preference read from the settings file, and a load's setups are what a
    /// *headless* race needs too. Unlike the kick it changes what the simulation sees, so it is
    /// set once before the first tick and not touched again - a scheme swapped
    /// mid-race would leave a half-finished gesture armed in `ShipState`.
    pub fn set_control_scheme(&mut self, scheme: ControlScheme) {
        self.scheme = scheme;
    }

    /// Ends a Zone race at zone `target` (a network room's setting), or leaves the original's
    /// ending alone for `None`. Does nothing in another mode: only Zone counts zones.
    pub fn set_zone_target(&mut self, target: Option<u16>) {
        for race in &mut self.world.race {
            race.zone_target = target;
        }
    }
}

impl Race {
    #[cfg(feature = "view")]
    /// How far each airbrake flap has swung, left then right, in **radians**.
    ///
    /// Read by the renderer once a frame. Render-only state - see
    /// [`RaceView::flaps`], which holds the same thing on the airbrake's `0..=100`
    /// scale, and note the rates driving it are **not** the force law's.
    #[must_use]
    pub fn airbrake_flaps(&self) -> [f32; 2] {
        self.airbrake_flaps_of(self.core.player_slot())
    }

    #[cfg(feature = "view")]
    /// [`Self::airbrake_flaps`] for the craft in `slot`: fully out on the grid for every craft,
    /// then swung for a craft a person flies and zero for every other.
    #[must_use]
    pub fn airbrake_flaps_of(&self, slot: usize) -> [f32; 2] {
        self.flaps_between(slot)
            .map(|level| self.view.flap_graphics.amount * level / 100.0)
    }
}

impl SimRace {
    /// The team id the craft in `slot` flies, when the grid named one.
    #[must_use]
    pub fn slot_team(&self, slot: usize) -> Option<&str> {
        self.outcome.slot_teams.get(slot).map(String::as_str)
    }
}

impl RaceSim {
    /// Which scheme this race is being driven with.
    #[must_use]
    pub fn control_scheme(&self) -> ControlScheme {
        self.scheme
    }
}

impl Race {
    #[cfg(feature = "view")]
    /// Sets how strong the boost's field-of-view kick is. `[graphics]
    /// boost_fov_kick`.
    ///
    /// A setter rather than a [`ViewSetup`] field because the kick is a display
    /// choice the loader cannot see; threading a graphics
    /// setting through the loader would put it in front of every caller that has
    /// no screen. [`oag_display::display::BoostFovKick::OFF`] leaves [`crate::RaceView::projection`]
    /// bit-identical to what it returned before the effect existed.
    /// The field of view the picture is being drawn at, for the lock-on reticle.
    ///
    /// See [`RaceView::sight_fov`]. Cheap and idempotent, so the frame loop may set
    /// it every frame rather than tracking whether the setting moved.
    pub fn set_sight_fov(&mut self, fov: oag_display::display::Fov) {
        self.view.sight_fov = fov;
    }

    #[cfg(feature = "view")]
    /// How far out the authored `LodGroup`s switch to their coarser tiers -
    /// `[render_profiles.<title>] model_detail`. Render-only, cheap and
    /// idempotent like [`Self::set_sight_fov`], so the frame loop sets it
    /// every frame and the menu row applies live.
    pub fn set_model_detail(&mut self, detail: oag_mesh::mesh::ModelDetail) {
        self.view.model_detail = detail;
    }

    #[cfg(feature = "view")]
    /// How far out a PSP `.vex` model keeps its finer texture levels -
    /// `[render_profiles.<title>] texture_detail`. Render-only and idempotent
    /// like [`Self::set_model_detail`], so the frame loop sets it every frame
    /// and the menu row applies live.
    pub fn set_texture_detail(&mut self, detail: oag_mesh_render::mesh_render::TextureDetail) {
        self.view.texture_detail = detail;
    }

    #[cfg(feature = "view")]
    /// The preset [`Self::set_texture_detail`] last set; the frame writes it
    /// into the scene uniform.
    #[must_use]
    pub fn texture_detail(&self) -> oag_mesh_render::mesh_render::TextureDetail {
        self.view.texture_detail
    }

    #[cfg(feature = "view")]
    /// What the weather adds to the original's - `[render_profiles.<title>] weather`.
    /// Render-only and idempotent like [`Self::set_trail_order`], so the frame
    /// loop sets it every frame and the menu row applies live.
    pub fn set_weather(&mut self, weather: oag_display::display::Weather) {
        self.view.weather = weather;
    }

    #[cfg(feature = "view")]
    /// The wet road the scene uniform carries, `0.0..=1.0`: the circuit's rain
    /// (see [`crate::scenery_fx::weather::wetness`]) under the enhanced weather
    /// setting, and exactly `0.0` at `original`, whatever the weather.
    #[must_use]
    pub fn wet_road(&self) -> f32 {
        if self.view.enhanced_weather() {
            self.view.scenery_fx.weather().wet_road()
        } else {
            0.0
        }
    }

    #[cfg(feature = "view")]
    /// Where the PSP ribbons draw against the circuit's blended list -
    /// `[render_profiles.<title>] trail_order`. Render-only and idempotent like
    /// [`Self::set_texture_detail`], so the frame loop sets it every frame and
    /// the menu row applies live.
    pub fn set_trail_order(&mut self, order: oag_display::display::TrailOrder) {
        self.view.trail_order = order;
    }

    #[cfg(feature = "view")]
    /// How the circuit's blended list is sorted - `[render_profiles.<title>] scenery_sort`.
    /// Render-only and idempotent like [`Self::set_trail_order`], so the frame loop sets it
    /// every frame and the menu row applies live.
    pub fn set_scenery_sort(&mut self, sort: oag_display::display::ScenerySort) {
        self.view.scenery_sort = sort;
    }

    #[cfg(feature = "view")]
    /// What [`Self::set_scenery_sort`] last set.
    #[must_use]
    pub fn scenery_sort(&self) -> oag_display::display::ScenerySort {
        self.view.scenery_sort
    }

    #[cfg(feature = "view")]
    /// Whether the circuit's blended foliage lays its own depth down before the list draws
    /// ([`oag_display::display::ScenerySort::Depth`]). Only the PSP preset's list B has a
    /// per-mesh key to correct; HD's tube and the titles that share it keep their own order,
    /// and the menu offers no choice there.
    #[must_use]
    pub fn writes_foliage_depth(&self) -> bool {
        !self.hd_trail_active() && self.view.scenery_sort.writes_foliage_depth()
    }

    #[cfg(feature = "view")]
    /// How long the PSP ribbons are - `[render_profiles.<title>] trail_length`. Render-only
    /// and idempotent: the frame loop sets it every frame, and a change of length restarts
    /// every ring, so the ribbons draw again once they are full. HD's tube has its own length
    /// and ignores it.
    pub fn set_trail_length(&mut self, length: oag_display::display::TrailLength) {
        if self.view.hd_trail_active {
            return;
        }
        let samples = match length {
            oag_display::display::TrailLength::Original => oag_fx::exhaust::TRAIL_SAMPLES,
            oag_display::display::TrailLength::Hd => oag_fx::exhaust::LONG_TRAIL_SAMPLES,
        };
        for exhaust in self.view.exhaust.iter_mut() {
            exhaust.set_trail_samples(samples);
        }
    }

    #[cfg(feature = "view")]
    /// Whether this frame records the ribbons ahead of the circuit's blended
    /// list (`Recorder::draw_ribbons`): the original's order for the PSP
    /// preset unless the player chose [`oag_display::display::TrailOrder::OverFloors`].
    /// HD's tube keeps the old order whatever the setting says: its queue key
    /// is unread, and the menu offers no choice there.
    #[must_use]
    pub fn ribbons_first(&self) -> bool {
        !self.hd_trail_active() && self.view.trail_order.ribbons_first()
    }

    #[cfg(feature = "view")]
    /// Whether the circuit's blended list (list B: trees, translucent floor patches, glass)
    /// draws after the pads and the hulls rather than inside the circuit's own draw. The PSP
    /// preset's order whichever [`oag_display::display::TrailOrder`] is chosen, since the
    /// setting places the ribbons and nothing else: a list-B mesh writes no depth, so drawn
    /// before a pad it is painted over by the pad behind it
    /// (`docs/rendering/draw-order.md`, "Hull, pads and trees on Platinum Rush White"). HD's
    /// tube keeps the circuit whole: its queue keys are unread.
    #[must_use]
    pub fn blended_after_craft(&self) -> bool {
        !self.hd_trail_active()
    }

    #[cfg(feature = "view")]
    /// The lock-on reticle, for whoever draws it.
    ///
    /// Render-only state - see [`RaceView::sight`] - so this returning a borrow
    /// rather than a copy costs nothing and cannot be mistaken for world state.
    #[must_use]
    pub fn sight(&self) -> &oag_race::sight::Sight {
        &self.view.sight
    }

    #[cfg(feature = "view")]
    /// The grid slot `slot`'s reticle projects into: its view's, so a slot in a window cut
    /// left and right reads the `vert_` family's view and every other slot the one-view
    /// grid (`fit_sights`).
    #[must_use]
    pub fn sight_screen_of(&self, slot: usize) -> [f32; 2] {
        if slot == self.core.player_slot() {
            self.view.sight.screen()
        } else {
            self.view.huds[slot].sight.screen()
        }
    }

    #[cfg(feature = "view")]
    /// What the reticle is doing, which is what `~ROCKLOCK` plays off.
    #[must_use]
    pub fn sight_state(&self) -> oag_race::sight::State {
        self.view.sight_state
    }

    #[cfg(feature = "view")]
    pub fn set_boost_fov_kick(&mut self, kick: oag_display::display::BoostFovKick) {
        self.view.boost_fov_kick = kick;
        if kick == oag_display::display::BoostFovKick::OFF {
            self.view.boost_kick = 0.0;
        }
    }

    #[cfg(feature = "view")]
    /// What this race was actually built with, for the `BOOST FOV KICK` row's
    /// restart note - see `Self::set_boost_fov_kick`, which is called once at
    /// `Race::start` and does not track the settings file afterwards.
    #[must_use]
    pub fn boost_fov_kick(&self) -> oag_display::display::BoostFovKick {
        self.view.boost_fov_kick
    }

    #[cfg(feature = "view")]
    /// Chooses which of the three perspectives to render from. `[graphics]
    /// camera_view`.
    ///
    /// A setter for the same reason `set_boost_fov_kick` is one - and unlike that
    /// one this is called **during** a race as well as before it, because the
    /// original binds the choice to a button. Everything it touches is
    /// render-only, so calling it mid-race cannot change what the simulation does
    /// next; that is the property
    /// `tests::cycling_the_camera_changes_no_simulation_state` pins.
    ///
    /// **The chase eye is snapped on a change between the two external views**,
    /// not sprung across. They share one eye and their anchors are metres apart,
    /// so springing would sweep the camera through the world for a second - the
    /// same reason [`Chase::snapped`] exists for a race start and a respawn.
    /// Whether the original springs or snaps between them is **not recovered**:
    /// it keeps a separate previous-eye per rig, so it does neither, and
    /// reproducing that needs a second [`Chase`] rather than a decision here.
    pub fn set_camera_view(&mut self, view: oag_display::display::CameraView) {
        if view == self.view.camera_view {
            return;
        }
        self.view.camera_view = view;
        self.view.chase_params = chase_block_for(view, self.view.chase_far, self.view.chase_close);
        self.view.camera =
            Chase::snapped(self.view.camera_target(&self.core), &self.view.chase_params);
    }

    #[cfg(feature = "view")]
    /// Flies the far chase views (the player's and each split-screen seat's) on `camera`'s rig.
    /// `[graphics] chase_camera`, already passed through
    /// [`ChaseCamera::flown`](oag_display::display::ChaseCamera::flown): the caller knows the
    /// title. Render-only, so it may change mid-race.
    pub fn set_chase_camera(&mut self, camera: oag_display::display::ChaseCamera) {
        self.view.viewpoints.chase_camera = camera;
    }

    #[cfg(feature = "view")]
    /// The far chase rig in force.
    #[must_use]
    pub fn chase_camera(&self) -> oag_display::display::ChaseCamera {
        self.view.viewpoints.chase_camera
    }

    #[cfg(feature = "view")]
    /// Which perspective this race is rendering from.
    #[must_use]
    pub fn camera_view(&self) -> oag_display::display::CameraView {
        self.view.camera_view
    }

    #[cfg(feature = "view")]
    /// Holds or releases the look-back button for the player's view, this frame.
    ///
    /// The original reads the held state every frame and swaps the published camera to the
    /// backward rig while it is held (`PlayerStatus_Update`, `0x0883b3b8`); nothing in its
    /// simulation reads the button, so neither does ours
    /// (`docs/ghidra/functions/psp-pulse-usa/look-back.md`).
    pub fn set_look_back(&mut self, held: bool) {
        self.set_seat_look_back(self.core.player_slot(), held);
    }

    #[cfg(feature = "view")]
    /// [`Self::set_look_back`] for the seat in `slot`: the player's own view for the
    /// player's slot, that seat's own view of a split screen for another. A slot past the
    /// grid is ignored.
    pub fn set_seat_look_back(&mut self, slot: usize, held: bool) {
        let view = &mut *self.view;
        let (Some(flag), Some(cuts)) = (
            view.look_back.get_mut(slot),
            view.look_back_cuts.get_mut(slot),
        ) else {
            return;
        };
        if *flag != held {
            *flag = held;
            *cuts = cuts.wrapping_add(1);
        }
    }

    #[cfg(feature = "view")]
    /// Whether the picture is the look-back view this frame: the button is held and nothing
    /// that takes the camera over (an intro, the finish director, photo mode, the destroy
    /// camera) is running. See [`crate::RaceView::looking_back`].
    #[must_use]
    pub fn looks_back(&self) -> bool {
        self.view.looking_back(&self.core)
    }

    #[cfg(feature = "view")]
    /// Whether the player's own hull is left out of the picture: in the cockpit and while
    /// looking back, whose eye sits inside the hull (`PlayerStatus_Update` sets the craft's
    /// hide byte `+0x6d` and clears its model node's visible bit).
    #[must_use]
    pub fn hides_own_hull(&self) -> bool {
        !self.view.draws_own_ship(&self.core)
    }
}

impl RaceSim {
    /// How many times a `Reset` contact has respawned the player this race.
    #[must_use]
    pub fn respawns(&self) -> u32 {
        self.respawns[0]
    }
}

impl Race {
    #[cfg(feature = "view")]
    /// How many times a viewer has put this race at another tick ([`Self::restore_for_viewing`]).
    #[must_use]
    pub fn viewer_restores(&self) -> u32 {
        self.view.restores
    }
}

impl RaceSim {
    /// The same, for any craft on the grid.
    ///
    /// Out of bounds reads zero rather than panicking: a caller sweeping
    /// [`oag_gameplay::MAX_SHIPS`] slots on a six-craft grid is asking a fair
    /// question and the answer is "none".
    #[must_use]
    pub fn respawns_of(&self, slot: usize) -> u32 {
        self.respawns.get(slot).copied().unwrap_or(0)
    }

    /// How many times `slot`'s craft has been put somewhere else on the circuit: its
    /// respawns and its moves along it (`crate::transit`). What a camera or the
    /// between-ticks blend cuts on rather than sweeping across the gap.
    #[must_use]
    pub fn placements_of(&self, slot: usize) -> u32 {
        let jumps = self.jumps.get(slot).copied().unwrap_or(0);
        self.respawns_of(slot).wrapping_add(jumps)
    }

    /// The speed a reset would launch `slot` at now: its speed latched on its
    /// last fully grounded tick, right after its own step, times a quarter plus
    /// 50 ([`crate::breadcrumbs`]). A caller reading velocity after
    /// [`Race::tick`] sees the craft after the rest of the field and the
    /// weapons have moved it too, so it cannot rebuild this from outside.
    #[must_use]
    pub fn reset_launch_speed_of(&self, slot: usize) -> f32 {
        self.breadcrumbs
            .get(slot)
            .map_or(0.0, crate::breadcrumbs::Breadcrumbs::launch_speed)
    }

    /// Person `slot`'s original autopilot driver, once it has flown
    /// ([`RaceSim::autopilot_controls`]); `None` before, on a title with no
    /// original tables, or under `--autopilot-skill`/`--autopilot-pilot`.
    #[must_use]
    pub fn original_autopilot(&self, slot: usize) -> Option<&oag_ai::original::Autopilot> {
        self.autopilots.get(slot).and_then(Option::as_deref)
    }

    /// Which trigger fired this craft's most recent respawn, `None` if it has
    /// not had one. See [`respawn::RespawnCause`](super::respawn::RespawnCause).
    #[must_use]
    pub fn last_respawn_cause_of(&self, slot: usize) -> Option<RespawnCause> {
        self.last_respawn_cause.get(slot).copied().flatten()
    }

    /// Whether respawning has given up on this craft after
    /// [`RESPAWN_GIVE_UP`](oag_race::recovery::RESPAWN_GIVE_UP) back-to-back
    /// rescues. Once set no trigger fires for it again, so a survey has to
    /// know.
    #[must_use]
    pub fn respawn_given_up_of(&self, slot: usize) -> bool {
        self.respawn_disabled.get(slot).copied().unwrap_or(false)
    }

    /// How many barrel rolls an **opponent** has armed this race.
    ///
    /// Counted for the deviation our AI carries and the original's does not -
    /// see `Race::rolls_armed`. Out of bounds reads zero, as
    /// [`Self::respawns_of`] does, and **slot 0 is structurally always zero**:
    /// the player's craft is stepped by `Race::tick` rather than by
    /// `Race::step_opponents`, which is the only thing that counts. A roll the
    /// player flies - or one their own driver flies under `--autopilot` - is
    /// not counted here.
    #[must_use]
    pub fn rolls_armed_of(&self, slot: usize) -> u32 {
        self.rolls_armed.get(slot).copied().unwrap_or(0)
    }

    /// What those rolls cost it, in shield-pool units.
    #[must_use]
    pub fn roll_shield_spent_of(&self, slot: usize) -> f32 {
        self.rolls_spent.get(slot).copied().unwrap_or(0.0)
    }

    /// How many ticks a craft has spent touching a wall this race: an opponent's
    /// from `Race::step_opponents`, a person's (the autopilot's included) from
    /// `Race::step_player`. See
    /// [`oag_raceplay::RaceSim::wall_contact_ticks`] for why this counts
    /// contacts rather than inbound impacts, and why a contact here is a wall
    /// by construction rather than by a geometric test on the normal.
    ///
    /// [`oag_raceplay::RaceSim::wall_contact_ticks`]: crate::RaceSim
    #[must_use]
    pub fn wall_contact_ticks_of(&self, slot: usize) -> u32 {
        self.wall_contact_ticks.get(slot).copied().unwrap_or(0)
    }

    /// How many times `slot`'s driver has been steered between the ring and
    /// the routes: once a tick it is driven ([`crate::RaceSim::branching_steps`]).
    #[must_use]
    pub fn branching_steps_of(&self, slot: usize) -> u32 {
        self.branching_steps.get(slot).copied().unwrap_or(0)
    }

    /// How many times `slot`'s driver has been re-committed to another side of a
    /// fork it is past the split of ([`crate::RaceSim::recommits`]).
    #[must_use]
    pub fn recommits_of(&self, slot: usize) -> u32 {
        self.recommits.get(slot).copied().unwrap_or(0)
    }

    /// The tuning every level of our driver degrades from in this race: the default with
    /// the enabled mods' `[ai-aim]` on it (`docs/tools/mods.md`, "AI aim").
    #[must_use]
    pub fn ai_measured(&self) -> oag_ai::Tuning {
        self.ai_measured
    }

    /// The tuning the field's AI drives with; [`Self::set_ai_tuning`] replaces it.
    #[must_use]
    pub fn ai_tuning(&self) -> oag_ai::Tuning {
        self.ai_tuning
    }

    /// `slot`'s latest wall or craft contact, with the tick it happened on: compare it with
    /// [`oag_gameplay::World::tick`] for "this tick".
    #[must_use]
    pub fn last_contact_of(&self, slot: usize) -> Option<crate::ContactReport> {
        self.last_contact.get(slot).copied().flatten()
    }

    /// The step's title-dependent environment, as every craft of this race is stepped with it:
    /// the laws and the class's gravity scale and term, everything else at its default. For a
    /// pose walk that steps a captured state once.
    #[must_use]
    pub fn step_environment(&self) -> oag_physics::Environment {
        oag_physics::Environment {
            laws: self.physics_laws,
            class_gravity_scale: self.class_gravity_scale,
            class_gravity_term: self.class_gravity_term,
            ..oag_physics::Environment::default()
        }
    }

    /// The inbound subset of [`Self::wall_contact_ticks_of`] - ticks the craft
    /// arrived at a wall rather than ticks it was scraping one.
    #[must_use]
    pub fn wall_inbound_ticks_of(&self, slot: usize) -> u32 {
        self.wall_inbound_ticks.get(slot).copied().unwrap_or(0)
    }

    /// What those contacts **charged** a craft, in shield-pool units.
    ///
    /// Charged, not lost: a craft already at zero is charged the same and loses
    /// nothing. Read it beside the end-of-run pool.
    #[must_use]
    pub fn wall_shield_charged_of(&self, slot: usize) -> f32 {
        self.wall_damage.get(slot).copied().unwrap_or(0.0)
    }

    /// What craft-to-craft bumps took from a craft's pool, in shield-pool units.
    #[must_use]
    pub fn pair_shield_lost_of(&self, slot: usize) -> f32 {
        self.pair_damage.get(slot).copied().unwrap_or(0.0)
    }

    /// What weapon hits took from a craft's pool, in shield-pool units: the pool's
    /// fall across the projectile step and the Quake, LeachBeam and Repulser
    /// advances.
    #[must_use]
    pub fn weapon_shield_lost_of(&self, slot: usize) -> f32 {
        self.weapon_damage.get(slot).copied().unwrap_or(0.0)
    }

    /// The craft whose weapon last hit `slot`, which an Eliminator credits the kill to.
    #[must_use]
    pub fn last_damager_of(&self, slot: usize) -> Option<u8> {
        self.last_damager.get(slot).copied().flatten()
    }

    /// Every craft's shield pool, for [`Self::charge_weapon_damage`].
    pub(super) fn shields(&self) -> [f32; oag_gameplay::MAX_SHIPS] {
        std::array::from_fn(|slot| self.world.ships[slot].physics.shield)
    }

    /// Adds each pool's fall since `before` to [`Self::weapon_shield_lost_of`].
    pub(super) fn charge_weapon_damage(&mut self, before: &[f32; oag_gameplay::MAX_SHIPS]) {
        for (slot, before) in before.iter().enumerate() {
            let lost = before - self.world.ships[slot].physics.shield;
            if lost > 0.0 {
                self.weapon_damage[slot] += lost;
                self.meter_damage(slot, lost);
            }
        }
    }

    /// Ticks a craft has spent touching another craft, counted once a tick
    /// however many pairs it is in.
    #[must_use]
    pub fn pair_contact_ticks_of(&self, slot: usize) -> u32 {
        self.pair_contact_ticks.get(slot).copied().unwrap_or(0)
    }

    /// How many ticks a craft was still racing - the denominator
    /// [`Self::wall_contact_ticks_of`] and [`Self::wall_shield_charged_of`] are
    /// counted over. A wrecked craft is released and keeps being integrated, so
    /// a row that died early covers fewer ticks than one that finished.
    #[must_use]
    pub fn racing_ticks_of(&self, slot: usize) -> u32 {
        self.wall_racing_ticks.get(slot).copied().unwrap_or(0)
    }

    /// How far slot `slot` has raced, laps included; `None` on a track whose
    /// chain does not close.
    #[must_use]
    pub fn race_distance_of(&self, slot: usize) -> Option<f32> {
        let course = self.course.as_deref()?;
        Some(self.world.ships.get(slot)?.standing.distance(course))
    }

    /// The race's weapon table, `None` with weapons off or none read.
    #[must_use]
    pub fn weapon_stats(&self) -> Option<&oag_tables::weapons::WeaponStats> {
        self.weapons.as_deref()
    }

    /// How this title's projectiles write their velocity on a floor,
    /// `oag_title::weapons::Weapons::floor_arms_ride_launch_normal` and
    /// `floor_arms_steer_to_ride_point`.
    #[must_use]
    pub fn floor_arms(&self) -> oag_weapons::projectile::FloorArms {
        if self.floor_arms_ride_launch_normal {
            oag_weapons::projectile::FloorArms::LaunchNormal
        } else if self.floor_arms_steer_to_ride_point {
            oag_weapons::projectile::FloorArms::SteerToRidePoint
        } else {
            oag_weapons::projectile::FloorArms::ParallelToFloor
        }
    }

    /// The title's flight laws for the flyers that probe the track: [`Self::floor_arms`] with
    /// `oag_title::weapons::Weapons::surface_probe_lengths`, `rocket_open_air`,
    /// `plasma_fall`, `missile_endings` and `bomb_reach`.
    #[must_use]
    pub fn flight_laws(&self) -> oag_weapons::projectile::FlightLaws {
        oag_weapons::projectile::FlightLaws {
            floor_arms: self.floor_arms(),
            probes: probe_lengths(self.surface_probe_lengths),
            rocket_open_air: rocket_open_air(self.rocket_open_air),
            plasma_fall: plasma_fall(self.plasma_fall),
            missile_endings: missile_endings(self.missile_endings),
            bomb_reach: bomb_reach(self.bomb_reach),
        }
    }

    /// How fast this title's Rocket leaves the craft,
    /// `oag_title::weapons::Weapons::rocket_launch_at_display_scale`.
    #[must_use]
    pub fn rocket_release(&self) -> oag_weapons::projectile::LaunchScale {
        launch_scale(self.rocket_launch_at_display_scale)
    }

    /// How fast this title's Plasma bolt leaves the craft's weapon node,
    /// `oag_title::weapons::Weapons::plasma_release_at_display_scale`.
    #[must_use]
    pub fn plasma_release(&self) -> oag_weapons::projectile::LaunchScale {
        launch_scale(self.plasma_release_at_display_scale)
    }

    /// How a projectile's probes treat a craft's box,
    /// `oag_title::weapons::Weapons::own_craft_box_hides_track` ([`own_craft_probe_for`]).
    #[must_use]
    pub fn own_craft_probe(&self) -> oag_weapons::projectile::OwnCraftProbe {
        own_craft_probe_for(self.own_craft_box_hides_track)
    }

    /// The fixed timestep, from [`TickRate::DEFAULT`].
    #[must_use]
    pub fn dt(&self) -> f32 {
        self.dt
    }
}

impl SimRace {
    /// Which grid slot the person at this screen is flying.
    ///
    /// [`oag_gameplay::World::primary_slot`], and `0` under every session this
    /// engine currently starts. **The accessor every presentation-side reader
    /// goes through** - a HUD, a camera, a medal, a records row - so that when
    /// a second local player arrives, "which craft is this view about" is a
    /// parameter in one place rather than a literal `0` in thirty.
    ///
    /// In a network race, the seat [`Race::set_seat`] names: there every person's
    /// slot is remote on every peer, so the world's lowest person slot is not
    /// necessarily this machine's.
    #[must_use]
    pub fn player_slot(&self) -> usize {
        self.outcome
            .seat
            .unwrap_or_else(|| self.sim.world.primary_slot())
    }

    /// Whether `slot`'s person is one this machine's speakers are for.
    ///
    /// A network client names its seat ([`Race::set_seat`]) and hears that seat
    /// alone: every person is person-flown on its copy of the world, and a dry
    /// line (`Cue::Disengaging`, the held `~AUTOPILOT`) from another seat would
    /// play in its ear. Without a seat, every person flown at this machine is
    /// heard, because one output serves all of them (a split screen, or one
    /// window per seat). **Chosen, not measured**: HD's `Autopilot_Update`
    /// (`0x00129988`) has no seat test of its own, and the play helper it calls
    /// (`0x000cfeb8`) gates on flags whose meaning is unread, see
    /// `docs/ghidra/functions/ps3-hdfury-eu/autopilot.md`.
    #[must_use]
    pub fn heard_here(&self, slot: usize) -> bool {
        match self.outcome.seat {
            Some(seat) => slot == seat,
            None => {
                slot == self.sim.world.primary_slot()
                    || self.sim.world.controllers.get(slot)
                        == Some(&oag_gameplay::Controller::Local)
            }
        }
    }
}

impl Race {
    /// Names the slot this machine's person flies in a network race, for every
    /// presentation-side reader ([`SimRace::player_slot`]) and for the correction
    /// glide, which carries the camera and its craft together. Not simulation state: the
    /// seat is the race's [`Outcome`](crate::outcome::Outcome), outside `RaceSim` and its hash.
    pub fn set_seat(&mut self, slot: Option<usize>) {
        self.core.sim.recorder = slot.filter(|&slot| slot < oag_gameplay::MAX_PLAYERS);
        self.look_from_seat(slot);
    }

    /// Moves the player's side of the picture to `slot` without changing whose race this is: a
    /// viewer following another craft. The run statistics stay with [`Self::set_seat`]'s.
    pub(crate) fn look_from_seat(&mut self, slot: Option<usize>) {
        #[cfg(feature = "view")]
        let followed = self.core.player_slot();
        self.core.outcome.seat = slot.filter(|&slot| slot < oag_gameplay::MAX_PLAYERS);
        // The camera starts settled on the craft it now follows, as a race start's does; a
        // seat that names the craft it already follows is no cut.
        #[cfg(feature = "view")]
        if self.core.player_slot() != followed {
            self.view.camera =
                Chase::snapped(self.view.camera_target(&self.core), &self.view.chase_params);
        }
    }
}

impl RaceSim {
    /// The slot [`RaceSim::run_stats`] counts.
    pub(crate) fn recorder_slot(&self) -> usize {
        self.recorder.unwrap_or_else(|| self.world.primary_slot())
    }
}

impl SimRace {
    /// The player's ship.
    #[must_use]
    pub fn ship(&self) -> &Ship {
        &self.sim.world.ships[self.player_slot()]
    }

    /// The player's lap, place and finish tick.
    ///
    /// [`Self::ship`]'s `standing`, named because the HUD and the records row
    /// want exactly this and nothing else off the craft.
    #[must_use]
    pub fn player_standing(&self) -> &oag_race::Standing {
        &self.ship().standing
    }

    /// What the player's craft is carrying, if anything.
    ///
    /// A convenience over `ship().pickup.weapon`, and the accessor the HUD
    /// reads: which pickup is held is presentation-facing in a way the rest of
    /// [`Ship`] is not.
    #[must_use]
    pub fn ship_pickup(&self) -> Option<oag_tables::weapons::Weapon> {
        self.ship().pickup.weapon
    }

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
                | oag_title::destroyed::DestroyedSound::BlowupAndPlayerBlasts
        ) && self.sim.zone_end().is_none()
            && self.ship().physics.craft_state == oag_physics::CraftState::Destroyed
    }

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

    /// Whether `slot` has a Shield up that is heard: a pickup's, never one a weapon raised
    /// ([`oag_gameplay::weapon_shield`]).
    ///
    /// A *level*, not an edge, and that is what `~SHIELD` wants:
    /// `Shield_Activate` opens a looping voice with a handle and the shield's
    /// own expiry releases it, so the voice's lifetime is exactly this
    /// predicate's.
    #[must_use]
    pub fn shield_is_up(&self, slot: usize) -> bool {
        self.sim
            .world
            .ships
            .get(slot)
            .is_some_and(oag_gameplay::Ship::shield_is_heard)
    }
}

impl RaceSim {
    /// The resampled spline, for a caller that wants to measure against it.
    #[must_use]
    pub fn spline(&self) -> &Spline {
        &self.spline
    }

    /// The collision world the race queries, for a caller that wants to run the
    /// same probe a projectile does and see what it saw.
    ///
    /// Read-only, and a verification aid in the same sense [`Self::spline`]
    /// is: a projectile that vanishes mid-flight is explained by re-running
    /// its surface probe and its flight sweep against exactly this world, not
    /// one rebuilt from the same disc by a test's own loader.
    #[must_use]
    pub fn collision(&self) -> &CollisionWorld {
        &self.collision
    }

    /// The force-law constants every craft of this race flies, the title's.
    ///
    /// For stepping `oag_physics` outside a race under the same laws, as a pose walk against a
    /// capture of the original does.
    #[must_use]
    pub fn physics_laws(&self) -> oag_physics::laws::Laws {
        self.physics_laws
    }
}

impl RaceSim {
    /// The Missile's authored `<Stats>`, or `None` when the table did not load or
    /// authors no Missile.
    ///
    /// An accessor rather than a public field, because `weapons` is the whole
    /// table and only the blocks with a consumer should be reachable from
    /// outside. Read by `crates/raceplay/tests/missile_ground_truth.rs`, which links
    /// the library and so cannot see the field.
    #[must_use]
    pub fn missile_stats(&self) -> Option<oag_tables::weapons::MissileStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::missile)
    }

    /// The LeachBeam's authored `<Stats>`, or `None` when the table did not
    /// load or authors no LeachBeam.
    ///
    /// An accessor for [`Self::missile_stats`]'s reason. Read by
    /// `crates/raceplay/tests/lock_sight_ground_truth.rs`, which asks it of **each**
    /// title: whether a disc authors this block is what decides whether its
    /// reticle can be driven for the second lockable weapon at all, and the
    /// answer differs across the three.
    #[must_use]
    pub fn leach_beam_stats(&self) -> Option<oag_tables::weapons::LeachBeamStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::leach_beam)
    }

    /// The Mine's authored `<Stats>`, or `None` when the table did not load or
    /// authors no Mine.
    ///
    /// An accessor for [`Self::missile_stats`]'s reason. Read by
    /// `crates/raceplay/tests/mine_ground_truth.rs`.
    #[must_use]
    pub fn mine_stats(&self) -> Option<oag_tables::weapons::MineStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::mine)
    }

    /// The Quake's authored `<Stats>`, or `None` when the table did not load
    /// or authors no Quake.
    ///
    /// An accessor for [`Self::missile_stats`]'s reason. Read by
    /// `crates/raceplay/tests/mine_ground_truth.rs`, which launches a wave over a
    /// laid mine.
    #[must_use]
    pub fn quake_stats(&self) -> Option<oag_tables::weapons::QuakeStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::quake)
    }

    /// The Shuriken's authored `<Stats>`, or `None` when the table did not load
    /// or authors no Shuriken.
    ///
    /// An accessor for [`Self::missile_stats`]'s reason. Read by
    /// `crates/raceplay/tests/shuriken_ground_truth.rs`.
    #[must_use]
    pub fn shuriken_stats(&self) -> Option<oag_tables::weapons::ShurikenStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::shuriken)
    }

    /// The Rocket's authored `<Stats>`, or `None` when the table did not load or
    /// authors no Rocket.
    ///
    /// An accessor for [`Self::missile_stats`]'s reason. Read by
    /// `crates/raceplay/tests/plasma_ground_truth.rs`, which compares the two
    /// blocks against each other to prove they are two rather than one read
    /// twice.
    #[must_use]
    pub fn rocket_stats(&self) -> Option<oag_tables::weapons::RocketStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::rocket)
    }

    /// The Plasma's authored `<Stats>`, or `None` when the table did not load or
    /// authors no Plasma.
    ///
    /// An accessor for [`Self::missile_stats`]'s reason. Read by
    /// `crates/raceplay/tests/plasma_ground_truth.rs`.
    #[must_use]
    pub fn plasma_stats(&self) -> Option<oag_tables::weapons::PlasmaStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::plasma)
    }

    /// The Cannon's authored `<Stats>`, or `None` when the table did not load or
    /// authors no Cannon.
    ///
    /// An accessor for [`Self::missile_stats`]'s reason. Read by
    /// `crates/raceplay/tests/cannon_ground_truth.rs`.
    #[must_use]
    pub fn cannon_stats(&self) -> Option<oag_tables::weapons::CannonStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::cannon)
    }

    /// `<Weapon type="Global"><Stats slowdown_limit>`, or `None` when the table
    /// did not load.
    ///
    /// The ceiling on **seconds of weapon slowdown outstanding** that
    /// [`oag_weapons::slowdown::drain`] is handed every tick. An accessor for
    /// [`Self::missile_stats`]'s reason, and the one figure of the mechanic a
    /// test can reach without reproducing an authored number: it is what a
    /// craft's timer is asserted *against* rather than a value to assert.
    #[must_use]
    pub fn slowdown_limit(&self) -> Option<f32> {
        self.weapons.as_deref().map(|table| table.slowdown_limit)
    }

    /// The Bomb's authored `<Stats>`, or `None` when the table did not load or
    /// authors no Bomb.
    #[must_use]
    pub fn bomb_stats(&self) -> Option<oag_tables::weapons::BombStats> {
        self.weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::bomb)
    }
}

#[cfg(feature = "view")]
/// The external block `view` flies with.
///
/// Shared by [`Race::set_camera_view`] and the race start, so a race that begins
/// on [`CameraView::default`] holds the block that view names rather than
/// whichever one the constructor happened to be handed first.
///
/// The cockpit view does not use these, but leaving the *far* block installed
/// means a cycle back out of the cockpit lands on the block the next external
/// view will want anyway.
pub(super) fn chase_block_for(
    view: oag_display::display::CameraView,
    far: ChaseParams,
    close: ChaseParams,
) -> ChaseParams {
    match view {
        oag_display::display::CameraView::Close => close,
        oag_display::display::CameraView::Internal | oag_display::display::CameraView::Far => far,
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Whether the player's own hull should be drawn this frame.
    ///
    /// False in the cockpit view and while looking back ([`Self::looking_back`]), whose eye
    /// the original puts inside the hull and hides it for. Read by [`Scene::render`], which skips
    /// the draw call rather than moving the model: see
    /// [`oag_display::display::CameraView::draws_own_ship`] for the evidence and its
    /// confidence.
    ///
    /// **The exhaust plume, the boost plume and the collision sparks are still
    /// drawn.** The recovered flag covers the hull and nothing else, so the
    /// alternative would be inventing three more consequences for it; and from a
    /// cockpit at the nose the nozzle is behind the eye, so the plume is normally
    /// off screen anyway rather than visibly wrong.
    #[must_use]
    pub fn draws_own_ship(&self, core: &SimRace) -> bool {
        self.draws_viewed_ship(core)
    }

    /// Whether the craft in `slot` is the viewed seat's own and left out of this view: the
    /// player's in the cockpit or looking back, an extra seat's while it looks back. The
    /// test every per-craft draw that follows the hull makes ([`Self::draws_own_ship`]).
    #[must_use]
    pub fn hides_hull_of(&self, core: &SimRace, slot: usize) -> bool {
        slot == self.viewed_slot(core) && !self.draws_viewed_ship(core)
    }

    fn draws_viewed_ship(&self, core: &SimRace) -> bool {
        // An extra seat's view: its own craft goes while it looks back, and only then (its
        // camera is always a chase rig).
        if let Some(slot) = self.extra_viewpoint() {
            return !self.seat_looking_back(core, slot);
        }
        // The flyby is nobody's cockpit: a player who saved the internal view still sees their
        // own craft on the grid from the circuit's camera ([`super::intro_camera`]).
        self.in_intro() || (self.camera_view.draws_own_ship() && !self.looking_back(core))
    }

    /// How many times the player's picture has jumped to a different shot: each
    /// of their respawns, and the destroy camera taking over and letting go
    /// ([`super::destroy_camera`]), and the spectator camera's take-over and cuts
    /// ([`super::finish_camera`]), and a viewer's seek ([`crate::Race::restore_for_viewing`]),
    /// and each press and release of the look-back button ([`crate::Race::set_look_back`]).
    /// What the temporal upscaler's history reset
    /// watches, so a cut throws the history away the way a respawn does.
    #[must_use]
    pub fn camera_cuts(&self, core: &SimRace) -> u32 {
        let spectator = self
            .finish_camera
            .as_ref()
            .map_or(0, finish_camera::FinishCamera::cuts);
        let intro = self
            .intro
            .as_ref()
            .map_or(0, intro_camera::IntroCamera::cuts);
        let photo = self.photo.as_ref().map_or(0, photo::Photo::cuts);
        core.sim
            .placements_of(0)
            .wrapping_add(self.destroy_camera.cuts)
            .wrapping_add(spectator)
            .wrapping_add(intro)
            .wrapping_add(photo)
            .wrapping_add(self.restores)
            .wrapping_add(self.look_back_cuts[core.player_slot()])
            .wrapping_add(self.demo_follow_cuts())
    }
}

#[cfg(test)]
mod own_craft_box_tests {
    use super::{
        bomb_reach, missile_endings, own_craft_probe_for, plasma_fall, probe_lengths,
        rocket_open_air,
    };
    use oag_core::math::Vec3;
    use oag_physics::{CollisionWorld, Surface, TriangleSoup};
    use oag_tables::weapons::Weapon;
    use oag_weapons::projectile::missile::{Endings, LaidCharge, WallEnding};
    use oag_weapons::projectile::{
        FlightLaws, FloorArms, LaunchScale, MAX_FLIGHT_SECONDS, OwnCraftProbe, PlasmaFall,
        ProbeLengths, Projectile, Projectiles, RocketOpenAir, TriggerRadii,
    };

    /// Each title's measured own-craft box reaches the flight as the rule its executable runs
    /// (`docs/gameplay/projectile-floor.md`, "The other titles").
    #[test]
    fn each_title_flies_its_own_measured_box() {
        let probe = |title: &oag_title::Title| {
            own_craft_probe_for(title.weapons.own_craft_box_hides_track.value)
        };
        assert_eq!(probe(oag_pulse::TITLE), OwnCraftProbe::CraftBox);
        assert_eq!(probe(oag_pure::TITLE), OwnCraftProbe::CraftBoxHolds);
        assert_eq!(probe(oag_2048::TITLE), OwnCraftProbe::NoBox);
        assert_eq!(probe(oag_omega::TITLE), OwnCraftProbe::NoBox);
        assert_eq!(probe(oag_hd::TITLE), OwnCraftProbe::CraftBox);
    }

    /// HD, Omega and 2048 read `6.0` probes and a Rocket that does not fall in open air off
    /// their own executables; Pulse and Pure fly Pulse's
    /// (`docs/ghidra/functions/ps3-hdfury-eu/projectile-floor-arms.md`, "Omega and 2048").
    #[test]
    fn hds_lineage_flies_its_own_probe_lengths_and_open_air_rocket() {
        let laws = |title: &oag_title::Title| {
            (
                probe_lengths(title.weapons.surface_probe_lengths.value),
                rocket_open_air(title.weapons.rocket_open_air.value),
            )
        };
        for title in [oag_pulse::TITLE, oag_pure::TITLE] {
            assert_eq!(
                laws(title),
                (ProbeLengths::PULSE, RocketOpenAir::Falls),
                "{}",
                title.name
            );
        }
        let hd = ProbeLengths {
            rocket: 6.0,
            missile: 6.0,
            plasma: 6.0,
            shuriken: 12.0,
        };
        for title in [oag_hd::TITLE, oag_omega::TITLE, oag_2048::TITLE] {
            assert_eq!(
                laws(title),
                (hd, RocketOpenAir::TurnsAlongNormal),
                "{}",
                title.name
            );
        }
    }

    /// One tick of `kind` under `title`'s probe lengths and open-air arm, level over a floor
    /// `height` below it (or over nothing), and the velocity it leaves with.
    fn velocity_after_one_tick(
        title: &oag_title::Title,
        kind: Weapon,
        height: Option<f32>,
    ) -> Vec3 {
        let mut world = CollisionWorld::new();
        if let Some(height) = height {
            let floor = -height;
            world.push(TriangleSoup::new(
                vec![
                    [-100.0, floor, -100.0],
                    [-100.0, floor, 100.0],
                    [100.0, floor, 100.0],
                    [100.0, floor, -100.0],
                ],
                vec![[0, 1, 2], [0, 2, 3]],
                Vec::new(),
                Surface::Floor,
                0,
            ));
        }
        let mut projectiles = Projectiles::new();
        projectiles.slots[0] = Projectile {
            kind: Some(kind),
            velocity: Vec3::new(0.0, 0.0, -40.0),
            surface: Vec3::Y,
            lifetime: MAX_FLIGHT_SECONDS - 0.1,
            ..Projectile::default()
        };
        let laws = FlightLaws {
            floor_arms: FloorArms::ParallelToFloor,
            probes: probe_lengths(title.weapons.surface_probe_lengths.value),
            rocket_open_air: rocket_open_air(title.weapons.rocket_open_air.value),
            plasma_fall: plasma_fall(title.weapons.plasma_fall.value),
            missile_endings: missile_endings(title.weapons.missile_endings.value),
            bomb_reach: bomb_reach(title.weapons.bomb_reach.value),
        };
        let _ = projectiles.advance(
            1.0 / 60.0,
            &world,
            None,
            &[] as &[oag_gameplay::Ship],
            None,
            None,
            None,
            TriggerRadii::default(),
            "VENOM",
            laws,
            OwnCraftProbe::NoBox,
            LaunchScale::Unscaled,
        );
        projectiles.slots[0].velocity
    }

    /// An Omega or 2048 Rocket over open air does not fall, as HD's does not, and its Missile
    /// and Plasma do not find a floor 8 below, which Pulse's Missile and Plasma (12) do.
    #[test]
    fn omegas_and_2048s_flyers_probe_six_and_their_rocket_holds_in_open_air() {
        for title in [oag_hd::TITLE, oag_omega::TITLE, oag_2048::TITLE] {
            let rocket = velocity_after_one_tick(title, Weapon::Rocket, None);
            assert_eq!(rocket.y, 0.0, "{} rocket {rocket}", title.name);
            for kind in [Weapon::Missile, Weapon::Plasma] {
                let past = velocity_after_one_tick(title, kind, Some(8.0));
                assert!(past.y < -0.5, "{} {kind:?} {past}", title.name);
            }
        }
        let rocket = velocity_after_one_tick(oag_pulse::TITLE, Weapon::Rocket, None);
        assert!(rocket.y < -0.5, "Pulse's rocket falls: {rocket}");
        for kind in [Weapon::Missile, Weapon::Plasma] {
            let found = velocity_after_one_tick(oag_pulse::TITLE, kind, Some(8.0));
            assert!(found.y.abs() < 1e-3, "Pulse {kind:?} {found}");
        }
    }

    /// Pulse's Plasma falls along its carried normal; HD's, Omega's, 2048's and Pure's own
    /// executables pull world Y (`docs/gameplay/projectile-floor.md`, "HD's floor arms").
    #[test]
    fn only_pulses_plasma_falls_along_its_carried_normal() {
        let axis = |title: &oag_title::Title| plasma_fall(title.weapons.plasma_fall.value);
        assert_eq!(axis(oag_pulse::TITLE), PlasmaFall::AlongCarriedNormal);
        for title in [
            oag_pure::TITLE,
            oag_hd::TITLE,
            oag_omega::TITLE,
            oag_2048::TITLE,
        ] {
            assert_eq!(axis(title), PlasmaFall::WorldY, "{}", title.name);
        }
    }

    /// 2048's Missile lives five seconds, glances off four walls, detonates on the fifth with no
    /// blast and the clock's own cue, and ends on a laid charge
    /// (`docs/ghidra/functions/vita-2048-eu-v104/missile-endings.md`).
    #[test]
    fn a_2048_missile_runs_its_own_endings() {
        assert_eq!(
            missile_endings(oag_2048::TITLE.weapons.missile_endings.value),
            Endings {
                life_seconds: 5.0,
                glances: 4,
                wall: WallEnding::ClockCue,
                laid_charge: LaidCharge::Ends,
            }
        );
    }

    /// Pulse's and Pure's Missiles live three seconds and glance off four walls; Pulse's ends on a
    /// laid charge and Pure's sets it off and flies on (same page, "Pure").
    #[test]
    fn pulses_and_pures_missiles_run_their_own_endings() {
        for (title, laid_charge) in [
            (oag_pulse::TITLE, LaidCharge::Ends),
            (oag_pure::TITLE, LaidCharge::FliesOn),
        ] {
            assert_eq!(
                missile_endings(title.weapons.missile_endings.value),
                Endings {
                    life_seconds: 3.0,
                    glances: 4,
                    wall: WallEnding::GlanceCue,
                    laid_charge,
                },
                "{}",
                title.name
            );
        }
        assert_eq!(
            missile_endings(oag_title::weapons::MissileEndings::PULSE),
            Endings::PULSE
        );
    }

    /// HD's and Omega's Missiles end as 2048's do, but HD's last wall plays the glance's cue
    /// (same page, "Pulse, HD and Omega").
    #[test]
    fn hds_and_omegas_missiles_run_their_own_endings() {
        for (title, wall) in [
            (oag_hd::TITLE, WallEnding::GlanceCue),
            (oag_omega::TITLE, WallEnding::ClockCue),
        ] {
            assert_eq!(
                missile_endings(title.weapons.missile_endings.value),
                Endings {
                    life_seconds: 5.0,
                    glances: 4,
                    wall,
                    laid_charge: LaidCharge::Ends,
                },
                "{}",
                title.name
            );
        }
    }
}

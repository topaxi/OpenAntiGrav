//! The race's own camera, with no renderer: which view flies, the chase spring, the look back, the
//! cockpit, the impact shake and the field of view. The desktop's [`crate::RaceView`] holds one and
//! adds what only it draws (split seats, the between-tick blend, photo mode, the transit seats);
//! a console port's race holds one by itself ([`crate::Race::camera`]).

use oag_core::Rng;
use oag_core::math::{Mat4, Vec3};
use oag_display::display::{BoostFovKick, CameraView, ChaseCamera, Fov};
use oag_mesh::camera::backward::{self, BackwardParams};
use oag_mesh::camera::chase::Chase;
use oag_mesh::camera::internal::{self, InternalParams};
use oag_mesh::camera::shake::Shake;
#[cfg(feature = "view")]
use oag_mesh::camera::shake::Side;
use oag_physics::cage::Containment as _;
use oag_race::chase_rig::{ChaseParams, Target};

#[cfg(feature = "view")]
use crate::wall_sparks::Struck;
use crate::{FOV_GUARD_DEG, SHAKE_SEED};
use crate::{Race, SimRace};

/// The three rigs a title's `handlingstats.xml` authors and the look-back rig beside them.
#[derive(Debug, Clone, Copy)]
pub struct Rigs {
    /// `<ExternalCameraFar>`.
    pub far: ChaseParams,
    /// `<ExternalCameraClose>`.
    pub close: ChaseParams,
    /// `<InternalCamera>`, the cockpit.
    pub internal: InternalParams,
    /// `<BackwardCamera>`, the look back.
    pub backward: BackwardParams,
}

/// What a race with no view loads for its camera and flaps.
#[cfg(not(feature = "view"))]
#[derive(Debug, Clone, Copy)]
pub struct CameraSetup {
    /// The rigs the camera flies.
    pub rigs: Rigs,
    /// `<AirbrakeGraphics>`, the player's team's, which the whole field flies.
    pub airbrakes: oag_gameplay::AirbrakeGraphics,
}

#[cfg(not(feature = "view"))]
impl CameraSetup {
    /// Every number zero, for a race built by hand that draws nothing: a camera invented to
    /// look reasonable is what `CLAUDE.md` refuses.
    #[must_use]
    pub fn zeroed() -> Self {
        let rig = crate::options::ZERO_CHASE;
        Self {
            rigs: Rigs {
                far: rig,
                close: rig,
                internal: InternalParams {
                    fov: 0.0,
                    headtilt: None,
                    height: 0.0,
                    length: 0.0,
                    pitch: 0.0,
                    up_through_transpose: false,
                    aim_bob: false,
                },
                backward: BackwardParams {
                    fov: 0.0,
                    length: 0.0,
                    pitch: 0.0,
                    rise: 0.0,
                    speed_widen: true,
                    hides_hull_fx: false,
                    hides_absorb: false,
                },
            },
            airbrakes: oag_gameplay::AirbrakeGraphics {
                amount: 0.0,
                up_speed: 0.0,
                down_speed: 0.0,
            },
        }
    }
}

/// How far a Quake carries the eyes this tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lifts {
    /// The wave under the followed craft, which the chase eye and aim ride.
    pub ride: Vec3,
    /// The look-back eye's lift.
    pub back: Vec3,
    /// The cockpit eye's rise.
    pub cockpit: f32,
}

/// What [`RaceCamera::view`] reads of the craft it follows.
#[derive(Debug, Clone, Copy)]
pub struct Followed {
    /// Where the craft is drawn and which way it faces.
    pub target: Target,
    /// `ShipState::roll_phase`, the barrel roll the rigid views turn with.
    pub roll_phase: f32,
    /// `ShipState::steer_lean`, the look back's tilt.
    pub steer_lean: f32,
    /// `ShipState::camera_lean`, the cockpit's lean.
    pub camera_lean: f32,
}

/// How far the collision cage moved a craft in one tick, for the camera posed before it.
#[derive(Debug, Clone, Copy, Default)]
struct CagePush {
    by: Vec3,
    /// The tick it belongs to: no other tick's camera uses it.
    tick: u64,
    /// The craft's placements when it was pushed: one put back on the track since has not been.
    placements: u32,
}

/// The state of the camera that follows the player, stepped on the fixed tick.
///
/// Render-only: no field of it enters [`crate::Race::state_hash`].
#[derive(Debug, Clone)]
pub struct RaceCamera {
    pub(crate) view: CameraView,
    pub(crate) chase: Chase,
    /// The block the chase spring flies, [`Rigs::far`] or [`Rigs::close`] by [`Self::view`].
    pub(crate) params: ChaseParams,
    pub(crate) rigs: Rigs,
    /// `[graphics] chase_camera`: whose far rig flies, and which way the cockpit rolls.
    pub(crate) chase_camera: ChaseCamera,
    /// The followed craft's moves along the circuit as of the last step: a change seats the
    /// camera behind the craft where it came out.
    pub(crate) jumps: u32,
    /// Whether each seat, by slot, holds the look-back button this frame.
    pub(crate) look_back: [bool; oag_gameplay::MAX_SHIPS],
    /// Each press and release of [`Self::look_back`], by slot: a cut.
    pub(crate) look_back_cuts: [u32; oag_gameplay::MAX_SHIPS],
    /// The impact shake of the player's own camera; a split seat keeps its own.
    pub(crate) shake: Shake,
    /// The shake's phase draw, not `world.rng`: a camera changes no race.
    #[cfg_attr(not(feature = "view"), allow(dead_code))]
    pub(crate) shake_rng: Rng,
    /// The boost's field-of-view kick, `0..=1`.
    pub(crate) boost_kick: f32,
    /// How strong the kick is, `[graphics] boost_fov_kick`.
    pub(crate) boost_fov_kick: BoostFovKick,
    /// This tick's cage pushes, by slot.
    pushes: [CagePush; oag_gameplay::MAX_SHIPS],
    bob: FollowedBob,
}

/// The cockpit's [`internal::AimBob`] and the craft and tick it was last stepped for.
#[derive(Debug, Clone, Copy, Default)]
struct FollowedBob {
    bob: internal::AimBob,
    slot: usize,
    tick: u64,
    placements: u32,
}

/// The most ticks a bob is stepped over at once, a second: it has died away by then.
const BOB_OUTLIVES: u64 = 60;

impl FollowedBob {
    /// `slot`'s craft, up to the tick it is at. A craft put back on the track, another craft and a
    /// race put back to an earlier tick start at rest: none of them was pushed there. A network
    /// client behind the server skips ticks (`docs/networking/README.md`), and those are stepped
    /// over: a bob at rest in the middle of a turn jerks the picture.
    fn advance(&mut self, core: &SimRace, slot: usize, target: Target) {
        let (tick, placements) = (core.sim.world.tick, core.sim.placements_of(slot));
        let same = self.slot == slot && self.placements == placements;
        if same && self.tick == tick {
            return;
        }
        let velocity = core.sim.world.ships[slot].physics.body.linear_velocity;
        let ticks = tick.checked_sub(self.tick);
        if let Some(ticks) = ticks.filter(|ticks| same && *ticks <= BOB_OUTLIVES) {
            self.bob.advance_over(ticks, target, velocity, core.sim.dt);
        } else {
            self.bob = internal::AimBob::at(velocity);
        }
        (self.slot, self.tick, self.placements) = (slot, tick, placements);
    }
}

impl RaceCamera {
    /// The camera a race starts with: the default view, snapped behind `target`.
    #[must_use]
    pub fn new(rigs: Rigs, target: Target) -> Self {
        let view = CameraView::default();
        let params = block_for(view, rigs);
        Self {
            view,
            chase: Chase::snapped(target, &params),
            params,
            rigs,
            chase_camera: ChaseCamera::default(),
            jumps: 0,
            look_back: [false; oag_gameplay::MAX_SHIPS],
            look_back_cuts: [0; oag_gameplay::MAX_SHIPS],
            shake: Shake::new(),
            shake_rng: Rng::new(SHAKE_SEED),
            boost_kick: 0.0,
            boost_fov_kick: BoostFovKick::default(),
            pushes: [CagePush::default(); oag_gameplay::MAX_SHIPS],
            bob: FollowedBob::default(),
        }
    }

    /// The view in force.
    #[must_use]
    pub fn picked(&self) -> CameraView {
        self.view
    }

    /// The far chase rig in force.
    #[must_use]
    pub fn chase_camera(&self) -> ChaseCamera {
        self.chase_camera
    }

    /// Flies the far views on `camera`'s rig, already passed through
    /// [`ChaseCamera::flown`](oag_display::display::ChaseCamera::flown).
    pub fn set_chase_camera(&mut self, camera: ChaseCamera) {
        if camera != self.chase_camera {
            self.chase.release_pull();
        }
        self.chase_camera = camera;
    }

    /// Takes a view and snaps the chase eye to it: the two external views share one eye and
    /// their anchors are metres apart, so springing across would sweep it through the world.
    /// Returns whether it changed.
    pub fn set_view(&mut self, view: CameraView, target: Target) -> bool {
        if view == self.view {
            return false;
        }
        let out_of_the_cockpit = self.view == CameraView::Internal;
        self.view = view;
        self.params = block_for(view, self.rigs);
        self.snap(target);
        // The original leaves its distance close behind the cockpit and eases out from it.
        if let Some(lift) = self.original_lift().filter(|_| out_of_the_cockpit) {
            self.chase.open_from_cockpit(lift);
        }
        true
    }

    /// The lift the view's eye is flown with where the original's pull-in runs: an external
    /// view under [`ChaseCamera::Original`] (`camera.md`, "The pull-in").
    fn original_lift(&self) -> Option<ChaseCamera> {
        (self.chase_camera == ChaseCamera::Original && self.view != CameraView::Internal)
            .then(|| self.chase_camera.for_view(self.view))
    }

    /// Seats the chase eye behind `target`, as a race start and a respawn do.
    pub fn snap(&mut self, target: Target) {
        self.chase = Chase::snapped(target, &self.params);
    }

    /// One tick of the spring behind `slot`'s craft at `target`. A change of the craft's count of
    /// moves along the circuit seats the camera where the craft came out.
    pub(crate) fn advance(&mut self, core: &SimRace, slot: usize, target: Target, dt: f32) {
        let pushed = self.take_push(core, slot);
        self.bob.advance(core, slot, target);
        let jumps = core.sim.jumps[slot];
        if std::mem::replace(&mut self.jumps, jumps) == jumps {
            let lift = self.original_lift();
            step_chase(
                &mut self.chase,
                target,
                pushed,
                &self.params,
                lift,
                core,
                dt,
            );
        } else {
            self.snap(target);
        }
    }

    /// What the cage moved `slot`'s craft by this tick; zero once read, and for a craft put
    /// back on the track since.
    pub(crate) fn take_push(&mut self, core: &SimRace, slot: usize) -> Vec3 {
        let push = &mut self.pushes[slot];
        let current =
            push.tick == core.sim.world.tick && push.placements == core.sim.placements_of(slot);
        push.tick = u64::MAX;
        if current { push.by } else { Vec3::ZERO }
    }

    /// The last push noted for `slot`, read or not.
    #[cfg(test)]
    pub(crate) fn noted_push(&self, slot: usize) -> Vec3 {
        self.pushes[slot].by
    }

    #[cfg(test)]
    pub(crate) fn bob_offset(&self) -> Vec3 {
        self.bob.bob.offset()
    }

    #[cfg(test)]
    pub(crate) fn forget_bob(&mut self) {
        self.bob = FollowedBob::default();
    }

    /// Holds or releases `slot`'s look back.
    pub fn set_look_back(&mut self, slot: usize, held: bool) {
        let (Some(flag), Some(cuts)) = (
            self.look_back.get_mut(slot),
            self.look_back_cuts.get_mut(slot),
        ) else {
            return;
        };
        if *flag != held {
            *flag = held;
            *cuts = cuts.wrapping_add(1);
        }
    }

    /// The view matrix before the shake: the look back where it is live, else the cockpit or the
    /// chase rig in force.
    #[must_use]
    pub fn view(&self, followed: Followed, looking_back: bool, lifts: Lifts) -> Mat4 {
        let target = followed.target;
        if looking_back {
            // Rigid and snapped, as the original swaps the published tripod: see
            // `oag_mesh::camera::backward`. The chase eye keeps advancing while held, so letting
            // go snaps back to a live chase view.
            return backward::view(
                target,
                &self.rigs.backward,
                followed.roll_phase,
                followed.steer_lean,
                lifts.back,
            );
        }
        if self.view == CameraView::Internal {
            // Rigid, so there is no per-tick state to advance and nothing to snap: the cockpit is
            // bolted to the hull. The roll phase rides along so the cockpit view rolls with the
            // manoeuvre too, see `oag_mesh::camera::internal::view`.
            let rig = self.rigs.internal;
            // The original's cockpit rolls against the hull (`camera.md`, "The tilt is applied
            // twice"); ours turns with it.
            let roll_phase = match self.chase_camera {
                ChaseCamera::Original => -followed.roll_phase,
                ChaseCamera::OpenAntiGrav => followed.roll_phase,
            };
            return internal::view(
                target,
                &rig,
                roll_phase,
                followed.camera_lean,
                lifts.cockpit,
                if rig.aim_bob {
                    self.bob.bob.offset()
                } else {
                    Vec3::ZERO
                },
            );
        }
        ridden_view(
            self.chase
                .view_with(target, &self.params, self.chase_camera.for_view(self.view)),
            lifts.ride,
        )
    }

    /// `base` turned by the impact shake, about the camera's own up and forward with the eye
    /// fixed: see `oag_mesh::camera::shake::Shake::apply`.
    #[must_use]
    pub fn shaken(&self, base: Mat4) -> Mat4 {
        self.shake.apply(base)
    }

    #[cfg(feature = "view")]
    /// Arms the shake with a wall or craft hit's struck contact.
    pub(crate) fn arm_struck(&mut self, struck: Struck) {
        arm_struck(&mut self.shake, &mut self.shake_rng, struck);
    }

    /// Whose field of view the view in force authors, radians unfitted: degrees.
    #[must_use]
    pub fn view_fov_deg(&self, looking_back: bool) -> f32 {
        if looking_back {
            self.rigs.backward.fov
        } else if self.view == CameraView::Internal {
            self.rigs.internal.fov
        } else {
            self.params.fov
        }
    }

    /// The vertical field of view in radians of `fov`, every term composed in its order.
    #[must_use]
    pub fn vertical_fov(&self, fov: &FovTerms) -> f32 {
        // Each view authors its own fov, in the same unit at the same aspect, so the live one is
        // whichever perspective is being rendered.
        let authored_fov = fov
            .authored_deg
            .unwrap_or_else(|| self.view_fov_deg(fov.looking_back));
        // The destroy camera zooms to frame the wreck, with no speed widen: `FUN_08880c04`
        // writes `g_camera_fov_degrees` from its own field. Otherwise the original's speed
        // widen is added in degrees before anything else, where `Ship_UpdateCameraRigs` adds it.
        let widened_deg = match fov.destroyed_deg {
            Some(deg) => deg.clamp(FOV_GUARD_DEG.0, FOV_GUARD_DEG.1),
            None if fov.looking_back && !self.rigs.backward.speed_widen => authored_fov,
            None => crate::speed_widened_fov_deg(authored_fov, fov.forward_speed),
        };
        let authored = fov.setting.apply(widened_deg.to_radians());
        finish_vertical_fov(
            authored,
            fov.offset_deg,
            fov.boost_kick.unwrap_or(self.boost_kick),
            self.boost_fov_kick.gain(),
            fov.aspect,
        )
    }

    /// One tick of the boost kick, `boosting` while a pad's own timer runs and the picture is a
    /// craft camera's.
    pub fn step_boost_kick(&mut self, boosting: bool, dt: f32) {
        if self.boost_fov_kick != BoostFovKick::OFF {
            self.boost_kick = crate::step_boost_kick(self.boost_kick, boosting, dt);
        }
    }

    /// Sets the kick's strength; off closes it.
    pub fn set_boost_fov_kick(&mut self, kick: BoostFovKick) {
        self.boost_fov_kick = kick;
        if kick == BoostFovKick::OFF {
            self.boost_kick = 0.0;
        }
    }
}

/// One tick of a chase eye: ours, or with `original_lift` the original's, lifted so, with its
/// pull-in off the track's cage.
pub(crate) fn step_chase(
    chase: &mut Chase,
    target: Target,
    pushed: Vec3,
    params: &ChaseParams,
    original_lift: Option<ChaseCamera>,
    core: &SimRace,
    dt: f32,
) {
    match original_lift {
        None => chase.advance(target, params, dt),
        Some(lift) => chase.advance_original(target, pushed, params, dt, lift, |sweep| {
            core.sim.spline.cage()?.outside(sweep.to)
        }),
    }
}

/// The external block the chase spring flies under `view`. The cockpit reads none, but leaving
/// the far block in place under it is what the other two views hand back to.
fn block_for(view: CameraView, rigs: Rigs) -> ChaseParams {
    match view {
        CameraView::Close => rigs.close,
        CameraView::Internal | CameraView::Far => rigs.far,
    }
}

/// What [`RaceCamera::vertical_fov`] composes besides its own rig.
#[derive(Debug, Clone, Copy)]
pub struct FovTerms {
    /// Whether the look back has the picture.
    pub looking_back: bool,
    /// An authored field imposed in place of the view's own, degrees.
    pub authored_deg: Option<f32>,
    /// The destroy camera's field, degrees, while it has the picture.
    pub destroyed_deg: Option<f32>,
    /// The followed craft's speed along its nose.
    pub forward_speed: f32,
    /// A module's `fov-offset`, degrees.
    pub offset_deg: f32,
    /// The boost kick's level where the caller blends it; else the camera's own.
    pub boost_kick: Option<f32>,
    /// The player's field-of-view setting.
    pub setting: Fov,
    /// The window's aspect ratio.
    pub aspect: f32,
}

/// The last two steps of every view's vertical field of view: the boost kick, then the fit to
/// the window's aspect. `authored` has already passed the player's setting.
///
/// The kick is composed *after* the setting, so a player who has widened the field gets the
/// same proportional kick rather than a fixed number of degrees. The zero case returns the
/// input untouched rather than through `atan(tan(x))`, for the reason `Fov::apply` gives:
/// every capture taken before this effect existed has to stay bit-identical.
pub(crate) fn finish_vertical_fov(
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
    oag_mesh::camera::fit_vertical_fov(kicked, crate::AUTHORED_ASPECT, aspect)
}

/// `view` with the eye and its aim both moved by `ride`.
pub(crate) fn ridden_view(view: Mat4, ride: Vec3) -> Mat4 {
    if ride == Vec3::ZERO {
        view
    } else {
        view * Mat4::from_translation(-ride)
    }
}

#[cfg(feature = "view")]
/// Arms `shake` with a struck contact: `mode = 3` (ahead) against `mode = 1` (elsewhere) is a dot
/// product of the contact point with the craft's forward
/// (`docs/ghidra/functions/ps2-pulse-eu/collision-shake.md`).
pub(crate) fn arm_struck(shake: &mut Shake, rng: &mut Rng, struck: Struck) {
    let side = if struck.ahead {
        Side::Ahead
    } else {
        Side::Elsewhere
    };
    shake.arm(struck.severity, side, rng);
}

/// The camera a race's picture is taken through, shake included.
#[derive(Debug, Clone, Copy)]
pub struct Picture {
    /// The view matrix.
    pub view: Mat4,
    /// The vertical field of view in radians, fitted to the window.
    pub fov: f32,
    /// Where the eye is.
    pub eye: Vec3,
}

/// What every build asks of the race's own camera.
impl Race {
    /// Keeps how far the collision cage moved `slot`'s craft in the tick being stepped, unless
    /// the tick is not drawn ([`Self::tick_sim_only`]): no camera would read it.
    pub(crate) fn note_cage_push(&mut self, slot: usize, by: Vec3) {
        if self.quiet {
            return;
        }
        let push = CagePush {
            by,
            // The camera reads it once the tick is counted.
            tick: self.core.sim.world.tick + 1,
            placements: self.core.sim.placements_of(slot),
        };
        #[cfg(feature = "view")]
        let camera = &mut self.view.rig;
        #[cfg(not(feature = "view"))]
        let camera = &mut self.camera;
        camera.pushes[slot] = push;
    }

    fn rig(&self) -> &RaceCamera {
        #[cfg(feature = "view")]
        {
            &self.view.rig
        }
        #[cfg(not(feature = "view"))]
        {
            &self.camera
        }
    }

    /// Whether the picture is the look back: held, and not yet over the line.
    #[must_use]
    pub fn looking_back(&self) -> bool {
        let slot = self.core.player_slot();
        self.rig().look_back[slot] && !self.core.sim.world.race[slot].finished
    }

    /// Whether the player's own hull is drawn.
    #[must_use]
    pub fn draws_own_ship(&self) -> bool {
        !self.looking_back() && self.rig().picked().draws_own_ship()
    }

    /// The camera this tick leaves, on a window `aspect` wide, the player's field of view
    /// setting `fov`.
    #[must_use]
    #[inline(never)]
    pub fn camera_picture(&self, fov: Fov, aspect: f32) -> Picture {
        let ship = &self.core.ship().physics;
        let looking_back = self.looking_back();
        let followed = Followed {
            target: crate::camera::target_of(self.core.ship()),
            roll_phase: ship.roll_phase,
            steer_lean: ship.steer_lean,
            camera_lean: ship.camera_lean,
        };
        let view = self
            .rig()
            .shaken(self.rig().view(followed, looking_back, Lifts::default()));
        let fov = self.rig().vertical_fov(&FovTerms {
            looking_back,
            authored_deg: None,
            destroyed_deg: None,
            forward_speed: ship.body.forward().dot(ship.body.linear_velocity),
            offset_deg: 0.0,
            boost_kick: None,
            setting: fov,
            aspect,
        });
        Picture {
            view,
            fov,
            eye: view.inverse().w_axis.truncate(),
        }
    }
}

/// The camera of a race with no view: what a port draws by.
#[cfg(not(feature = "view"))]
mod port {
    use crate::Race;
    use oag_display::display::{BoostFovKick, CameraView, ChaseCamera};

    impl Race {
        /// The view in force.
        #[must_use]
        pub fn camera_view(&self) -> CameraView {
            self.camera.picked()
        }

        /// Takes a view, snapped, as the desktop's `set_camera_view`.
        pub fn set_camera_view(&mut self, view: CameraView) {
            let target = crate::camera::target_of(self.core.ship());
            self.camera.set_view(view, target);
        }

        /// The far chase rig in force.
        #[must_use]
        pub fn chase_camera(&self) -> ChaseCamera {
            self.camera.chase_camera()
        }

        /// As the desktop's `set_chase_camera`.
        pub fn set_chase_camera(&mut self, camera: ChaseCamera) {
            self.camera.set_chase_camera(camera);
        }

        /// As the desktop's `set_boost_fov_kick`.
        pub fn set_boost_fov_kick(&mut self, kick: BoostFovKick) {
            self.camera.set_boost_fov_kick(kick);
        }

        /// Holds or releases the player's look back.
        pub fn set_look_back(&mut self, held: bool) {
            self.camera.set_look_back(self.core.player_slot(), held);
        }

        /// One tick of the camera and the flaps, after the step.
        #[inline(never)]
        pub(crate) fn advance_port_camera(&mut self) {
            let slot = self.core.player_slot();
            let target = crate::camera::target_of(self.core.ship());
            self.camera
                .advance(&self.core, slot, target, self.core.sim.dt);
            let boosting = self.core.ship().physics.pad_timer > 0.0;
            self.camera.step_boost_kick(boosting, self.core.sim.dt);
            self.fx.advance_flaps(&self.core);
        }

        /// How far `slot`'s flaps have swung, left then right, on `0..=100`.
        #[must_use]
        pub fn flap_levels(&self, slot: usize) -> [f32; 2] {
            self.fx.flaps[slot]
        }

        /// The flap deflection at full airbrake, radians.
        #[must_use]
        pub fn flap_amount(&self) -> f32 {
            self.fx.airbrakes.amount
        }
    }
}

//! The LeachBeam's effects and ribbon, as a race with and without the `view` plays them: the
//! charge on every craft that holds one, the energy effect riding the ribbon and the ribbon's
//! own geometry (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`).

use oag_core::Rng;
use oag_core::math::Vec3;
use oag_fx::psys::{self, Playing};
use oag_gameplay::MAX_SHIPS;
use oag_mesh::mesh::GpuVertex;
use oag_title::Trigger;
use oag_weapons::projectile::leach_beam::{DISCONNECT_LINGER_SECONDS, Kind, POOL_SIZE};

use crate::handles::EffectHandles;
use crate::leach_pulses::LeachPulse;
use crate::{LEACH_BEAM_SEED, SimRace};

/// What a race keeps for its LeachBeams' picture.
#[derive(Debug, Clone)]
pub(crate) struct Leeches {
    /// Each grid slot's charge effect.
    pub(crate) charge: [Option<Playing>; MAX_SHIPS],
    /// Each beam's energy effect, by pool entry.
    pub(crate) energy: [Option<Playing>; POOL_SIZE],
    pub(crate) ribbons: [Option<oag_fx::beam::Ribbon>; POOL_SIZE],
    /// The ribbon's own amplitude draws, not `world.rng`.
    rng: Rng,
}

impl Default for Leeches {
    fn default() -> Self {
        Self {
            charge: [None; MAX_SHIPS],
            energy: [None; POOL_SIZE],
            ribbons: std::array::from_fn(|_| None),
            rng: Rng::new(LEACH_BEAM_SEED),
        }
    }
}

impl Leeches {
    /// Keeps [`Trigger::LeachbeamCharging`] on every craft that is holding a LeachBeam.
    ///
    /// The beam's other effect, [`Trigger::LeachbeamEnergy`], rides the ribbon rather than a
    /// craft, so it is driven by [`Self::advance_beam`].
    pub(crate) fn advance_charge(
        &mut self,
        core: &SimRace,
        stage: &mut psys::Stage,
        handles: &EffectHandles,
    ) {
        let effect = handles.get(Trigger::LeachbeamCharging).cloned();
        for slot in 0..MAX_SHIPS {
            // The charge: up exactly while the craft holds a LeachBeam and is in state 1,
            // which is the whole of `FUN_0883f540`'s own gate, run for every craft.
            let ship = &core.sim.world.ships[slot];
            let holding =
                ship.pickup.weapon == Some(oag_tables::weapons::Weapon::LeachBeam) && ship.active;
            let holder = ship.physics.body.position;
            match (holding.then_some(&effect), self.charge[slot]) {
                (Some(Some(effect)), None) => {
                    self.charge[slot] = stage.attach(effect, holder, 1.0);
                }
                (Some(Some(_)), Some(playing)) => stage.follow(playing, holder),
                // Not holding one any more (or the file never loaded): tear the instance
                // down, the same way the original despawns it the moment its own two-part
                // gate stops holding.
                (None, Some(playing)) | (Some(None), Some(playing)) => {
                    stage.detach(playing);
                    self.charge[slot] = None;
                }
                (None, None) | (Some(None), None) => {}
            }
        }
    }

    /// One tick of `LeachBeam_Advance`'s presentation half for the beam in pool entry `at`, for
    /// as long as a *locked* beam exists, through its disconnect linger too, which the original
    /// also advances (measured: the ribbon's cursor steps and the firing craft's pulse
    /// strength is written on every frame of the linger). An
    /// [`Kind::Unlocked`] beam draws nothing. Returns whether the entry holds one.
    ///
    /// Advances the ribbon (see [`oag_fx::beam`]) and keeps [`Trigger::LeachbeamEnergy`] on it:
    /// **re-spawned every time the ribbon's cursor wraps** - the pulse block that also plays
    /// `LEACHENERGY` - one segment short of the target, then walked back toward the shooter one
    /// chain point a tick, which is where `LeachBeam_Advance` writes the effect's own matrix.
    /// The previous instance is **killed** at each re-spawn and when the beam retires: the
    /// original hands its handle to `Psys_ReleaseHandle` (`0x088f3298`) with `now == 0` at both
    /// (`LeachBeam_Advance`, and `FUN_08872e64`, the teardown `LeachBeam_UpdatePool` calls on
    /// retire), which sets the dead bit, and the manager frees the instance and its live
    /// particles on its next tick (see `particle-system.md`).
    pub(crate) fn advance_beam(
        &mut self,
        core: &SimRace,
        stage: &mut psys::Stage,
        handles: &EffectHandles,
        pulse: Option<LeachPulse>,
        at: usize,
    ) -> bool {
        let (Some(beam), Some(pulse)) = (core.sim.world.leach_beams[at], pulse) else {
            self.ribbons[at] = None;
            if let Some(playing) = self.energy[at].take() {
                stage.kill(playing);
            }
            return false;
        };
        let owner = core.sim.world.ships[beam.owner as usize]
            .physics
            .body
            .position;
        let target = core.sim.world.ships[beam.target as usize]
            .physics
            .body
            .position;
        let rng = &mut self.rng;
        let ribbon = self.ribbons[at].get_or_insert_with(|| oag_fx::beam::Ribbon::new(rng));
        ribbon.follow(
            pulse.chain,
            core.sim.dt,
            (target - owner).length(),
            beam.range,
            rng,
        );
        let LeachPulse { pulsed, point, .. } = pulse;

        let effect = handles.get(Trigger::LeachbeamEnergy).cloned();
        match (effect, self.energy[at], point) {
            (Some(effect), playing, Some(point)) if pulsed || playing.is_none() => {
                if let Some(playing) = playing {
                    stage.kill(playing);
                }
                self.energy[at] = stage.attach(&effect, point, 1.0);
            }
            (_, Some(playing), Some(point)) => stage.follow(playing, point),
            _ => {}
        }
        true
    }

    /// The ribbons' geometry for one picture, one triangle strip, or empty when there is no
    /// locked beam to draw (see [`oag_fx::beam::build`]).
    ///
    /// `camera_right`/`camera_up` are the view's own world-space axes, which the two strips are
    /// widened along. A link's coverage is `1.0` while connected, and while disconnected a
    /// linear fade to `0.0` over [`DISCONNECT_LINGER_SECONDS`], `LeachBeam_BuildStrip`'s own
    /// recovered alpha write.
    pub(crate) fn ribbon_vertices(
        &self,
        core: &SimRace,
        camera_right: Vec3,
        camera_up: Vec3,
    ) -> Vec<GpuVertex> {
        let mut out: Vec<GpuVertex> = Vec::new();
        for at in 0..POOL_SIZE {
            let one = self.ribbon_vertices_at(core, at, camera_right, camera_up);
            // One triangle strip for the whole pool: a degenerate pair (the last vertex so
            // far, then the next ribbon's first) bridges two ribbons, as
            // `oag_fx::beam::build` bridges its own two strips. Each ribbon is an even count,
            // so the strip's winding parity survives.
            if let (Some(&last), Some(&first)) = (out.last(), one.first()) {
                out.extend([last, first]);
            }
            out.extend(one);
        }
        out
    }

    /// One pool entry's ribbon, empty when it holds no locked beam.
    fn ribbon_vertices_at(
        &self,
        core: &SimRace,
        at: usize,
        camera_right: Vec3,
        camera_up: Vec3,
    ) -> Vec<GpuVertex> {
        let (Some(beam), Some(ribbon)) = (core.sim.world.leach_beams[at], &self.ribbons[at]) else {
            return Vec::new();
        };
        if beam.kind != Kind::Locked {
            return Vec::new();
        }
        let alpha = match beam.disconnected_at {
            None => 1.0,
            Some(disconnected_at) => {
                (1.0 - (beam.age - disconnected_at) / DISCONNECT_LINGER_SECONDS).clamp(0.0, 1.0)
            }
        };
        let shooter = &core.sim.world.ships[beam.owner as usize];
        // The shooter's node basis: the drawn hull's own rotation, the body's orientation with
        // its visual roll - `hull_pose::model_matrix_of` without the model-space yaw and scale.
        let rotation = crate::hull_pose::display_orientation(shooter);
        let frame = oag_fx::beam::Frame {
            owner: shooter.physics.body.position,
            target: core.sim.world.ships[beam.target as usize]
                .physics
                .body
                .position,
            owner_right: rotation * Vec3::X,
            owner_up: rotation * Vec3::Y,
            camera_right,
            camera_up,
            range: beam.range,
            alpha,
        };
        let spline = &core.sim.spline;
        oag_fx::beam::build(ribbon, &frame, &|p| spline.tube_frame(p))
    }
}

//! The Quake wave's riding effect: [`crate::RaceView::advance_quake_visual`].
//!
//! Split out of `visuals.rs` under the 1,000-line rule; a move.

use super::*;
use crate::quake_road::{nearest_flash, wave_sections};
#[cfg(feature = "view")]
use crate::weapon_fx::quake::{release_front, ride_front};

/// How far from the wave's midpoint the road still lifts, in world units:
/// `quakePointA.w`, read live off Wipeout HD's `StaticQuake` registers at two
/// moments of one wave and `60.0` both times (so it does not grow with the
/// wave's age the way the Pulse ripple's half-width does). **Measured, one
/// boot**, `scripts/hd-quake-uniforms.py`.
pub(crate) const SURFACE_RADIUS: f32 = 60.0;

/// One frame of the road's lift, in the registers `mesh.wesl`'s `quake_lifted`
/// reads: `left` and `right` the two track-edge points at the wave, `up` the
/// track's up there, and `age` the wave's.
///
/// The amplitude is the Pulse ripple's own - `+0x380`, read live every 10 ms
/// off a fired HD Quake, is `oag_render::ripple::amplitude` of the wave's age
/// to within 0.005 (12 units at 0.3 s, none at 5 s).
fn surface_wave(
    left: Vec3,
    right: Vec3,
    up: Vec3,
    age: f32,
) -> oag_mesh_render::mesh_render::QuakeWave {
    let across = right - left;
    let point = |p: Vec3, w: f32| [p.x, p.y, p.z, w];
    oag_mesh_render::mesh_render::QuakeWave {
        point_b: point(right, oag_weapons::projectile::quake::amplitude(age)),
        point_a: point(left, SURFACE_RADIUS),
        offset: point(across, across.length()),
        up: point(up, 0.0),
    }
}

/// QUAKE LIFTS SHIPS (`Options::quake_fx`): HD's rise of every craft off the wave,
/// kept by the view alone. The simulation's `quake_lift` still runs the title's own law
/// and gates its hit; this is only what the cameras and hulls are drawn at.
#[cfg(feature = "view")]
#[derive(Debug, Clone, Default)]
pub(crate) struct QuakeFx {
    lift: [f32; MAX_SHIPS],
}

#[cfg(feature = "view")]
impl QuakeFx {
    /// One tick over the wave as the simulation's tick left it, under HD's law
    /// (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "The lift's law"), every
    /// craft the shooter included.
    fn advance(&mut self, core: &SimRace) {
        let wave = core.sim.world.quake;
        let road = wave.as_ref().map(|wave| core.sim.quake_road(wave));
        let count = usize::from(core.sim.world.ship_count);
        for (slot, (lift, ship)) in self
            .lift
            .iter_mut()
            .zip(&core.sim.world.ships)
            .take(count)
            .enumerate()
        {
            let raw = match (wave, &road) {
                (Some(wave), Some(road)) if ship.active => {
                    wave.raw_rise_in(&road.lanes, road.on[slot], ship.physics.body.position)
                }
                _ => 0.0,
            };
            let cap = wave.map_or(0.0, |w| oag_weapons::projectile::quake::amplitude(w.age));
            *lift = oag_weapons::projectile::quake::rise_lift(*lift, raw, cap, core.sim.dt);
        }
    }
}

/// `view` with the eye and its aim both moved by `ride`.
#[cfg(feature = "view")]
pub(crate) fn ridden_view(view: Mat4, ride: Vec3) -> Mat4 {
    if ride == Vec3::ZERO {
        view
    } else {
        view * Mat4::from_translation(-ride)
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Moves QUAKE LIFTS SHIPS's drawn lift one tick, when the race has it. Run on every tick,
    /// drawn or not, so a catch-up does not leave it behind.
    pub(crate) fn advance_quake_fx(&mut self, core: &SimRace) {
        if let Some(modern) = &mut self.quake_fx {
            modern.advance(core);
        }
    }

    /// How far a Quake carries `slot`'s drawn hull, and the cameras that follow it, up the
    /// craft's own up axis. The simulated body does not move
    /// (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "The lift's law").
    pub(crate) fn wave_ride(&self, core: &SimRace, slot: usize) -> Vec3 {
        let ship = &core.sim.world.ships[slot];
        let height = match &self.quake_fx {
            Some(modern) => modern.lift[slot],
            None if core.sim.quake_hit.rides_wave() => ship.quake_lift,
            None => 0.0,
        };
        if height == 0.0 {
            Vec3::ZERO
        } else {
            ship.physics.body.up() * height
        }
    }

    /// What a Quake adds to `slot`'s look-back eye and aim: [`Self::wave_ride`], along the
    /// craft's up, on a title whose cameras ride the wave; else the smoothed wave height in
    /// world `y`, Pulse's and Pure's own law, which QUAKE LIFTS SHIPS leaves alone.
    pub(crate) fn look_back_lift(&self, core: &SimRace, slot: usize) -> Vec3 {
        if core.sim.quake_hit.rides_wave() {
            self.wave_ride(core, slot)
        } else {
            Vec3::Y * core.sim.world.ships[slot].quake_lift
        }
    }

    /// The rise of the cockpit eye: QUAKE LIFTS SHIPS's, else the simulation's height on a title
    /// whose law lifts it (`oag_title::weapons::QuakeHit::lifts_cockpit_eye`).
    pub(crate) fn cockpit_quake_lift(&self, core: &SimRace) -> f32 {
        match &self.quake_fx {
            Some(modern) => modern.lift[core.player_slot()],
            None if core.sim.quake_hit.lifts_cockpit_eye() => core.ship().quake_lift,
            None => 0.0,
        }
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Keeps the fire of each front of the Quake wave riding it ([`weapon_fx::quake`]), with the
    /// desktop's road lift, rings and screen flash.
    ///
    /// Needs `core.sim.course` (to place the wave along the ring) and `core.sim.spline` (to read
    /// the track's own width there), which is why this cannot live in
    /// `oag_weapons::projectile::quake` at all - see that module's own doc comment on the split.
    pub(crate) fn advance_quake_visual(&mut self, core: &SimRace) {
        // Where the hulls ride the wave (the title's own law, or QUAKE LIFTS SHIPS drawing
        // HD's), the road and fire sit on the line that rise is measured from.
        let rides = core.sim.quake_hit.rides_wave() || self.quake_fx.is_some();
        let wave = core.sim.world.quake;
        let sections = wave.map_or([None; 2], |wave| wave_sections(core, &wave, rides));
        let mut flashes = [None; 2];
        for (front, section) in sections.into_iter().enumerate() {
            let Some((wave, (left, right, track_up))) = wave.zip(section) else {
                // A front that has ended hands its effect back; a wave that only lost its
                // road for a tick keeps what it had.
                if wave.is_none() || front > 0 {
                    self.quake_point[front] = None;
                    self.quake_surface[front] = None;
                    release_front(&mut self.stage, &mut self.quake_effect[front]);
                }
                continue;
            };
            flashes[front] = self.draw_quake_front(core, front, wave.age, (left, right, track_up));
        }
        // Every frame the wave's instance lives, at the span's first edge point - `left`,
        // the same reading `across` makes (chosen: which of `Quake_SampleSpan`'s two points
        // is `A` is not read). One flash a frame, the nearer front's: its falloff is
        // measured from the eye.
        if let (Some(at), Some(flash)) = (
            nearest_flash(flashes, core.ship().physics.body.position),
            &mut self.screen_flash,
        ) {
            flash.start(oag_fx::flash::QUAKE, at);
        }
    }

    /// One front's road point, road lift, rings, fire and flash.
    fn draw_quake_front(
        &mut self,
        core: &SimRace,
        front: usize,
        age: f32,
        (left, right, track_up): (Vec3, Vec3, Vec3),
    ) -> Option<(Vec3, Vec3)> {
        let midpoint = (left + right) * 0.5;
        self.quake_point[front] = Some(midpoint);
        // The road itself: lifted wherever a surface carries
        // `GpuVertex::quake`, which is where the disc ships a program reading the
        // wave: HD's, 2048's and Omega's (`Race::quake_waves`).
        self.quake_surface[front] = Some(surface_wave(left, right, track_up, age));
        if let Some(pool) = &mut self.shockwaves {
            pool.advance_quake(front, left, right, track_up, core.sim.dt);
        }
        ride_front(
            &mut self.stage,
            &self.handles,
            &mut self.quake_effect[front],
            (left, right, track_up),
        )
        .then_some((midpoint, left))
    }
}

//! The Quake wave's riding effect: [`crate::RaceView::advance_quake_visual`].
//!
//! Split out of `visuals.rs` under the 1,000-line rule; a move.

use super::*;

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
        let length = core.sim.course.as_deref().map_or(0.0, |c| c.length());
        let count = usize::from(core.sim.world.ship_count);
        for (lift, ship) in self.lift.iter_mut().zip(&core.sim.world.ships).take(count) {
            let raw = match (wave, ship.standing.progress) {
                (Some(wave), Some(progress)) if ship.active => {
                    wave.raw_rise(progress, length, oag_title::weapons::QuakeHit::RISE_LEAD)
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

    /// How far ahead of a wave of this `age` the drawn centre stands, when the hulls ride
    /// it (the title's own law does, or QUAKE LIFTS SHIPS draws HD's): the title's own,
    /// or HD's under QUAKE LIFTS SHIPS.
    fn ridden_lead(&self, core: &SimRace, age: f32) -> Option<f32> {
        match core.sim.quake_law() {
            oag_weapons::projectile::quake::LiftLaw::Rise { lead } => Some(lead.at(age)),
            oag_weapons::projectile::quake::LiftLaw::Smoothed => self
                .quake_fx
                .is_some()
                .then_some(oag_title::weapons::QuakeHit::RISE_LEAD),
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
    /// Keeps [`Trigger::Quake`] and its own transform riding the travelling
    /// wave, one instance for the whole race.
    ///
    /// Needs `core.sim.course` (to place the wave along the ring) and
    /// `core.sim.spline` (to read the track's own width there), which is why this
    /// cannot live in `oag_weapons::projectile::quake` at all - see that
    /// module's own doc comment on the split.
    ///
    /// **Recovered position, scale and orientation.** `Quake_Update`
    /// builds its transform from two edge points sampled across the track at
    /// the wave's own position: position is their midpoint, scale is their
    /// separation divided by `50.0` -
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`'s "What
    /// `Quake_Update` builds from those two points" section. This engine has
    /// no per-progress edge-point record of its own the way the original's
    /// `SplinePt` does; it recovers the same two points from
    /// [`Spline`]'s own sample at the ring point nearest the wave's own
    /// progress - `pos`/`lateral`/`half_width_left`/`half_width_right`, the
    /// same fields [`oag_render::track::build_model`] already draws the
    /// ribbon's own edges from.
    ///
    /// **What the `/ 50` scales, read:** the instance's extent
    /// co-factor (`+0x2c`) and nothing else, so `WO_QUAKE`'s line emitters
    /// spread their fire edge to edge while each fireball keeps its authored
    /// size - see `oag_fx::psys::spawn`. Until then this fed the value
    /// in as severity, which made every fireball `width / 50` too big and
    /// stacked all of them on the midpoint. **Pulse on the PSP, and HD's
    /// `WO_QUAKE`** (`oag_title::Effects::extents`, matched to a film of the
    /// original, not read): every other source still feeds it in as severity,
    /// by choice, until its own executable is read
    /// (`oag_fx::psys::Effect::without_extents`). **The frame's `X` is measured**,
    /// `normalize(B - A)`; its `Y` is the track's own up at the midpoint on
    /// Pulse, read (see the `orient` call below), and world `+Y` on
    /// Pure, whose anchor also sits `10` units above the road
    /// (`oag_title::QuakeLook`, `psp-pure-usa/quake.md`).
    ///
    /// Releases the instance the tick the wave goes away
    /// (`core.sim.world.quake` becomes `None`), as `Quake_Update` does
    /// (`Psys_ReleaseHandle`, `now != 0`): the same "hand the slot back, free
    /// the templates, let the particles fade" shape
    /// [`crate::RaceView::advance_projectile_flares`] takes.
    pub(crate) fn advance_quake_visual(&mut self, core: &SimRace) {
        let Some(wave) = core.sim.world.quake else {
            self.quake_point = None;
            self.quake_surface = None;
            if let Some(playing) = self.quake_effect.take() {
                self.stage.release(playing);
            }
            return;
        };
        let Some(course) = core.sim.course.as_deref() else {
            return;
        };
        // The road and fire sit on the line a riding craft's rise is measured from,
        // the title's start distance ahead of the wave (`oag_title::weapons::QuakeHit::WaveRise`).
        let along = match self.ridden_lead(core, wave.age) {
            Some(lead) => (wave.progress + wave.direction * lead).rem_euclid(course.length()),
            None => wave.progress,
        };
        let Some(index) = course_index_near_progress(course, along) else {
            return;
        };
        let Some(position) = course.position(index) else {
            return;
        };
        let Some((_, sample, _)) = core.sim.spline.nearest(position) else {
            return;
        };
        let lateral = Vec3::from_array(sample.lateral);
        let centre = Vec3::from_array(sample.pos);
        let left = centre - lateral * sample.half_width_left;
        let right = centre + lateral * sample.half_width_right;
        let midpoint = (left + right) * 0.5;
        self.quake_point = Some(midpoint);
        let track_up = (-Vec3::from_array(sample.down))
            .try_normalize()
            .unwrap_or(Vec3::Y);
        // The road itself: lifted wherever a surface carries
        // `GpuVertex::quake`, which is where the disc ships a program reading the
        // wave: HD's, 2048's and Omega's (`Race::quake_wave`).
        self.quake_surface = Some(surface_wave(left, right, track_up, wave.age));
        if let Some(pool) = &mut self.shockwaves {
            pool.advance_quake(left, right, track_up, core.sim.dt);
        }
        let scale = (right - left).length() / 50.0;
        // The frame's `X` runs edge to edge: `Quake_Update`'s basis starts
        // from `normalize(B - A)` as its first row (`0x0891da08`).
        let across = right - left;

        let Some(effect) = self.handles.get(Trigger::Quake).cloned() else {
            return;
        };
        // Where the extent law is on (Pulse on the PSP), severity stays
        // `1.0` and the `/ 50` lands on the instance's extent co-factor, not
        // on size or speed - see `oag_fx::psys::spawn`. Everywhere else
        // the effect keeps what it did before that law was read: the `/ 50`
        // as severity, by the lead's choice until those executables are read
        // (`psys::Effect::without_extents`).
        let stretches = effect.has_extents();
        let severity = if stretches { 1.0 } else { scale };
        let frame = self.handles.quake_look();
        let frame_up = match frame.up {
            oag_title::QuakeUp::Track => track_up,
            oag_title::QuakeUp::World => Vec3::Y,
        };
        // The anchor above the road: `lift` along `frame_up` made
        // perpendicular to the wave's across, unnormalised as the original's
        // `(across x up) x across` is.
        let anchor = match across.try_normalize() {
            Some(a) if frame.lift != 0.0 => {
                midpoint + (frame_up - a * a.dot(frame_up)) * frame.lift
            }
            _ => midpoint,
        };
        let playing = match self.quake_effect {
            None => {
                self.quake_effect = self.stage.attach(&effect, anchor, severity);
                self.quake_effect
            }
            Some(playing) => {
                self.stage.follow(playing, anchor);
                self.stage.rescale(playing, severity);
                Some(playing)
            }
        };
        // `Quake_Update` (`0x0891d268`) takes row 1 from the track record
        // `AiTrack_LocatePosition` fills at the midpoint: `-(+0x20)`, the
        // interpolated `down` axis negated (`vneg.q` at `0x0891daac`). Row 2
        // is `across x Y`, row 0 `Y x row 2` - the frame `frame_x` builds.
        // Wherever the extent law is on (Pulse's PSP, and each title that
        // lists `WO_QUAKE` in `Effects::extents`): `frame_up` is the title's
        // own, the track's up on Pulse and world up on Pure.
        if let (true, Some(playing)) = (stretches, playing) {
            self.stage.stretch(playing, scale, across);
            self.stage.orient(playing, frame_up);
        }
        // Every frame the wave's instance lives, at the span's first edge
        // point - `left` here, the same reading `across` makes (chosen: which
        // of `Quake_SampleSpan`'s two points is `A` is not read).
        if let (Some(_), Some(flash)) = (playing, &mut self.screen_flash) {
            flash.start(oag_fx::flash::QUAKE, left);
        }
    }
}

/// The course ring point whose own progress is nearest `progress`, by
/// circular distance.
///
/// A full scan rather than a binary search: `Course::progress_at` wraps at
/// the ring's own start index and is not monotonic in ring-index order
/// across that wrap, so a search that assumed monotonicity would find the
/// wrong point near the start line. The same "flat scan rather than a
/// spatial index" shape `Course::locate`'s own module doc comment argues
/// for, determinism aside: an occasional per-tick walk over a few thousand
/// points is cheap next to a wrong answer at a wrap, and this runs once a
/// tick for the one Quake wave that can ever exist, not once per craft.
///
/// `None` for an empty course.
fn course_index_near_progress(course: &Course, progress: f32) -> Option<usize> {
    let length = course.length();
    (0..course.len())
        .filter_map(|index| {
            let at = course.progress_at(index)?;
            let raw = (at - progress).abs();
            let delta = if length > 0.0 {
                raw.min(length - raw)
            } else {
                raw
            };
            Some((index, delta))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(index, _)| index)
}

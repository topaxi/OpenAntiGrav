//! The two weapons that have exactly one instance in the whole race: the
//! Quake's travelling wave and the LeachBeam's link.
//!
//! Split out of `weapons.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests
//! are in `race/tests/weapons.rs`, alongside the rest of the weapon coverage.
//!
//! **They share a seam rather than only a line budget.** Both are an
//! `Option<_>` on `oag_gameplay::World` instead of a slot in
//! `oag_weapons::projectile::Projectiles`, because both originals gate on a
//! *world* cursor rather than a per-craft cooldown - `Weapon_FireQuake`'s
//! `q->active != 0` and `Weapon_FireLeachBeam`'s `pool->live != 0`. Both are
//! therefore advanced once a tick from here rather than inside the projectile
//! array's own sweep, and both read every craft's freshest state to do it. See
//! `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.

use super::*;
use oag_vex::track::SplinePoint;

impl RaceSim {
    /// Launches `slot`'s travelling wave, and says whether it left.
    ///
    /// `Weapon_FireQuake`'s own body: nothing when a wave is already up
    /// (`q->active != 0`), when the table authors no Quake, or when the craft is
    /// not located on the course yet. The cue is the press's, not this call's.
    pub fn launch_quake(&mut self, slot: usize) -> bool {
        if self.world.quake.is_some() {
            return false;
        }
        let Some(stats) = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::quake)
        else {
            return false;
        };
        let ship = &self.world.ships[slot];
        // Not yet located on the course: nowhere on the track's own spline to
        // launch a travelling wave from. A moving craft clears it in a tick or two.
        let Some(progress) = self.quake_start(slot) else {
            return false;
        };
        // The direction sign: dot the firing craft's own forward against the
        // track's own tangent where it stands, the dot product `Quake_Init` reads
        // to pick which way the wave travels. `unwrap_or(1.0)` is the "forward,
        // not stalled" default `Wave::launch` itself takes for an
        // exactly-perpendicular dot.
        let fronts = self
            .quake_forks()
            .then(|| self.quake_fronts_from(ship.physics.body.position))
            .flatten();
        let tangent = match fronts {
            Some(fronts) => self
                .spline
                .control(fronts.lead.path, usize::from(fronts.lead.node))
                .map(|point| Vec3::from_array(point.tangent)),
            None => ship
                .standing
                .course_index
                .and_then(|index| self.course.as_deref()?.tangent(index as usize)),
        };
        let forward_dot_tangent = tangent
            .map(|tangent| tangent.dot(ship.physics.body.forward()))
            .unwrap_or(1.0);
        let forward_only =
            self.quake_hit.rides_wave() && self.world.mode() != oag_race::Mode::Eliminator;
        let forward_dot_tangent = if forward_only {
            1.0
        } else {
            forward_dot_tangent
        };
        let mut wave = oag_weapons::projectile::quake::Wave::launch(
            slot as u8,
            progress,
            forward_dot_tangent,
            &stats,
        );
        wave.fronts = fronts;
        if let Some(fronts) = fronts {
            wave.progress = self.front_progress(&wave, &fronts.lead).unwrap_or(progress);
        }
        self.world.quake = Some(wave);
        true
    }

    /// Fires every craft's armed Quake press ([`Held::quake_armed`]) whose wave is
    /// now free to launch, in slot order, and spends the pickup.
    ///
    /// `Weapons_DispatchFire` calls `Weapon_FireQuake` on every frame the request
    /// bit is set, so the press fires on the first dispatch after the busy byte
    /// clears: measured on Pulse PSP as the same dispatch that first
    /// reads it clear, one frame after the last span's update. Ours runs before
    /// `advance_quake` retires a wave, so a wave retired on tick N relaunches on
    /// N+1. No cue: `QUAKELAUNCH` belongs to the press.
    pub(crate) fn fire_armed_quakes(&mut self) {
        for slot in 0..self.world.ship_count as usize {
            if !self.world.ships[slot].pickup.quake_armed {
                continue;
            }
            if self.launch_quake(slot) {
                self.world.ships[slot].pickup.take();
            }
        }
    }
}

impl RaceSim {
    /// World units a second the Quake's wave travels in this race: the engine's `270.0`,
    /// times the Quake's own factor for the speed class on a title that spends it,
    /// outside an Eliminator.
    pub(crate) fn quake_speed(&self) -> f32 {
        let factor = (self.quake_hit.rides_wave()
            && self.world.mode() != oag_race::Mode::Eliminator)
            .then(|| {
                let stats = self.weapons.as_deref()?.quake()?;
                stats.speed_factor(self.speed_class()?)
            })
            .flatten();
        oag_weapons::projectile::quake::SPEED_UNITS_PER_SECOND * factor.unwrap_or(1.0)
    }

    /// The simulation's name for the lift law the title's Quake runs.
    pub(crate) fn quake_law(&self) -> oag_weapons::projectile::quake::LiftLaw {
        use oag_weapons::projectile::quake::LiftLaw;
        match self.quake_hit {
            oag_title::weapons::QuakeHit::WaveHeight { .. }
            | oag_title::weapons::QuakeHit::WaveHeightEyeLevel { .. } => LiftLaw::Smoothed,
            oag_title::weapons::QuakeHit::WaveRise { .. } => LiftLaw::Rise,
        }
    }

    /// The course progress a Quake `slot` fires leaves from: the craft's own, and under HD's
    /// law the track node nearest the craft (`Quake_Init` starts at the craft's track cursor
    /// with no distance on it, `docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "Where the
    /// wave stands").
    fn quake_start(&self, slot: usize) -> Option<f32> {
        let ship = &self.world.ships[slot];
        let own = ship.standing.progress?;
        if !self.quake_hit.rides_wave() {
            return Some(own);
        }
        let on_node = || {
            let node = self.wave_node(ship.standing.course_index? as usize)?;
            let away = |at: &SplinePoint| {
                (Vec3::from_array(at.lifted_pos()) - ship.physics.body.position).length()
            };
            let next = node.next.is_some_and(|next| away(next) < away(node.at));
            let steps = if next { Spline::STEPS_PER_SEGMENT } else { 0 };
            self.course.as_deref()?.progress_at(node.first + steps)
        };
        Some(on_node().unwrap_or(own))
    }

    /// Where on the course `wave` stands once it has gone `distance` further, under HD's law:
    /// along the straight lines between the track's nodes, which the race holds lifted off the
    /// road, stepping from a path's last node onto the next path's first
    /// (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "Where the wave stands").
    fn quake_walked(
        &self,
        wave: &oag_weapons::projectile::quake::Wave,
        distance: f32,
    ) -> Option<f32> {
        let course = self.course.as_deref()?;
        let (count, steps) = (course.len(), Spline::STEPS_PER_SEGMENT);
        let back = wave.direction < 0.0;
        let (index, part) = course.segment_at(wave.progress)?;
        let mut node = self.wave_node(index)?;
        let mut gone = node.fraction(index, part);
        let mut left = distance;
        // Each turn steps a node or ends, so a lap of them is past any tick's reach.
        for _ in 0..count {
            let span = node.span();
            let ahead = span * if back { gone } else { 1.0 - gone };
            if left < ahead {
                gone += if back { -left / span } else { left / span };
                break;
            }
            left -= ahead;
            node = self.wave_node(if back {
                (node.first + count - 1) % count
            } else {
                (node.first + steps) % count
            })?;
            gone = if back { 1.0 } else { 0.0 };
        }
        let samples = gone * steps as f32;
        let whole = (samples as usize).min(steps - 1);
        let index = (node.first + whole) % count;
        let chord = (course.position((index + 1) % count)? - course.position(index)?).length();
        let on = course.progress_at(index)? + chord * (samples - whole as f32);
        Some(on.rem_euclid(course.length()))
    }

    /// The line across the road HD's law lifts it along for `wave`: the track where the wave
    /// is, carried the wave's half width on in a straight line along its tangent, so it leaves
    /// the road's centre on a bend as the original's does
    /// (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "Where the wave stands").
    pub(crate) fn quake_line(
        &self,
        wave: &oag_weapons::projectile::quake::Wave,
    ) -> Option<oag_weapons::projectile::quake::CrossLine> {
        if let Some(fronts) = wave.fronts {
            return self.front_line(wave, &fronts.lead);
        }
        let (index, part) = self.course.as_deref()?.segment_at(wave.progress)?;
        let node = self.wave_node(index)?;
        let gone = node.fraction(index, part);
        let (from, to) = (node.at, node.next.unwrap_or(node.at));
        Some(super::quake_fronts::line_between(from, to, gone, wave))
    }

    /// The track node ring point `index` was sampled from.
    fn wave_node(&self, index: usize) -> Option<WaveNode<'_>> {
        let sample = *self.ai_order.get(index)? as usize;
        let (path, point) = self.spline.control_of(sample)?;
        Some(WaveNode {
            first: index.checked_sub(sample - self.spline.sample_at_control(path, point)?)?,
            at: self.spline.control(path, point)?,
            next: self.spline.control(path, point + 1),
        })
    }
}

/// A track node a wave walks over.
struct WaveNode<'a> {
    /// The ring point sampled at the node itself.
    first: usize,
    at: &'a SplinePoint,
    /// The path's next node, `None` at its last.
    next: Option<&'a SplinePoint>,
}

impl WaveNode<'_> {
    /// How much of the way to the next node ring point `index` and `part` of its segment are.
    fn fraction(&self, index: usize, part: f32) -> f32 {
        ((index - self.first) as f32 + part) / Spline::STEPS_PER_SEGMENT as f32
    }

    /// The distance to the next node, and none past a path's last.
    fn span(&self) -> f32 {
        self.next.map_or(0.0, |next| {
            (Vec3::from_array(next.lifted_pos()) - Vec3::from_array(self.at.lifted_pos())).length()
        })
    }
}

impl Race {
    /// One tick of the Quake's own travelling wave: advances it along the
    /// course, moves every craft's smoothed wave height, and applies the
    /// hit/slowdown to every craft whose height just passed the gate.
    ///
    /// The wave half is a no-op with no course loaded (nothing for the wave to
    /// travel round) and with no wave in flight - see `Race::spend_pickup`'s own
    /// Quake arm for what launches one - but **the height update is not**: it runs
    /// every tick so the lift decays after the wave is gone. See
    /// `oag_weapons::projectile::quake` for the recovered advance rate and the
    /// hit gate.
    ///
    /// **Retires the wave once it outlives
    /// `oag_weapons::projectile::quake::LIFETIME_SECONDS`**, which is what
    /// re-opens `Race::spend_pickup`'s `world.quake.is_some()` guard for the
    /// next Quake in the race. In the original that guard is a byte on the
    /// weapon instance (`q+0x48`) and `Quake_UpdateSpans` (`0x08874a30`) clears
    /// it on the first frame no road span updates - the same "the apparatus is
    /// empty, so the weapon is free again" edge. See
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
    ///
    /// Called from the tick after `Race::advance_cannons`, on this tick's own
    /// standings - so a wave that just passed over a craft credits the hit
    /// the same tick the craft's position moved into and out of the bump,
    /// the same "this tick, not last tick's stale reading" rule every other
    /// per-craft weapon update in this module follows.
    pub(crate) fn advance_quake(&mut self) {
        let law = self.core.sim.quake_law();
        let speed = self.core.sim.quake_speed();
        let dt = self.core.sim.dt;
        let length = self
            .core
            .sim
            .course
            .as_deref()
            .map_or(0.0, |course| course.length());
        let mut wave = self.core.sim.world.quake;
        if let Some(live) = wave.as_mut()
            && self.core.sim.course.is_some()
        {
            match law {
                _ if live.fronts.is_some() => {
                    self.core.sim.walk_quake_fronts(live, speed * dt, dt);
                }
                oag_weapons::projectile::quake::LiftLaw::Smoothed => {
                    live.advance(speed, length, dt);
                }
                oag_weapons::projectile::quake::LiftLaw::Rise => {
                    match self.core.sim.quake_walked(live, speed * dt) {
                        Some(progress) => live.advance_to(progress, dt),
                        None => live.advance(speed, length, dt),
                    }
                }
            }
            if live.expired() {
                self.core.sim.world.quake = None;
                wave = None;
            }
        }
        let road = wave
            .as_ref()
            .map_or(oag_weapons::projectile::quake::Road::NONE, |wave| {
                self.core.sim.quake_road(wave)
            });
        // Every craft's wave height moves every tick, wave or none, so it keeps
        // decaying after the wave is dropped.
        oag_weapons::projectile::quake::Wave::update_lift(
            wave.as_ref(),
            &mut self.core.sim.world.ships,
            self.core.sim.world.ship_count,
            &road,
            length,
            law,
            dt,
        );
        let Some(course) = self.core.sim.course.as_deref() else {
            return;
        };
        let Some(mut wave) = wave else {
            return;
        };
        let rules = self.core.sim.damage_rules();
        let mut hits = [oag_weapons::projectile::WeaponHit::default(); MAX_SHIPS];
        // Snapshotted before `apply_hits` runs, for `Cue::QuakeHit`'s own
        // rising edge below - the same before/after shape `Race::tick`'s own
        // `bounces_before` already takes for the Missile's bounce cue.
        let hit_before = wave.hit;
        wave.apply_hits(
            &mut self.core.sim.world.ships,
            self.core.sim.world.ship_count,
            rules,
            law,
            dt,
            &mut hits,
        );
        self.core.sim.extensions.weapon_hits(&hits);
        #[cfg(feature = "fx")]
        for (slot, hit) in hits.iter().enumerate() {
            // `self.quiet` rather than `shield_hit`: `course` above borrows
            // `self.core.sim` for the whole function.
            if hit.absorbed && !self.quiet {
                #[cfg(feature = "view")]
                self.view.bulge_shield(slot);
                #[cfg(not(feature = "view"))]
                self.fx.weapons.hit_shield(slot);
            }
        }
        // `QUAKEHIT` (confidence 85), on the rising edge of the wave's own
        // per-craft latch - see `Cue::QuakeHit`'s own doc comment. Placed on
        // the **struck** craft, which is what `CueEvent::new(cue, slot)`'s
        // slot means for a `Placement::Craft` cue.
        for (slot, &now) in wave.hit.iter().enumerate() {
            if now && !hit_before[slot] {
                self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                    oag_gameplay::cue::Cue::QuakeHit,
                    slot,
                ));
            }
        }
        // **A wave passing under a laid mine sets it off, quietly.**
        // `Mine_SweepCraftTrigger` (`0x08867b50`) ends by asking
        // `Quake_SpanIntensityAt` at the mine's own track cursor and raises the
        // mine's destroy bit when the road there is rippling above `0.1`;
        // `MinePool_Update`'s teardown then plays the explosion and credits
        // nobody. HD's `Mine_SweepCraftTrigger` asks the craft's own query
        // (`Wave::raw_rise`). Pulse's wave model has no per-span intensity, so
        // there "rippling under the mine" is the wave's raw height at the mine's
        // course distance (`Wave::raw_lift`), unsmoothed as the original's is. Mines
        // only: the Bomb pool's own
        // update was not read for a Quake test, and one is not assumed. See
        // `docs/ghidra/functions/psp-pulse-usa/mine.md`.
        let tripped: Vec<(usize, Vec3)> = self
            .core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .enumerate()
            .filter(|(_, laid)| laid.kind == Some(oag_tables::weapons::Weapon::Mine))
            .filter_map(|(slot, laid)| {
                let height = match law {
                    oag_weapons::projectile::quake::LiftLaw::Smoothed => {
                        let located = course.locate(laid.position, None)?;
                        let on = self.core.sim.fronts_under(&wave, laid.position);
                        wave.raw_lift_in(&road.lanes, on, located.progress, length, dt)
                    }
                    oag_weapons::projectile::quake::LiftLaw::Rise => {
                        let on = self.core.sim.fronts_under(&wave, laid.position);
                        wave.raw_rise_in(&road.lanes, on, laid.position)
                    }
                };
                (height > oag_weapons::projectile::quake::LIFT_HIT_THRESHOLD)
                    .then_some((slot, laid.position))
            })
            .collect();
        #[cfg_attr(not(feature = "fx"), allow(unused_variables))]
        for (slot, point) in tripped {
            self.core.sim.world.projectiles.slots[slot] =
                oag_weapons::projectile::Projectile::default();
            // Identity: only a Mine reaches this filter above, and
            // `ignite_blast`'s `orientation` is unused by every arm but the
            // Bomb's.
            #[cfg(feature = "fx")]
            self.explode(
                oag_tables::weapons::Weapon::Mine,
                point,
                None,
                Quat::IDENTITY,
            );
        }
        // The wave's landed hits spark the struck hulls - see
        // `race::hit_sparks`. Last, once `course`'s borrow has ended.
        #[cfg(feature = "fx")]
        self.hit_sparks(&hits, false, self.draws());
        self.core.xp_weapon_hits(
            &hits,
            &[Some((wave.owner, oag_tables::weapons::Weapon::Quake)); MAX_SHIPS],
        );
        for (slot, hit) in hits.iter().enumerate() {
            if hit.landed {
                self.core.sim.record_pending_hit(slot, wave.owner);
                self.core
                    .sim
                    .credit_hit_points(slot, wave.owner, hit.amount);
            }
        }
        self.core.sim.world.quake = Some(wave);
    }

    /// One tick of every live LeachBeam link, in pool order: age it, test it,
    /// drain it, retire it.
    ///
    /// A no-op with no beam in flight - see `Race::spend_pickup`'s own
    /// LeachBeam arm for what fires one, and
    /// `oag_weapons::projectile::leach_beam` for the recovered transfer and
    /// the one place it knowingly departs from the original.
    ///
    /// Called from the tick beside `Race::advance_quake`, on this tick's own
    /// craft positions - so a target that pulled out of range this tick breaks
    /// the link this tick rather than one tick late, the same "this tick, not
    /// last tick's stale reading" rule every other per-craft weapon update in
    /// this module follows.
    pub(crate) fn advance_leach_beam(&mut self) {
        for ship in &mut self.core.sim.world.ships {
            ship.settle_weapon_shield();
        }
        for at in 0..self.core.sim.world.leach_beams.len() {
            if let Some(beam) = self.core.sim.world.leach_beams[at] {
                self.advance_one_leach_beam(at, beam);
            }
        }
    }
}

impl RaceSim {
    /// Whether the title's limit of LeachBeams is reached: a press now fires
    /// nothing and still spends the pickup.
    pub(crate) fn leach_beams_at_limit(&self) -> bool {
        self.world.leach_beams_live() >= usize::from(self.leach_beams)
    }

    /// Arms `beam` in the first free pool entry, or hands nothing back when the
    /// limit is reached (or the pool is full). The entry is the beam's index
    /// until it retires.
    pub(crate) fn arm_leach_beam(
        &mut self,
        beam: oag_weapons::projectile::leach_beam::Beam,
    ) -> bool {
        if self.leach_beams_at_limit() {
            return false;
        }
        match self
            .world
            .leach_beams
            .iter_mut()
            .find(|entry| entry.is_none())
        {
            Some(entry) => {
                *entry = Some(beam);
                true
            }
            None => false,
        }
    }

    /// The course's length, or 0 with no course: what a LeachBeam's trip
    /// folds the craft's track gap by, and the strip's wobble divides by.
    pub(crate) fn leach_course_length(&self) -> f32 {
        self.course.as_deref().map_or(0.0, |course| course.length())
    }
}

impl Race {
    /// One tick of the beam in pool entry `at`.
    fn advance_one_leach_beam(
        &mut self,
        at: usize,
        mut beam: oag_weapons::projectile::leach_beam::Beam,
    ) {
        let rules = self.core.sim.damage_rules();
        let course_length = self.core.sim.leach_course_length();
        let shield_law = self.core.sim.leach_shield_law();
        let report = beam.advance(
            &mut self.core.sim.world.ships,
            self.core.sim.world.ship_count,
            rules,
            course_length,
            self.core.sim.dt,
            shield_law,
        );
        // A swallowed hit is the only thing that makes the target's shell
        // visibly react - the same out-parameter `Race::advance_quake` spends
        // on `self.view.shield[slot].hit()`, narrowed to the beam's one victim.
        #[cfg(feature = "fx")]
        if report.absorbed {
            self.shield_hit(beam.target as usize);
        }
        if report.asked > 0.0 {
            let mut hits = [oag_weapons::projectile::WeaponHit::default(); MAX_SHIPS];
            if let Some(hit) = hits.get_mut(beam.target as usize) {
                hit.amount = report.asked;
                hit.weapon = Some(oag_tables::weapons::Weapon::LeachBeam);
            }
            self.core.sim.extensions.weapon_hits(&hits);
        }
        // A drain that got through sparks the target's hull with the
        // LeachBeam's own variant, once per locator per 0.8 s like every
        // other hit - see `race::hit_sparks`.
        if report.landed {
            self.core
                .sim
                .record_pending_hit(beam.target as usize, beam.owner);
            self.core
                .sim
                .credit_hit_points(beam.target as usize, beam.owner, report.asked);
            let mut hits = [oag_weapons::projectile::WeaponHit::default(); MAX_SHIPS];
            if let Some(hit) = hits.get_mut(beam.target as usize) {
                hit.landed = true;
                hit.weapon = Some(oag_tables::weapons::Weapon::LeachBeam);
            }
            #[cfg(feature = "fx")]
            self.hit_sparks(&hits, true, true);
        }
        self.core.sim.world.leach_beams[at] = if report.retired { None } else { Some(beam) };
        // The original's unlocked beam ends its firer's Shield too: the clear is on the one path
        // every beam leaves the pool by.
        if report.retired {
            self.core.sim.weapon_ends_shield(usize::from(beam.owner));
        }
    }
}

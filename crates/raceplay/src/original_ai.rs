//! The original's own opponent (`oag_ai::original`), rubber banding included,
//! flown on each craft's own team's physics (`SimSetup::opponent_handling`; the
//! controller reads no handling, the step does): the AI every race with
//! opponents flies by default, until this project's
//! own driver (`oag_ai::Driver`) is solid.
//!
//! The composition root (`oag_game::ai_choice`) calls
//! [`RaceSim::use_original_ai`] for every race that fields opponents, unless the
//! Racebox's AI DRIVER row or the developer flag `oag-game --ai ours` picked
//! this project's driver. Evidence:
//! `docs/gameplay/ai.md`, "The original driver, recovered" and "Which AI flies".
//!
//! **Mapped, not measured**, and said so where each happens below: the
//! original's own projected sample is this engine's nearest spline sample
//! interpolated onto the craft; its lap progress is the course distance over
//! the course length; its lookahead walks the sample table; its contact list
//! is the last step's wall response plus the tick's resolved craft pairs; its
//! race time starts at the green light.

use super::*;
use oag_ai::original::{Field, Output, Pose, Standings, Tick, TrackPoint};

/// The original field and what the last physics step said about contacts.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct OriginalAi {
    pub(super) field: Field,
    /// Per slot, the last tick's craft-to-craft contacts signed by side (`+`
    /// on the craft's left), and whether the body touched anything, a wall
    /// included.
    contacts: [(i32, bool); MAX_SHIPS],
    /// In a race nobody flies, the craft the rubber band reads as the player this tick:
    /// the one nearest the field's middle, taken once at the head of the tick as
    /// `AiManager_SnapshotRacers` refreshes its player record once a tick. See
    /// [`RaceSim::rubber_band_reference`].
    pack_reference: Option<usize>,
}

/// The wall half of the contact summary `Ai_PlanLane` and `Ai_SnapToLane`
/// read, off a step's wall response: a wall touches (the rail's
/// `body+0x370 != 0` drops on any record) and never pushes (the planner's loop
/// skips every record whose kind is not `1`, `0x08855238`). The craft-to-craft
/// half, which does push, is [`RaceSim::original_ai_pair_contact`]'s
/// (`docs/gameplay/ai.md`, "The two rules").
fn contact_summary(wall: &oag_physics::WallResponse) -> (i32, bool) {
    (0, wall.contacts > 0)
}

impl RaceSim {
    /// Flies every opponent with the original's own driver for the rest of
    /// this race. `skill` is `AI_ResolveSkillScale`'s campaign value
    /// (`Session::resolve_campaign_ai_skill_scale`), `None` for a race with
    /// none, which reads the race's ambient value the load resolved; `level`
    /// the integer rung, `0` Easy to `2` Hard, which the pack shuffle reads: a
    /// campaign cell's own, else the one `oag_ai::Difficulty::level`
    /// chooses from `[ai] difficulty` (chosen, not measured).
    ///
    /// `false`, with the reason logged, when the class's AI tables did not
    /// read or the track has no closed lap: the race keeps this project's
    /// driver, which is an honest fallback rather than a guessed table.
    pub fn use_original_ai(&mut self, skill: Option<f32>, level: usize) -> bool {
        let Some(tables) = self.original_tables.as_deref().copied() else {
            log::warn!(
                "AI: this project's driver flies (no original tables for this title and class; \
                 see the loader report)"
            );
            return false;
        };
        // Pure's cruise throttle reads no skill; a Pulse-shaped table always
        // comes with its finished-thrust read, the same file.
        let skill = skill
            .or(self.finished_thrust.map(|thrust| thrust.skill))
            .unwrap_or(0.0);
        if self.course.is_none() {
            log::warn!("AI: this project's driver flies (the track has no closed lap)");
            return false;
        }
        let count = self.world.ship_count as usize;
        // The grid position (1 front, 8 back) each craft starts on: the row
        // `grid_ranks` gave it.
        let grid: [u8; MAX_SHIPS] = std::array::from_fn(|slot| {
            grid_row(self.grid_ranks[slot], count, self.front_anchored).clamp(1, MAX_SHIPS) as u8
        });
        let mut field = tables.field(skill, level.min(2), grid, self.race_seed);
        if let Some(setup) = &self.zone_battle_setup {
            field.set_zone_battle(setup.skill);
        }
        self.original_ai = Some(Box::new(OriginalAi {
            field,
            contacts: [(0, false); MAX_SHIPS],
            pack_reference: None,
        }));
        log::info!("AI: the original driver flies the opponents, skill {skill:.2}, level {level}");
        true
    }

    /// A 2048 event's two AI skills, after [`Self::use_original_ai`]: the
    /// field's ring rate follows them where the title's laws say so
    /// (`oag_ai::original::Field::set_event_ai_skills`). Nothing without an
    /// original field.
    pub fn set_original_event_ai_skills(&mut self, pad_tracking: f32, weapon_avoidance: f32) {
        if let Some(ai) = self.original_ai.as_mut() {
            ai.field.set_event_ai_skills(pad_tracking, weapon_avoidance);
        }
    }

    /// Whether this race's opponents fly the original's driver.
    #[must_use]
    pub fn original_ai_active(&self) -> bool {
        self.original_ai.is_some()
    }

    /// The original field, for a measurement that reads its state.
    #[must_use]
    pub fn original_ai_field(&self) -> Option<&Field> {
        self.original_ai.as_deref().map(|ai| &ai.field)
    }

    /// `AiManager_Update`'s head, once a tick before the opponents: which
    /// slot runs its thrust law and lane choice this tick.
    pub(super) fn original_ai_begin_tick(&mut self) -> Option<usize> {
        self.original_ai.as_ref()?;
        let (list, n) = self.ai_flown_slots();
        let nobody_flies = !(0..self.world.ship_count as usize).any(|s| self.world.person_flown(s));
        let reference = if nobody_flies {
            self.pack_middle_slot()
        } else {
            None
        };
        let ai = self.original_ai.as_mut()?;
        ai.pack_reference = reference;
        Some(ai.field.begin_tick(&list[..n]))
    }

    /// Whether `slot`'s racer has its turn flag set this tick, the gate
    /// `Ai_ChooseBranch` returns on (Pulse `racer+0x360` at `0x08854930`, 2048
    /// `racer+0x988` at `0x8119ae9e`;
    /// `docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`, "The re-commit runs one
    /// tick in eight"). Every tick under the title's [`oag_ai::original::Laws::every_tick`];
    /// otherwise the original field's own counter when it flies, else the same period of
    /// eight phased by slot from tick 0 (one tick on under
    /// [`oag_ai::original::Laws::round_robin_pre_increment`]).
    pub(super) fn racer_tick(&self, slot: usize) -> bool {
        let laws = self.original_tables.as_deref().map(|t| t.laws);
        if laws.is_some_and(|l| l.every_tick) {
            return true;
        }
        let period = oag_ai::original::SLOTS as u64;
        let lane = match self.original_ai.as_deref() {
            Some(ai) => ai.field.lane_slot(),
            None => {
                let pre = u64::from(laws.is_some_and(|l| l.round_robin_pre_increment));
                ((self.world.tick + pre) % period) as usize
            }
        };
        slot % oag_ai::original::SLOTS == lane
    }

    /// Every active craft no person flies, in slot order, and how many.
    ///
    /// With one person in slot 0 this is slots `1..count`, the list the round
    /// robin always took; a person in another slot is left out as slot 0 is.
    pub(super) fn ai_flown_slots(&self) -> ([usize; MAX_SHIPS], usize) {
        let count = self.world.ship_count as usize;
        let mut list = [0usize; MAX_SHIPS];
        let mut n = 0;
        for slot in
            (0..count).filter(|&s| self.world.ships[s].active && !self.world.person_flown(s))
        {
            list[n] = slot;
            n += 1;
        }
        (list, n)
    }

    /// The craft the rubber band and the position-keyed tables read as "the
    /// player": the best-placed person-flown slot, the lowest slot on a tie.
    ///
    /// The original has one player, and `AI_ComputeOpponentThrust` reads that
    /// player's place, the gap to it and its ship state (ai-controls.md); how
    /// it would treat two is not recovered. **Chosen, not measured, no
    /// confidence score:** with several people in a race the field chases and
    /// waits for the one in front, so the human who is leading is never
    /// handed a field that has eased off because a trailing human is far
    /// behind. One person flown - every race but a split-screen one - is that
    /// person.
    ///
    /// **A race nobody flies** (the attract demo, an embedder's background race)
    /// has no player to read, so the reference is the racing craft nearest the
    /// field's middle along the lap (`crate::pack`), taken once at the head of the
    /// tick, and only when nobody is racing [`oag_gameplay::World::primary_slot`].
    /// Chosen, not measured (`docs/gameplay/ai.md`, "A pack band for an
    /// embedder"): the band then holds the field round its middle rather than
    /// round whichever AI craft sits in slot 0.
    pub(super) fn rubber_band_reference(&self, places: &[u8; MAX_SHIPS]) -> usize {
        let world = &self.world;
        (0..world.ship_count as usize)
            .filter(|&slot| world.person_flown(slot))
            .min_by_key(|&slot| (places[slot], slot))
            .or_else(|| self.original_ai.as_ref().and_then(|ai| ai.pack_reference))
            .unwrap_or_else(|| world.primary_slot())
    }

    /// The slot the original driver's rubber band reads as the player this tick
    /// ([`Self::rubber_band_reference`]), for a measurement.
    #[must_use]
    pub fn rubber_band_slot(&self) -> usize {
        self.rubber_band_reference(&self.places())
    }

    /// The track sample `index` steps along slot `slot`'s line, as the
    /// original's driver reads one; `progress` is the lap fraction.
    pub(super) fn original_point(
        &self,
        slot: usize,
        index: usize,
        next_fraction: f32,
        progress: f32,
    ) -> Option<TrackPoint> {
        let a = self.ai_sample_for(slot, index)?;
        let b = self.ai_sample_for(slot, index + 1).unwrap_or(a);
        let lerp3 = |x: [f32; 3], y: [f32; 3]| {
            Vec3::from_array(x) + (Vec3::from_array(y) - Vec3::from_array(x)) * next_fraction
        };
        let lerp = |x: f32, y: f32| x + (y - x) * next_fraction;
        let down = lerp3(a.down, b.down).normalize_or_zero();
        Some(TrackPoint {
            // Lifted, as the running game holds it (`Spline::track_sample`).
            position: lerp3(a.pos, b.pos) - down * oag_vex::track::HOVER_LIFT,
            tangent: lerp3(a.tangent, b.tangent).normalize_or_zero(),
            down,
            lateral: lerp3(a.lateral, b.lateral).normalize_or_zero(),
            bound_left: lerp(a.ai_bound_left, b.ai_bound_left),
            bound_right: lerp(a.ai_bound_right, b.ai_bound_right),
            racing_line: lerp(a.racing_line, b.racing_line),
            progress,
        })
    }

    /// Sample `index`'s position, unlifted.
    fn original_sample_position(&self, slot: usize, index: usize) -> Option<Vec3> {
        self.sample_index_for(slot, index)
            .and_then(|index| self.spline.position(index))
    }

    /// The craft's own sample: its located line index, projected onto the
    /// segment to the next sample.
    fn original_own(&self, slot: usize, progress: f32) -> Option<(TrackPoint, f32)> {
        let index = self.world.ships[slot].driver.index as usize;
        let position = self.world.ships[slot].physics.body.position;
        let p0 = self.original_sample_position(slot, index)?;
        let p1 = self.original_sample_position(slot, index + 1).unwrap_or(p0);
        let segment = p1 - p0;
        let length2 = segment.length_squared();
        let t = if length2 > 0.0 {
            ((position - p0).dot(segment) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some((self.original_point(slot, index, t, progress)?, t))
    }

    /// The sample `distance` further along slot `slot`'s line from its own,
    /// walking the sample table.
    fn original_ahead(
        &self,
        slot: usize,
        start_fraction: f32,
        distance: f32,
        progress: f32,
    ) -> Option<TrackPoint> {
        let start = self.world.ships[slot].driver.index as usize;
        let length = self.racing_line.len().max(1);
        let mut here = self.original_sample_position(slot, start)?;
        let next = self.original_sample_position(slot, start + 1)?;
        here = here + (next - here) * start_fraction;
        let mut left = distance;
        for index in (start..).take(length) {
            let next = self.original_sample_position(slot, index + 1)?;
            let step = (next - here).length();
            if step >= left && step > 0.0 {
                let base = self.original_sample_position(slot, index)?;
                let span = (next - base).length();
                let reached = here + (next - here) * (left / step);
                let fraction = if span > 0.0 {
                    ((reached - base).length() / span).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return self.original_point(slot, index, fraction, progress);
            }
            left -= step;
            here = next;
        }
        None
    }

    /// What slot `slot`'s original driver reads of its own craft this tick,
    /// with `contacts` the last step's contact summary; and the craft's lap
    /// fraction, its fraction along its own segment and the lap's length,
    /// for the lookahead. `None` off a closed lap or off the track.
    fn original_tick(&self, slot: usize, contacts: (i32, bool)) -> Option<(Tick, f32, f32, f32)> {
        let course = self.course.as_deref()?;
        let lap_length = course.length();
        let ship = &self.world.ships[slot];
        let progress = (ship.standing.progress.unwrap_or(0.0) / lap_length).rem_euclid(1.0);
        // HD's `racer+0x90`, measured: the distance into the current lap.
        let lap_distance = ship.standing.progress.unwrap_or(0.0).rem_euclid(lap_length);
        let race_fraction = oag_ai::original::race_fraction(
            ship.standing.distance(course),
            self.world.laps_target().unwrap_or(0),
            lap_length,
        );
        let body = ship.physics.body;
        let finished = ship.standing.finished();
        let grounded = ship.physics.grounded;
        let (own, fraction) = self.original_own(slot, progress)?;
        // On the craft's own line: a route's samples author their own lane band and floor.
        let sample_index =
            self.sample_index_for(slot, self.world.ships[slot].driver.index as usize);
        let point_ai = sample_index
            .map(|i| self.spline.point_ai(i))
            .unwrap_or_default();
        let (contact_sides, touching) = contacts;
        let tick = Tick {
            pose: Pose {
                position: body.position,
                up: body.up(),
                forward: body.forward(),
                left: -body.right(),
                velocity: body.linear_velocity,
                angular_velocity: body.angular_velocity,
            },
            own,
            band: point_ai.band,
            speed_floor: point_ai.speed_floor,
            grounded,
            contact_sides,
            touching,
            finished,
            race_fraction,
            lap_distance,
            zone: (self.world.zone_battle.as_ref())
                .map_or(0.0, |battle| battle.rules.racers[slot].zone),
        };
        Some((tick, progress, fraction, lap_length))
    }

    /// One opponent's tick on the original driver: its controls and the
    /// rail's body write, or `None` when it cannot place itself on the track.
    pub(super) fn drive_original(
        &mut self,
        slot: usize,
        lane_slot: usize,
        places: &[u8; MAX_SHIPS],
    ) -> Option<Output> {
        let _span = oag_physics::tick_span::enter(oag_physics::tick_span::Part::Ai);
        let contacts = self.original_ai.as_ref()?.contacts[slot];
        let (tick, progress, fraction, lap_length) = self.original_tick(slot, contacts)?;
        let course = self.course.as_deref()?;
        let count = self.world.ship_count as usize;
        // Lap-length units: `Standing::distance`, laps included.
        let racers: [(f32, u8); MAX_SHIPS] = std::array::from_fn(|k| {
            let ship = &self.world.ships[k];
            (ship.standing.distance(course), places[k])
        });
        let player = self.rubber_band_reference(places);
        let player_rubber_band_off =
            self.world.ships[player].physics.craft_state != oag_physics::CraftState::Racing;
        let race_time = self.world.tick.saturating_sub(oag_race::COUNTDOWN_TICKS) as f32 * self.dt;
        let dt = self.dt;
        let standings = Standings {
            racers: &racers[..count],
            player,
            player_rubber_band_off,
            race_time,
            eliminator: self.world.mode() == oag_race::Mode::Eliminator,
            lap_length,
        };
        // Out of the sim for the call, so the lookahead can read the track
        // while the field is driven.
        let mut ai = self.original_ai.take()?;
        let output = ai
            .field
            .drive(slot, slot == lane_slot, &tick, &standings, dt, |distance| {
                let ahead_progress = (progress + distance / lap_length).rem_euclid(1.0);
                self.original_ahead(slot, fraction, distance, ahead_progress)
            });
        self.original_ai = Some(ai);
        Some(output)
    }

    /// The player's own original driver for slot `slot` this tick
    /// ([`oag_ai::original::Autopilot`]), made on the first call from the
    /// race's original tables. `None` when the title has none for this class
    /// or the craft cannot place itself, and the caller flies this project's
    /// driver instead. Its contact summary is empty: the player's planner
    /// zeroes what the push feeds, and the player's rail ignores contact.
    pub(super) fn drive_original_autopilot(&mut self, slot: usize) -> Option<Output> {
        let _span = oag_physics::tick_span::enter(oag_physics::tick_span::Part::Ai);
        let tables = self.original_tables.as_deref().copied()?;
        let (tick, progress, fraction, lap_length) = self.original_tick(slot, (0, false))?;
        let seat = self.autopilots.get_mut(slot)?;
        let mut autopilot = seat.take().unwrap_or_else(|| {
            log::info!("autopilot: the original's player driver flies slot {slot}");
            Box::new(oag_ai::original::Autopilot::new(
                tables.controller,
                tables.laws,
                matches!(
                    tables.throttle,
                    super::original_tables::Throttle::Cruise { .. }
                ),
                self.race_seed ^ slot as u64,
            ))
        });
        let dt = self.dt;
        let output = autopilot.drive(&tick, dt, |distance| {
            let ahead_progress = (progress + distance / lap_length).rem_euclid(1.0);
            self.original_ahead(slot, fraction, distance, ahead_progress)
        });
        self.autopilots[slot] = Some(autopilot);
        Some(output)
    }

    /// `oag_ai::original::Field::end_tick` from the standings after this
    /// tick's step: Pure's zone multiplier and launch flag. Nothing without
    /// an original field or a closed lap.
    pub(super) fn original_ai_end_tick(&mut self, places: &[u8; MAX_SHIPS]) {
        let Some(course) = self.course.as_deref() else {
            return;
        };
        let count = self.world.ship_count as usize;
        let racers: [(f32, u8); MAX_SHIPS] =
            std::array::from_fn(|k| (self.world.ships[k].standing.distance(course), places[k]));
        let player = self.rubber_band_reference(places);
        let standings = Standings {
            racers: &racers[..count],
            player,
            player_rubber_band_off: false,
            race_time: 0.0,
            eliminator: false,
            lap_length: course.length(),
        };
        if let Some(ai) = self.original_ai.as_mut() {
            ai.field.end_tick(&standings);
        }
    }

    /// Notes what this tick's step said about slot `slot`'s contacts, for the
    /// next tick's planner and rail.
    pub(super) fn original_ai_contacts(&mut self, slot: usize, wall: &oag_physics::WallResponse) {
        if let Some(ai) = self.original_ai.as_mut() {
            ai.contacts[slot] = contact_summary(wall);
        }
    }

    /// Adds one resolved craft-to-craft contact at `point` to slot `slot`'s
    /// summary, after [`Self::original_ai_contacts`] wrote this tick's walls:
    /// a kind-`1` record, which pushes the lane away from the rival (`+1` when
    /// `dot(left, point - position) >= 0`, `0x08855224..0x088552b8`) and drops
    /// the rail. `point` is the two craft's midpoint, the record's `+0x10`.
    ///
    /// One count per pair a tick: the original appends about two kind-`1`
    /// records per hull on a contact tick, and the second record's origin is
    /// unread (`docs/ghidra/functions/psp-pulse-usa/contact-response.md`,
    /// Result 5). A person-flown slot is left alone: its planner zeroes the
    /// push, its rail ignores contact, and [`Self::original_ai_contacts`]
    /// never resets its entry.
    pub(super) fn original_ai_pair_contact(&mut self, slot: usize, point: Vec3) {
        if self.world.person_flown(slot) {
            return;
        }
        let body = self.world.ships[slot].physics.body;
        let side = if (-body.right()).dot(point - body.position) >= 0.0 {
            1
        } else {
            -1
        };
        if let Some(ai) = self.original_ai.as_mut() {
            let (sides, _) = ai.contacts[slot];
            ai.contacts[slot] = (sides + side, true);
        }
    }
}

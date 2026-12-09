//! The field: the racing line the drivers follow, what each craft can see of
//! the others, the standings that come out of it, and the two things an
//! opponent does with a pickup.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/field.rs`.

use super::*;

mod fire_law;
mod opponent_weapons;
mod pad_seek;

pub use fire_law::FireLaw;
pub(crate) use fire_law::fire_terms;
pub use pad_seek::PadSeeking;
pub(super) use pad_seek::line_positions as pad_seek_positions;

/// The most thrust, as a fraction of full, the driver flies a dropped person's craft at, and
/// the returning person's hand-back countdown ([`Race::hand_back`]). Chosen, not measured: a
/// dropped link must never be a free pass through a hard section, so the stand-in is clearly
/// slower than a competent player (`docs/networking/server-roadmap.md`, "V1: survive the
/// network").
pub(crate) const AWAY_THRUST: f32 = 0.5;

/// How much of an Autopilot pickup is left when the announcer warns.
///
/// `Autopilot_Update`'s test is `now < 1.0 && previous > 1.0`, a literal in the
/// handler rather than anything the disc authors.
const AUTOPILOT_WARNING_SECONDS: f32 = 1.0;

impl RaceSim {
    /// Replaces what the opponents are flown with, mid-race.
    ///
    /// **For measurement, and it is the only way to sweep a knob across a
    /// circuit.** The tuning is otherwise decided once at
    /// [`Race::start`] from the difficulty, which is right for a race and
    /// useless for finding out what a number is worth: a sweep that had to
    /// recompile between points could not be a test, and a tuning fitted on the
    /// one circuit that happens to be the default is how this page got a grip
    /// figure that was wrong on the other eleven.
    ///
    /// It is not a difficulty setting and nothing in the game calls it.
    pub fn set_ai_tuning(&mut self, tuning: oag_ai::Tuning) {
        self.ai_tuning = tuning;
    }

    /// Races a campaign cell at its resolved skill scale (`AI_ResolveSkillScale`'s cell branch,
    /// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`): the field's tuning at that
    /// position ([`oag_ai::Difficulty::tune_at_scale`], which replaces the one [`Race::start`]
    /// took from the difficulty) and the finished player's thrust, which reads the same scale.
    /// Before the first tick; both are simulation state a recording's rebuild must repeat
    /// ([`crate::Launch::campaign_skill`]).
    pub fn apply_campaign_skill(&mut self, scale: f32) {
        self.set_ai_tuning(oag_ai::Difficulty::tune_at_scale(
            scale,
            &oag_ai::Tuning::default(),
        ));
        self.set_finished_thrust_skill(scale);
    }

    /// Replaces the character one slot is flying, mid-race.
    ///
    /// **For measurement, exactly as [`Self::set_ai_tuning`] is**, and it exists
    /// because a lone-craft benchmark measures whichever pilot
    /// `oag_ai::pilot_for_slot` happened to hand slot 1 - the same one on every
    /// circuit, since the choice is a function of the race seed and the slot.
    /// A sweep that wanted to see what a *shy* pilot costs against an
    /// *aggressive* one therefore had no way to ask, and would have read one
    /// character's numbers as the field's.
    ///
    /// The pilot is taken as given: [`Race::start`] has already run the level's
    /// `Difficulty::temper` over the roster, so a caller sweeping tiers has to
    /// temper it too. It is not a difficulty setting and nothing in the game
    /// calls it.
    pub fn set_ai_pilot(&mut self, slot: usize, pilot: oag_ai::Pilot) {
        if let Some(entry) = Arc::make_mut(&mut self.ai_pilots).get_mut(slot) {
            *entry = pilot;
        }
    }

    /// Flies every opponent as `entry`, tempered by `difficulty` (and a score race's
    /// `crate::score_pace`) - a mod
    /// campaign event's pilot (ADR-0077), set once after [`Race::start`] and
    /// before the first tick. The pilot's digest replaces each opponent's in
    /// the world, so the state hash names the pilot as `start`'s own deal does.
    pub fn set_opponent_pilot(
        &mut self,
        entry: &crate::pilots::Entry,
        difficulty: oag_ai::Difficulty,
    ) {
        let tempered = crate::score_pace::ScorePace::temper_opponent(
            self.score_pace,
            difficulty,
            &entry.pilot,
        );
        for pilot in Arc::make_mut(&mut self.ai_pilots).iter_mut().skip(1) {
            *pilot = tempered;
        }
        let world = &mut self.world;
        for ship in 1..usize::from(world.ship_count) {
            if world.controllers.get(ship).is_some_and(|c| c.is_human()) {
                continue;
            }
            world.ships[ship].driver.pilot = entry.digest;
        }
        log::info!("pilots on the grid: every opponent flies {}", entry.name);
    }

    /// Tempers `pilot` by `skill` and assigns it to the player's slot, for
    /// `--autopilot-pilot`.
    ///
    /// The same temper [`Race::start`] runs over an opponent's roster entry,
    /// so naming `aggressive` here is the same character a grid slot could
    /// actually draw at that skill - not a stronger or weaker claim than the
    /// roster makes. `skill` is `--autopilot-skill`'s choice, or the race's
    /// own AI difficulty when that flag was not given; see
    /// [`Self::set_autopilot_tuning`] for the other half of that flag.
    pub fn set_autopilot_pilot(&mut self, pilot: oag_ai::Pilot, skill: oag_ai::Difficulty) {
        self.set_ai_pilot(0, skill.temper(&pilot));
        self.fly_our_autopilot("--autopilot-pilot");
    }

    /// Flies the player's autopilot on this project's driver
    /// ([`oag_ai::Driver`]) instead of the original's: the developer route
    /// the two flags that tune ours take, since the original's driver reads
    /// neither. Logged, because the autopilot otherwise flies the original
    /// on every title ([`Self::autopilot_controls`]).
    fn fly_our_autopilot(&mut self, flag: &str) {
        if !self.autopilot_ours {
            log::info!("autopilot: {flag} flies this project's driver, not the original's");
        }
        self.autopilot_ours = true;
    }

    /// Overrides the tuning [`Self::autopilot_controls`] flies with, for
    /// `--autopilot-skill` - independent of [`RaceSim::ai_tuning`], which stays
    /// the opponents' own.
    ///
    /// **Why this cannot reuse [`Self::set_ai_tuning`]:** that setter replaces
    /// the tuning for the *whole field*, so a race with opponents would have
    /// them match the flag too. `--autopilot-skill` exists to feel one skill's
    /// numbers against the field a real race deals, not to replace the
    /// field's own setting mid-race.
    pub fn set_autopilot_tuning(&mut self, tuning: oag_ai::Tuning) {
        self.autopilot_tuning = Some(tuning);
        self.fly_our_autopilot("--autopilot-skill");
    }

    /// Hands the player's craft to an opponent's driver, or takes it back.
    ///
    /// **A verification aid, and the same kind of thing `Options::opponents`
    /// is** - a switch that exists so something can be *checked* without a human
    /// at the keyboard, not a mode the original has. A race ends when the player
    /// crosses the line for the last time, and until this existed the only way
    /// to reach that state at all was to drive three laps by hand: no test could
    /// assert on a finished race, and no `--screenshot` could show one.
    ///
    /// It replaces the mapped input snapshot outright rather than blending with
    /// it, so a run under autopilot is a run nobody is steering. It is flown with
    /// the *player's* recovery, not the opponents', because it is still a person's
    /// craft going through [`Race::tick`]. That is the same net a human gets, which is what makes a
    /// measurement taken under it mean anything about a hand-driven lap.
    ///
    /// **Not the Autopilot pickup**, and the distinction is worth keeping:
    /// this is a switch a test and a `--screenshot` can flip, not a weapon
    /// with a timer. Both fly the same driver, the original's own player
    /// driver where the race's tables read ([`Self::autopilot_controls`]).
    ///
    /// # Turning it on seeds slot 0's driver, and has to
    ///
    /// `start.rs` seeds a `Driver` inside the *opponent* loop, so slot 0's is
    /// left at [`oag_ai::Driver::default`] with its line index at zero - and
    /// `Driver::drive` searches a 48-sample window around the last index, on
    /// purpose, so a driver that begins at sample zero when the grid is at
    /// sample 2,500 never finds itself and steers at the piece of circuit it
    /// thinks it is on. That is the same trap `start.rs` records paying for on
    /// eight of the disc's twelve circuits, and it is why this is a locate
    /// rather than a flag assignment.
    ///
    /// **Here rather than in `start.rs`**, deliberately: `driver.index` is
    /// inside the world snapshot and is hashed, so seeding slot 0 at spawn would
    /// move every ordinary race's determinism hash for the sake of a field
    /// nothing reads unless this flag is on. Written where the flag is, it moves
    /// nothing that is not already under it.
    ///
    /// The personality is left neutral - `Driver::default`'s seed is zero and
    /// `Personality::from_seed(0)` is explicitly the shared tuning - so the
    /// player's craft is flown by the baseline driver rather than by a character
    /// drawn for a slot the roster never dealt.
    pub fn set_autopilot(&mut self, on: bool) {
        self.autopilot = on;
        if on {
            for slot in 0..oag_gameplay::MAX_PLAYERS {
                if self.autopilot_flies(slot) {
                    self.locate_player_driver(slot);
                }
            }
        }
    }

    /// Gives slot 0 a driver of its own when it is flown by the AI.
    ///
    /// `Race::start` seeds a `Driver` for every opponent slot and none for
    /// slot 0, which has always been a person's. With a person in another slot
    /// and slot 0 set to `Ai`, [`Race::step_opponents`] drives slot 0 and its
    /// driver would still be [`oag_ai::Driver::default`]: the plain
    /// line-follower with its line index at zero, which steers at the piece of
    /// line it thinks it is on (the windowed-search trap
    /// [`Self::set_autopilot`] spells out). So the first tick that finds slot 0
    /// AI-flown and its driver untouched seeds one the way an opponent's is -
    /// a seed derived from the race seed and a slot number, the craft located
    /// on the line - here, not at spawn, because `driver.index` is hashed and
    /// seeding it at spawn would move every one-person race's hash. **Chosen,
    /// not measured:** the number is [`MAX_SHIPS`], past every grid slot, so
    /// slot 0's character never repeats an opponent's (slot 0 itself would
    /// give the seedless default), and the pilot stays the neutral
    /// [`oag_ai::Pilot::BALANCED`] `Race::start` leaves in `ai_pilots[0]`.
    pub(super) fn seed_vacated_driver(&mut self, slot: usize) {
        if slot != 0 || self.world.ships[0].driver != oag_ai::Driver::default() {
            return;
        }
        self.world.ships[0].driver = oag_ai::Driver::for_slot(self.race_seed, MAX_SHIPS as u32);
        self.locate_player_driver(0);
    }

    /// Puts slot `slot`'s driver where that craft actually is.
    ///
    /// Shared by the operator's flag above and by the **Autopilot pickup**,
    /// which arrives at any point on the circuit and so needs it more: a driver
    /// left at index zero steers at the piece of line it thinks it is on, for
    /// the windowed-search reason [`Self::set_autopilot`] spells out.
    pub(super) fn locate_player_driver(&mut self, slot: usize) {
        if self.racing_line.is_empty() {
            return;
        }
        let position = self.world.ships[slot].physics.body.position;
        let index = self
            .racing_line
            .nearest(position, 0, self.racing_line.len());
        let ring = self.racing_line.point(index).distance_squared(position);
        // A craft on a route's own samples is located on that route's line:
        // the ring's nearest point there can be another deck (Pulse
        // `05_Track`, 55 units above; `docs/gameplay/ai.md`).
        let route = self
            .nearest_route_sample(position)
            .filter(|&(_, _, distance)| distance < ring);
        match route {
            Some((route, at, _)) => self.seat_on_route_line(slot, route, at),
            None => {
                let ship = &mut self.world.ships[slot];
                ship.driver.index = u32::try_from(index).unwrap_or(0);
                // Located on the ring, so it is on the ring. See
                // `oag_ai::branch::Branching::on_ring`.
                ship.driver.branching = ship.driver.branching.on_ring();
            }
        }
    }

    /// Puts slot `slot`'s driver on the line of the course's route `course_route` (its
    /// index in `Course::routes`), at the line's sample nearest the craft. Nothing for a
    /// route the AI has no line for.
    pub(super) fn seat_on_route(&mut self, slot: usize, course_route: usize) {
        let position = self.world.ships[slot].physics.body.position;
        let found = self
            .routes
            .iter()
            .enumerate()
            .find(|(_, r)| r.course_route == course_route)
            .and_then(|(k, r)| {
                Some((
                    u16::try_from(k + 1).ok()?,
                    r.nearest_own_sample(position)?.0,
                ))
            });
        if let Some((route, at)) = found {
            self.seat_on_route_line(slot, route, at);
        }
    }

    /// Slot `slot`'s driver at sample `at` of route line `route` (`k + 1`).
    fn seat_on_route_line(&mut self, slot: usize, route: u16, at: usize) {
        let ship = &mut self.world.ships[slot];
        ship.driver.index = u32::try_from(at).unwrap_or(0);
        ship.driver.branching =
            self.routes[usize::from(route) - 1].entered(ship.driver.branching, route);
    }

    /// Whether slot `slot` is being flown for its person this tick, by any of
    /// four routes.
    ///
    /// The operator's `--autopilot` and the pickup are deliberately separate
    /// facts joined here rather than one flag: the first is a verification aid
    /// that runs a whole race, the second is a weapon with a timer, and a test
    /// that sets one must not silently spend the other. The third is a
    /// Disruptor's two Autopilot effects, which hand the craft to its driver
    /// for their `time` at a scaled thrust - see
    /// `oag_weapons::disruption::Disruption::autopilot_thrust_scale`.
    ///
    /// **The fourth is the finish line.** Once the player has crossed it for the
    /// last time the original stops reading the pad and flies the craft itself
    /// for as long as the race stays up behind the end-race panels - measured
    /// on PPSSPP, three runs, with no input held at all: the craft kept
    /// lapping the circuit for the 35 s logged. See
    /// `docs/gameplay/after-the-finish.md`. The same driver as the other three
    /// routes, as the AI obeys player physics,
    /// with its thrust capped at the original's own post-finish law - see
    /// `race::finished_thrust`.
    #[must_use]
    pub fn flown_for_the_player(&self, slot: usize) -> bool {
        self.autopilot_flies(slot)
            || self.world.ships[slot].standing.finished()
            || self.world.ships[slot].autopilot_timer > 0.0
            || self.world.ships[slot]
                .disruption
                .autopilot_thrust_scale()
                .is_some()
    }

    /// Whether the operator's `--autopilot` flies `slot`: the primary slot, and
    /// in a split screen every other **local** seat too, because a verification
    /// aid that flew one of two people would never let the second finish (the
    /// race ends when every person has). A remote slot is somebody else's craft
    /// and is never taken. With one person this is `slot == primary`, as it was.
    pub(super) fn autopilot_flies(&self, slot: usize) -> bool {
        self.autopilot
            && (slot == self.world.primary_slot()
                || (slot < oag_gameplay::MAX_PLAYERS
                    && self.world.controllers[slot] == oag_gameplay::Controller::Local
                    && self.world.person_flown(slot)))
    }
}

impl SimRace {
    /// Counts the Autopilot pickup down and lets go of the craft at zero.
    ///
    /// `Autopilot_Update` (`0x08861404`), ported: subtract `dt`, raise the
    /// `disengaging` announcer on the tick the remainder crosses one second,
    /// and stop at zero. See
    /// `docs/ghidra/functions/psp-pulse-usa/autopilot.md`.
    ///
    /// **The original keeps last tick's value in `craft+0x144` and this does
    /// not need to.** That field exists only to make the warning an edge, and
    /// with a fixed timestep the previous value *is* `timer + dt` exactly -
    /// ADR-0007. A cancel is the one place that breaks it, because it zeroes the
    /// timer between two updates; [`Race::spend_pickup_under_autopilot`] raises
    /// the warning itself there. One consequence is recorded rather than hidden: a pickup armed
    /// with less than a second on it would fire the warning on the original's
    /// first tick and not here, because there is no stale previous value to
    /// cross. No authored `<Weapon type="Autopilot"><Stats time>` is anywhere
    /// near that short.
    pub(super) fn tick_autopilot(&mut self, slot: usize) {
        let timer = self.sim.world.ships[slot].autopilot_timer;
        if timer <= 0.0 {
            return;
        }
        let now = timer - self.sim.dt;
        self.sim.world.ships[slot].autopilot_timer = now.max(0.0);
        if now <= 0.0 {
            self.sim.world.ships[slot].handback = false;
        }
        if now < AUTOPILOT_WARNING_SECONDS && timer > AUTOPILOT_WARNING_SECONDS {
            self.raise_disengaging(slot);
        }
    }

    /// The announcer's `disengaging` call for `slot`'s Autopilot.
    ///
    /// The announcer speaks to a person; an opponent's stint is silent, and so is
    /// another machine's person's: the call is dry, so it would be in this ear.
    fn raise_disengaging(&mut self, slot: usize) {
        if self.sim.world.person_flown(slot) && self.heard_here(slot) {
            self.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                oag_gameplay::cue::Cue::Disengaging,
                slot,
            ));
        }
    }
}

impl Race {
    /// A fire or absorb press while `slot`'s Autopilot pickup runs.
    ///
    /// **Absorb cancels it, fire does nothing.** The driver flies the craft, and
    /// `Ship_UpdateCraft` copies only the pad record's absorb byte into the
    /// driver's record, so the player's fire never reaches `Ship_FireHeldWeapon`
    /// and the absorb reaches `Ship_AbsorbHeldPickup` (`0x08844ec4`), which tests
    /// the running bit before it reads the slot: it stores `0.0` to the timer and
    /// skips the whole absorb switch. A held pickup is therefore neither paid out
    /// nor spent, and the empty slot every stint is in does not stop it. The craft
    /// goes back to its pilot on the next tick: the controls are chosen before the
    /// weapon step, as the original's craft update runs before its weapon update.
    /// Pulse live on PPSSPP (confidence 95 for the cancel, 92 for the fire
    /// suppression), HD static; see
    /// `docs/ghidra/functions/psp-pulse-usa/autopilot.md`, "Absorb cancels it,
    /// fire does not, and no corner holds it". [`oag_title::weapons::Weapons::autopilot_absorb_cancels`]
    /// says which titles cancel; Pure's executable has no cancel at all, and a press
    /// there does nothing.
    ///
    /// **A held Autopilot is not fired into a running one** (`Ship_FireHeldWeapon`
    /// refuses held id `6` with the bit set, `0x08844b44`): the same suppression,
    /// not a guard of its own, so the pickup stays held and the timer runs on.
    ///
    /// In an Eliminator a held pickup is first requested as a fire - the Shield
    /// there - and the same cancel follows ([`Self::eliminator_absorb`]).
    ///
    /// **The `disengaging` call is a static inference, confidence 85:**
    /// `Autopilot_Update` runs on the next dispatch with the timer at `-dt` and
    /// `craft+0x144` still holding last frame's value, so with more than a second
    /// left the original's `now < 1.0 && previous > 1.0` edge is crossed. It is
    /// raised here, a tick before the original's, and has not been heard live.
    pub(super) fn spend_pickup_under_autopilot(&mut self, slot: usize, absorb: bool) {
        let handback = self.core.sim.world.ships[slot].handback;
        // A hand-back is cancellable on every title, whatever its Autopilot pickup does.
        if !absorb || !(self.core.sim.autopilot_absorb_cancels || handback) {
            return;
        }
        let ship = &self.core.sim.world.ships[slot];
        if !self.core.sim.world.mode().pickups_absorb() && !ship.pickup.is_empty() && !ship.handback
        {
            self.eliminator_absorb(slot);
        }
        let left = self.core.sim.world.ships[slot].autopilot_timer;
        self.core.sim.world.ships[slot].autopilot_timer = 0.0;
        self.core.sim.world.ships[slot].handback = false;
        if left > AUTOPILOT_WARNING_SECONDS {
            self.core.raise_disengaging(slot);
        }
    }
}

impl RaceSim {
    /// Whether the player's craft is being driven for them.
    #[must_use]
    pub fn autopilot(&self) -> bool {
        self.autopilot
    }
}

impl SimRace {
    /// What the player's own driver would ask of `slot`'s craft now, with the
    /// simulation left exactly as it was.
    ///
    /// A verification aid for a network client that flies itself (`--net-bot`): the
    /// driver's answer becomes that client's input, so it reaches the server as an
    /// `InputSnapshot` like a pad's, rather than as `--autopilot`, which flies the
    /// craft inside the tick where the server never sees it. The driver keeps
    /// state, which is hashed world state, so the caller keeps this driver's
    /// (`driver`, located on the racing line on the first call) and the whole
    /// simulation is put back after asking.
    pub fn autopilot_wants(
        &mut self,
        slot: usize,
        driver: &mut Option<oag_ai::Driver>,
    ) -> oag_physics::ShipControls {
        let kept = self.sim.clone();
        match driver {
            Some(own) => self.sim.world.ships[slot].driver = *own,
            None => self.sim.locate_player_driver(slot),
        }
        // This project's driver: the original's keeps state outside the
        // world, which the restore below would reset every call.
        let wants = self.sim.our_autopilot_controls(slot);
        *driver = Some(self.sim.world.ships[slot].driver);
        self.sim = kept;
        wants
    }
}

impl RaceSim {
    /// What the player's own driver wants this tick: the original's
    /// ([`Self::original_autopilot_controls`]) on every title whose AI tables
    /// read, whatever the opponents fly, else this project's
    /// ([`Self::our_autopilot_controls`]). The original hands the player's
    /// craft to an AI driver of its own (`"autopilot input"`), the opponents'
    /// `Ai_Update` with the player's branches: lane `0`, thrust `100`, the
    /// rail kept through contact. See `oag_ai::original::Autopilot`.
    pub(super) fn autopilot_controls(&mut self, slot: usize) -> oag_physics::ShipControls {
        if !self.autopilot_ours
            && let Some(controls) = self.original_autopilot_controls(slot, true)
        {
            return controls;
        }
        self.our_autopilot_controls(slot)
    }

    /// The original's autopilot for `slot`, its rail write queued for the
    /// step; `None` where the race has no original tables or the craft cannot
    /// place itself on the track.
    ///
    /// `relocate` searches the whole line for a cold stint, for a person's
    /// craft whose driver was not following it. An opponent's driver already
    /// is, and on a branch the whole-line search lands it on the ring.
    fn original_autopilot_controls(
        &mut self,
        slot: usize,
        relocate: bool,
    ) -> Option<oag_physics::ShipControls> {
        if self.original_tables.is_none() || self.racing_line.is_empty() {
            return None;
        }
        if self.world.ships[slot].physics.craft_state != oag_physics::CraftState::Racing {
            self.release_autopilot(slot);
            return Some(oag_physics::ShipControls::default());
        }
        // A stint that starts mid-race finds the craft wherever it is, for
        // the windowed-search reason `Self::set_autopilot` gives.
        if relocate
            && self.autopilots[slot]
                .as_ref()
                .is_none_or(|autopilot| autopilot.is_cold())
        {
            self.locate_player_driver(slot);
        }
        self.steer_branching(slot, true);
        let ship = &mut self.world.ships[slot];
        let position = ship.physics.body.position;
        let route = ship.driver.branching.route;
        // This project's driver only locates the craft on the line, as for an
        // original opponent: the original's reads its own sample through it.
        ship.driver.locate(
            super::routes::line_for(&self.routes, &self.racing_line, route),
            position,
        );
        let output = self.drive_original_autopilot(slot)?;
        self.autopilot_rail[slot] = output.rail;
        Some(output.controls)
    }

    /// The craft went back to its pilot: the next autopilot stint starts
    /// warm again, and no rail write is left queued.
    pub(super) fn release_autopilot(&mut self, slot: usize) {
        if let Some(autopilot) = self.autopilots.get_mut(slot).and_then(Option::as_mut) {
            autopilot.release();
        }
        if let Some(rail) = self.autopilot_rail.get_mut(slot) {
            *rail = None;
        }
    }

    /// Lets an opponent on this project's driver fly the original's player
    /// driver while it holds an Autopilot ([`Self::engage_opponent_autopilot`]),
    /// where it otherwise absorbs the pickup. A race starts with the title's
    /// per-class rule (`oag_title::RaceDefaults::opponent_autopilot`: on at
    /// VENOM and FLASH, chosen); this overrides it, for the paired-fork sweep. It
    /// speeds an opponent up in every cell measured, and at PHANTOM it also
    /// hits more walls and, on HD, gets rescued more (`docs/gameplay/ai.md`,
    /// "An opponent's Autopilot, wired below PHANTOM").
    pub fn set_opponent_autopilot(&mut self, on: bool) {
        self.opponent_autopilot = on;
    }

    /// Hands opponent `slot` to the original's player driver for the
    /// authored Autopilot `time`, as `Autopilot_Fire` arms the player's.
    /// Returns whether it did: the switch is on, the table authors an
    /// Autopilot, and the slot is an opponent.
    pub fn engage_opponent_autopilot(&mut self, slot: usize) -> bool {
        // The original's own field never fires it outside an Eliminator
        // (`WeaponAi_Update`'s default arm): it keeps the absorb.
        if !self.opponent_autopilot || self.world.person_flown(slot) || self.original_ai_active() {
            return false;
        }
        let Some(time) = self
            .weapons
            .as_deref()
            .and_then(|weapons| weapons.simple(oag_tables::weapons::Weapon::Autopilot))
            .map(|simple| simple.time)
        else {
            return false;
        };
        self.world.ships[slot].autopilot_timer = time;
        true
    }

    /// The original's autopilot for an opponent holding one under
    /// [`Self::set_opponent_autopilot`], with its rail write; `None` when it
    /// holds none (its stint released) or the original cannot fly it.
    pub(super) fn opponent_autopilot_controls(
        &mut self,
        slot: usize,
    ) -> Option<(
        oag_physics::ShipControls,
        Option<oag_ai::original::RailCorrection>,
    )> {
        if !self.opponent_autopilot {
            return None;
        }
        let route = self.world.ships[slot].driver.branching.route;
        let line = super::routes::line_for(&self.routes, &self.racing_line, route);
        // A jump's run-up is flown by this project's driver, which takes it
        // at the plan's clearing speed: chosen, `docs/gameplay/ai.md`.
        if self.world.ships[slot].autopilot_timer <= 0.0
            || self.world.ships[slot].driver.on_run_up(line)
        {
            self.release_autopilot(slot);
            return None;
        }
        let controls = self.original_autopilot_controls(slot, false)?;
        Some((controls, self.autopilot_rail[slot].take()))
    }

    /// The wall counters for `slot` after its step: bookkeeping outside
    /// `state_hash`, for opponents and the player alike. See
    /// [`RaceSim::wall_contact_ticks`]; `was_racing` is the craft's state
    /// before the step, so a wreck accrues nothing. Also where a simulation mod's
    /// `wall-contact` event is raised, which *is* hashed state when a module runs
    /// ([`crate::extensions`]).
    pub(super) fn count_wall_contact(
        &mut self,
        slot: usize,
        was_racing: bool,
        wall: &oag_physics::wall::WallResponse,
        damage_rules: oag_physics::damage::DamageRules,
    ) {
        if !was_racing {
            return;
        }
        self.wall_racing_ticks[slot] += 1;
        if wall.contacts > wall.floor_contacts {
            self.wall_contact_ticks[slot] += 1;
            self.extensions.wall_contact(slot);
            if wall.impact {
                self.wall_inbound_ticks[slot] += 1;
            }
            self.wall_damage[slot] +=
                oag_physics::damage::contact_damage(wall.impulse_sum, damage_rules);
        }
    }

    /// What this project's driver wants of the player's craft this tick.
    ///
    /// The opponents' path exactly - the same line, the same pilot slot and
    /// the same view of the field - through slot 0's own [`oag_ai::Driver`],
    /// which is on the ship like everyone else's and so inside the world
    /// snapshot. A wrecked craft is released rather than driven, for the
    /// reason [`Race::step_opponents`] gives.
    ///
    /// **The tuning is the one exception.** [`RaceSim::autopilot_tuning`], not
    /// [`RaceSim::ai_tuning`], when `--autopilot-skill` set it - see
    /// [`Self::set_autopilot_tuning`] for why the two stay apart.
    pub(super) fn our_autopilot_controls(&mut self, slot: usize) -> oag_physics::ShipControls {
        self.steer_branching(slot, false);
        let places = self.places();
        let field = self.field_for(slot, &places);
        let pilot = self.ai_pilots[slot];
        let tuning = self.autopilot_tuning.unwrap_or(self.ai_tuning);
        let ship = &mut self.world.ships[slot];
        if ship.physics.craft_state != oag_physics::CraftState::Racing {
            return oag_physics::ShipControls::default();
        }
        // The player's own hull, the same way an opponent gets its own. See
        // `oag_ai::pace::hull_yaw_ceiling`.
        let yaw_ceiling = oag_ai::hull_yaw_ceiling(&ship.handling, &ship.physics.body);
        let route = ship.driver.branching.route;
        ship.driver.drive(
            &ship.physics,
            &oag_ai::Context {
                line: super::routes::line_for(&self.routes, &self.racing_line, route),
                tuning: &tuning,
                pilot: &pilot,
                field: &field,
                yaw_ceiling: Some(yaw_ceiling),
                air_trim: oag_ai::air_trim(&ship.handling, ship.physics.air_pitch_bias),
                pack_lead: None,
                plan: super::routes::plan_for(
                    &self.routes,
                    self.speed_plan.as_deref(),
                    super::speed_plan::hull_of(&self.hull_plans, self.ship_plan[slot]),
                    route,
                ),
            },
        )
    }

    /// The line the opponents' drivers follow, index-parallel to
    /// [`RaceSim::ai_order`] rather than to [`RaceSim::spline`].
    ///
    /// Read-only, and it exists so a test can ask the question that matters
    /// when an opponent misbehaves: *is the craft where its driver believes it
    /// is?* Comparing a ship's position against `point(driver.index)` separates
    /// a driver that has lost its place on the line from one that is simply
    /// driving badly, and those two have nothing in common as bugs.
    #[must_use]
    pub fn racing_line(&self) -> &oag_ai::Line {
        &self.racing_line
    }

    /// The spline sample a driver's index stands on.
    ///
    /// **`driver.index` is an index into the racing line, not into the sample
    /// table**, and on the three circuits where those differ using one as the
    /// other reads a sample from the wrong side of the track. Wraps, because the
    /// line is a closed ring and the caller that wants the *next* sample is
    /// asking a lap question rather than a table question - `ai_order[i + 1]`,
    /// never `ai_order[i] + 1`, which at the end of a path is a different place
    /// entirely.
    #[must_use]
    pub fn ai_sample(&self, ai_index: usize) -> Option<&Sample> {
        self.sample_index_of(ai_index)
            .and_then(|index| self.spline.sample(index))
    }

    /// The same lookup, as an index into [`RaceSim::spline`].
    ///
    /// For the one caller that needs the number rather than the sample:
    /// [`Race::respawn`] takes a *sample* index, because the player reaches it
    /// from `Spline::nearest` and an opponent from its driver, and a single
    /// parameter carrying two index spaces depending on the caller is the bug
    /// this pair of accessors exists to make impossible to write.
    ///
    /// [`Self::ai_sample_index`] is the public half, for a diagnostic that
    /// needs the number rather than the sample.
    pub(super) fn sample_index_of(&self, ai_index: usize) -> Option<usize> {
        if self.ai_order.is_empty() {
            return None;
        }
        Some(self.ai_order[ai_index % self.ai_order.len()] as usize)
    }

    /// Which spline sample a racing-line index maps to.
    ///
    /// Public because `ai_order` being a *permutation* rather than the identity
    /// is itself a failure mode - the path-order splice that put craft off the
    /// track on three circuits - and a diagnostic that cannot read it cannot
    /// tell a spliced racing line from a merely unsupported one.
    #[must_use]
    pub fn ai_sample_index(&self, ai_index: usize) -> Option<usize> {
        self.sample_index_of(ai_index)
    }
}

impl Race {
    /// Drives and steps every craft that is not the player's.
    ///
    /// Slot order, and only slot order: iteration here feeds simulation state, so
    /// it must be something that cannot vary between runs. See
    /// `docs/architecture/determinism.md`.
    ///
    /// Each craft gets **its own** `Environment`, built from the sample its own
    /// driver is standing on. That is what the old "they do not move" comment
    /// meant by an opponent stepped with the player's environment reading the
    /// player's track sample: the hover probes and the magstrip hold both take
    /// their surface from it, so sharing one would fly seven craft against the
    /// player's piece of track.
    ///
    /// **What an opponent gets**, since this list was four items shorter than the
    /// truth for long enough to mislead: pads of both classes, a standing that
    /// counts *and times* its laps, an `Exhaust`, a livery, a pickup it can spend
    /// ([`Self::spend_opponent_pickup`]), a target for what it fires
    /// (`RaceSim::opponent_decides`), and two ways of being put back - the
    /// authored reset volumes and, below, the two dwell counters for a craft that
    /// has left the circuit or stopped on it.
    ///
    /// **What it still does not get**: reaction latency, and adaptation between
    /// races - which was blocked on per-craft lap times and is not any more.
    pub(super) fn step_opponents(&mut self) {
        let damage_rules = self.core.sim.damage_rules();
        // Once for the whole grid: every craft's view needs the same ordering.
        let places = self.core.places();
        // The campaign's original field, when on: its round robin advances
        // once a tick before any driver, as `AiManager_Update` does.
        let lane_slot = self.core.sim.original_ai_begin_tick();
        let pack_leads = self.core.sim.banded_pack_leads();
        #[cfg(feature = "view")]
        self.view.clear_field_walls();
        for slot in 0..self.core.sim.world.ship_count as usize {
            // A craft a person flies is stepped by `Race::tick`'s player step,
            // not here. With one person in slot 0 this skips slot 0, which the
            // loop used to start past.
            // A craft in a transit is out of the world and not stepped (`crate::transit`).
            if !self.core.sim.world.ships[slot].in_world()
                || self.core.sim.world.person_flown(slot)
                || self.core.sim.wreck_left_world(slot)
            {
                continue;
            }
            self.core.sim.seed_vacated_driver(slot);

            // **A wrecked opponent stops driving, and is still stepped.** A single
            // race runs with `Damage` on - see `oag_gameplay::damage_rules` - so
            // an opponent grinding a wall empties its pool exactly as the player
            // does, and `oag_physics::step` will keep integrating whatever it is
            // handed. Left driving, it would be a wreck holding full throttle
            // round the circuit, which is worse than the parked hulls this
            // replaced. Released rather than skipped, because
            // `damage::advance_state` runs *inside* the step and the destroyed
            // sequence has to finish.
            //
            // What happens next is `Race::tick_destroyed_craft`'s: in the
            // Eliminator the craft is put back on the line with a full pool
            // after state 8's wait; anywhere else it stays a wreck, as the
            // original's state 6 does (measured live). See
            // `oag_physics::damage::CraftState` and `crate::eliminator`.
            let pilot = self.core.sim.ai_pilots[slot];
            let field = self.core.sim.field_for(slot, &places);
            self.core.sim.steer_branching(slot, false);
            let ship = &mut self.core.sim.world.ships[slot];
            let route = ship.driver.branching.route;
            let handling = ship.handling;
            let position = ship.physics.body.position;
            // Captured before `oag_physics::step`, because `damage::advance_state`
            // runs *inside* it: the wall counters below must not charge a craft
            // for the tick it was wrecked on, nor for the thousands after.
            let was_racing = ship.physics.craft_state == oag_physics::CraftState::Racing;
            let mut rail = None;
            let flown = if was_racing && lane_slot.is_none() {
                self.core.sim.opponent_autopilot_controls(slot)
            } else {
                None
            };
            let ship = &mut self.core.sim.world.ships[slot];
            let mut controls = if let Some((controls, flown_rail)) = flown {
                // Kept warm for the handover and for the weapon rolls, as
                // under the original field below.
                ship.driver.attend(&oag_ai::Context::with_field(
                    super::routes::line_for(
                        &self.core.sim.routes,
                        &self.core.sim.racing_line,
                        route,
                    ),
                    &self.core.sim.ai_tuning,
                    &pilot,
                    &field,
                ));
                rail = flown_rail;
                controls
            } else if was_racing && let Some(lane_slot) = lane_slot {
                // The original's own opponent (`crate::original_ai`): this
                // project's driver only locates the craft on the line, which
                // still decides its hover surface below and its respawn.
                let line = super::routes::line_for(
                    &self.core.sim.routes,
                    &self.core.sim.racing_line,
                    route,
                );
                ship.driver.locate(line, position);
                // The weapon gates still read this driver's noise and what
                // it noticed; `Driver::attend` keeps them moving.
                ship.driver.attend(&oag_ai::Context {
                    line,
                    tuning: &self.core.sim.ai_tuning,
                    pilot: &pilot,
                    field: &field,
                    yaw_ceiling: None,
                    air_trim: 0.0,
                    pack_lead: None,
                    plan: None,
                });
                let output = self.core.sim.drive_original(slot, lane_slot, &places);
                rail = output.and_then(|output| output.rail);
                output.map_or_else(oag_physics::ShipControls::default, |output| output.controls)
            } else if was_racing {
                ship.driver.drive(
                    &ship.physics,
                    &oag_ai::Context {
                        air_trim: oag_ai::air_trim(&handling, ship.physics.air_pitch_bias),
                        pack_lead: pack_leads[slot],
                        line: super::routes::line_for(
                            &self.core.sim.routes,
                            &self.core.sim.racing_line,
                            route,
                        ),
                        tuning: &self.core.sim.ai_tuning,
                        pilot: &pilot,
                        field: &field,
                        // **This craft's own hull, not the field's average.**
                        // `<Turning amount>` is authored per team and spans
                        // 1.30 to 1.80 over the disc's eight, so a grid of
                        // eight teams is eight different yaw ceilings and one
                        // global belief was wrong for all of them. See
                        // `oag_ai::hull_yaw_ceiling`.
                        yaw_ceiling: Some(oag_ai::hull_yaw_ceiling(&handling, &ship.physics.body)),
                        plan: super::routes::plan_for(
                            &self.core.sim.routes,
                            self.core.sim.speed_plan.as_deref(),
                            super::speed_plan::hull_of(
                                &self.core.sim.hull_plans,
                                self.core.sim.ship_plan[slot],
                            ),
                            route,
                        ),
                    },
                )
            } else {
                oag_physics::ShipControls::default()
            };
            // The same start-line hold the player gets in `Race::tick` - see
            // `RaceState::thrust_gated`. Without this an opponent storms off the
            // line the instant the race loads while the player is still held for
            // the "3, 2, 1, go" countdown, which is not a driving skill gap, just
            // an ungated AI path.
            if RaceState::thrust_gated(self.core.sim.world.tick) {
                controls.thrust = 0.0;
            }
            // An Eliminator leader waits for the pack; only ever a reduction.
            controls.thrust *= self.core.sim.eliminator_pack_scale(slot);
            // An opponent under a Disruptor: always AI-driven, so the Stall
            // passes it by and the rest apply. See `RaceSim::disrupted_controls`.
            controls = self.core.sim.disrupted_controls(slot, controls, true);
            // A person's seat whose link has dropped crawls round: the driver in their
            // place must never be a shortcut (`Race::set_away`).
            let away = self.core.sim.world.controllers[slot] == oag_gameplay::Controller::Away;
            if away {
                controls.thrust = controls.thrust.min(AWAY_THRUST);
            }

            // The pads, measured from where the craft starts the tick, exactly as
            // slot 0's are. Both classes: a speed pad boosts an opponent and a
            // weapon pad hands it a pickup.
            let (moved, sweep) = self.pad_sweep(slot, position);
            let pad_hit = self.test_speedup_pads(slot, position, moved, &sweep);
            if !away {
                self.core.test_weapon_pads(slot, position, moved, &sweep);
            }
            self.core
                .sim
                .extensions
                .test_triggers(slot, &sweep, self.core.sim.world.tick);
            if !away {
                self.spend_opponent_pickup(slot, &controls, &field);
            }

            // The driver just located itself, and the line is index-parallel to
            // `ai_order`, so this costs a lookup rather than a search.
            let index = self.core.sim.world.ships[slot].driver.index as usize;
            let track_sample = self
                .core
                .sim
                .ai_sample_for(slot, index)
                .map(Spline::track_sample);
            self.core.sim.record_track_up(slot, track_sample);
            let track_sample_next = self
                .core
                .sim
                .ai_sample_for(slot, index + 1)
                .map(Spline::track_sample)
                .or(track_sample);
            // The beam's one-shot throttle, consumed here exactly as slot
            // 0's is above - a beam locks onto an opponent as readily as onto
            // the player.
            let thrust_scale = std::mem::replace(
                &mut self.core.sim.world.ships[slot].pending_thrust_scale,
                1.0,
            );
            let extension_thrust = self.core.sim.extensions.take_boost(slot);
            let env = Environment {
                track_sample,
                track_sample_next,
                thrust_scale,
                extension_thrust,
                // **The same pads the player crosses.** Measured from the
                // position the tick started at and swept to where the craft is
                // now, exactly as slot 0's are - see `Race::pad_sweep`. Without
                // this an opponent is the only thing on the circuit that a speed
                // pad does not touch, and the field falls away from a player who
                // uses them.
                pad_hit,
                class_gravity_scale: self.core.sim.class_gravity_scale,
                class_gravity_term: self.core.sim.class_gravity_term,
                laws: self.core.sim.physics_laws,
                start_boost: self.core.sim.field_start_boost,
                damage_rules,
                destroy_sequence: self.core.sim.destroy_sequence(),
                barrel_rolls: self.core.sim.barrel_rolls,
                ..Environment::default()
            };
            // `Ai_SnapToLane`'s body write: inside the AI update, one of which
            // runs per world step (measured: the round-robin counter read +1
            // at each of 40 consecutive `Body_StepWorld` entries), so between
            // this tick's controls and its step.
            if let Some(rail) = rail {
                oag_physics::rail::apply(
                    &mut self.core.sim.world.ships[slot].physics.body,
                    rail.velocity,
                    rail.position,
                );
            }
            let evaluated = oag_physics::step(
                &mut self.core.sim.world.ships[slot].physics,
                &controls,
                &handling,
                &env,
                &*self.core.sim.collision,
                self.core.sim.dt,
            );
            #[cfg(feature = "view")]
            if self.draws() {
                self.view.note_field_wall(slot, evaluated.wall);
            }
            let reset_hit = self.core.sim.reset_zone_contact(slot, &env, position);
            let reset_contact = reset_hit.is_some();
            #[cfg(feature = "view")]
            if self.draws() {
                let point = reset_hit.map(|contact| contact.point);
                self.view.floor_sparks.note(
                    slot,
                    &self.core.sim.world.ships[slot],
                    &evaluated.wall,
                    point,
                    self.view.hit_sparks.dispatch_anchors(slot),
                );
            }
            let eliminator_route = self.core.sim.eliminator_route();
            let cage = oag_gameplay::cage::pass(
                self.core.sim.spline.cage(),
                &mut self.core.sim.world.ships[slot].physics,
                &handling,
                &evaluated.wall,
                eliminator_route,
            );
            self.core.sim.cage_reset[slot] = cage.reset;
            #[cfg(feature = "view")]
            self.core.lending_cues(|core, cues| {
                crate::stage::stage!(self).throw_cage_sparks(core, cues, slot, &cage)
            });
            self.core.sim.lay_crumb(
                slot,
                self.core
                    .sim
                    .ai_sample_for(slot, index)
                    .map(|sample| sample.flags),
            );
            if lane_slot.is_some() {
                self.core.sim.original_ai_contacts(slot, &evaluated.wall);
            }
            // **An opponent's hull sounds too**, on its own 0.8-second re-arm
            // and off its own emitter, silent under its running Shield as the
            // player's is.
            let shielded = self.core.sim.world.ships[slot].physics.shield_pickup_timer > 0.0;
            self.core
                .sim
                .raise_wall_cue(slot, &evaluated.wall, shielded);
            // The wall counters, on the same footing as the roll ones below:
            // bookkeeping, outside `state_hash`, and the only thing in this
            // project that can see the standard an Ace is held to - lapping
            // without touching a wall. `contacts` rather than
            // `ShipState::wall_contact_prev` because the latter is the
            // *inbound* test and a grind is not inbound; `impulse_sum` rather
            // than a shield delta because the pool also moves for rolls and
            // pads. See `RaceSim::wall_contact_ticks` for both arguments.
            //
            // **Gated on the craft still racing, and that gate is the whole
            // difference between a measurement and a fiction.** A wrecked
            // opponent is released rather than skipped - see the comment at the
            // top of this loop - so `oag_physics::step` keeps integrating it and
            // a hull settled against a wall accumulates contact ticks and
            // charged damage for the rest of the run, at a frozen
            // `driver.index`. Ungated, `10_Track` at PHANTOM read 7,157 contact
            // ticks against 328 before a tuning change that *halved* what the
            // walls charged it, and `07_Track` charged 122.05 against a pool of
            // 95.00. Both are the wreck, not the driving.
            self.core
                .sim
                .count_wall_contact(slot, was_racing, &evaluated.wall, damage_rules);
            // Bookkeeping for the deviation, not state the race reads back: our
            // opponents barrel-roll and the original's never do, so what an
            // opponent spends on them has to be countable on the disc's own
            // circuits. `arm` charges `roll_cost` percent of the pool, which is
            // what makes the cost derivable rather than measured off a shield
            // that a wall may also have moved this tick.
            if evaluated.roll_armed {
                self.core.sim.rolls_armed[slot] += 1;
                self.core.sim.rolls_spent[slot] +=
                    handling.roll_cost * 0.01 * handling.dimensions.shield;
            }
            // The same shell bulge slot 0 gets in `tick`, on an opponent's
            // raised Shield (`oag_ai::weapon_ai::Setup::Shield`).
            #[cfg(feature = "view")]
            if evaluated.shield.absorbed {
                crate::stage::stage!(self).shield_hit(&self.core, slot);
            }
            // **The same recovery the player gets**, and it is not a nicety.
            // Without it an opponent that leaves the geometry keeps going: the
            // solo benchmark measured craft receding from the track at racing
            // speed, 1,500 units per ten seconds, for the rest of the race.
            // Seven of the disc's twelve circuits never saw a completed lap for
            // this reason, and it read as a driving fault rather than as a
            // missing mechanism.
            //
            // Same `env` and same pre-step position the force law just ran with,
            // for the reason `reset_zone_touched` gives, and `index` is the
            // sample the craft was on before the step - the last place it is
            // known to have been on the track. Mapped out of the driver's index
            // space, because [`Self::respawn`] speaks the sample table's.
            let last_good = self.core.sim.sample_index_of(index);
            self.core.sim.respawn_cooldown[slot] =
                self.core.sim.respawn_cooldown[slot].saturating_sub(1);
            // Unconditionally, and before the `||` could skip it: **both** dwell
            // counters have to see every tick or a craft banks time it never
            // spent away. Two `let`s rather than two terms of the `if`, because
            // `||` short-circuits and the second counter would then only advance
            // on ticks the first one happened not to fire.
            let beneath = self.core.sim.beneath_too_long(slot);
            let stalled = self.core.sim.stalled(slot);
            // **Not a wreck.** A destroyed craft is coasting by definition, so
            // the stall dwell would fire on it and `Race::respawn` - whose
            // `place_at` rebuilds the physics state - would put it back on
            // the line as a *racing* craft with an empty pool, three
            // seconds before `Race::tick_destroyed_craft` brings it back
            // properly. That is what used to happen, and it is why the
            // clean-lap gate never saw those deaths. The dwells still count,
            // so a craft that comes back stalled is rescued on time.
            let alive = self.core.sim.world.ships[slot].physics.craft_state
                == oag_physics::CraftState::Racing;
            let reset = self.core.sim.reset_zone_touched(slot, reset_contact);
            let airborne = self.core.sim.airborne_too_long(slot);
            let located = self.core.sim.located_sample_of(slot, index);
            let distant = self.core.sim.far_from_the_sample(slot, located);
            let cage = std::mem::take(&mut self.core.sim.cage_reset[slot])
                && self.core.sim.armed(slot, self.core.sim.reset_triggers.cage);
            if alive && (beneath || stalled || airborne || distant || reset || cage) {
                let cause = if beneath {
                    respawn::RespawnCause::Beneath
                } else if stalled {
                    respawn::RespawnCause::Stalled
                } else if airborne {
                    respawn::RespawnCause::Airborne
                } else if distant {
                    respawn::RespawnCause::Distance
                } else if cage {
                    respawn::RespawnCause::Cage
                } else {
                    respawn::RespawnCause::ResetZone
                };
                self.core.sim.last_respawn_cause[slot] = Some(cause);
                // The two triggers the original has go through its reset
                // state's relocation; this project's own dwells keep theirs.
                if cause.is_the_originals() {
                    self.reset(slot, last_good);
                } else {
                    self.respawn(slot, last_good);
                }
            } else if self.core.sim.respawn_cooldown[slot] == 0 {
                self.core.sim.respawns_in_a_row[slot] = 0;
            }
        }
        // The race manager's field-wide writes the next tick's drivers read.
        self.core.sim.original_ai_end_tick(&places);
    }
}

impl RaceSim {
    /// Advances every active craft's [`oag_race::Standing`].
    ///
    /// Slot order, and slot order only: this feeds the finishing order, which is
    /// simulation state. See `docs/architecture/determinism.md`.
    ///
    /// **`laps_target` comes from the player's race**, because it is the
    /// *event's* number rather than a craft's - all eight are running the same
    /// mode in the same speed class. That reasoning used to say "the mode's
    /// number", which stopped being exact when the lap count became per speed
    /// class (`oag_race::Mode::SINGLE_RACE_LAPS_BY_CLASS`); the conclusion is
    /// unchanged, because a race is run in one class and every craft on the
    /// grid is in it.
    pub(super) fn update_standings(&mut self) {
        // A free function so the `course` and `world` borrows stay disjoint -
        // cloning a `Course` once a tick to satisfy the borrow checker would be
        // a `Vec` copy per frame for nothing.
        let finished_before: [bool; oag_gameplay::MAX_PLAYERS] =
            std::array::from_fn(|slot| self.world.ships[slot].standing.finished());
        let laps_before: [u32; MAX_SHIPS] =
            std::array::from_fn(|slot| self.world.ships[slot].standing.lap);
        if let Some(course) = &self.course {
            advance_standings(&mut self.world, course);
        }
        for (slot, &before) in laps_before.iter().enumerate() {
            if self.world.ships[slot].standing.lap > before {
                self.credit_lap_points(slot);
            }
        }
        // The tick a person crosses the line for the last time is the tick
        // their craft is handed to the driver, which has never run for them:
        // put it on the piece of line the craft is actually on, for the
        // windowed-search reason `Self::set_autopilot` spells out.
        for (slot, &was_finished) in finished_before.iter().enumerate() {
            if self.world.person_flown(slot)
                && !was_finished
                && self.world.ships[slot].standing.finished()
            {
                self.locate_player_driver(slot);
            }
        }
    }
}

impl SimRace {
    /// Every craft's race position, `1`-based, in slot order.
    ///
    /// Inactive slots are placed too - they are at the start line and last,
    /// which is where a slot with no craft in it belongs. A caller that cares
    /// reads [`RaceSim::ship_count`] first.
    #[must_use]
    pub fn places(&self) -> [u8; MAX_SHIPS] {
        self.sim.places()
    }
}

impl RaceSim {
    /// What slot `slot` can see of the rest of the grid.
    ///
    /// **`Field::EMPTY` when the track has no closed ring.** `Standing::distance`
    /// needs a `Course` to mean anything, and a guessed along-track gap is worse
    /// than none - it would put a craft half a lap away in the mirror and have a
    /// driver defend against it. The same answer [`SimRace::places`] gives, for the
    /// same reason.
    ///
    /// Slot order throughout and `total_cmp` for every comparison, so nothing
    /// here can feed the simulation an order that depends on a hasher.
    ///
    /// Takes the places rather than calling [`SimRace::places`] itself, because the
    /// caller asks this once per craft and that would sort the standings eight
    /// times a tick to get the same answer.
    #[must_use]
    pub(super) fn field_for(&self, slot: usize, places: &[u8; MAX_SHIPS]) -> oag_ai::Field {
        let Some(course) = &self.course else {
            return oag_ai::Field::EMPTY;
        };
        let mine = &self.world.ships[slot];
        if !mine.in_world() {
            return oag_ai::Field::EMPTY;
        }
        let body = &mine.physics.body;
        let (forward, right) = (body.forward(), body.right());
        let my_distance = mine.standing.distance(course);
        let my_speed = mine.physics.body.linear_velocity.dot(forward);

        let mut field = oag_ai::Field {
            place: places[slot],
            hazard: self.hazard_for(slot, forward, right),
            pad: self.pad_for(slot),
            armed: self.armed_for(slot),
            ..oag_ai::Field::EMPTY
        };
        let (mut best_ahead, mut best_behind, mut best_alongside) =
            (f32::INFINITY, f32::INFINITY, f32::INFINITY);

        let ship_count = self.world.ship_count as usize;
        for (other, them) in self.world.ships.iter().enumerate().take(ship_count) {
            if other == slot || !them.in_world() {
                continue;
            }
            let gap = them.standing.distance(course) - my_distance;
            if gap.abs() >= self.ai_tuning.awareness_range {
                continue;
            }
            let to_them = them.physics.body.position - body.position;
            let range = to_them.length();
            // The rate `|gap|` shrinks, alike ahead and behind (`oag_ai::Rival::closing`).
            let their_speed = them.physics.body.linear_velocity.dot(forward);
            let approach = their_speed - my_speed;
            let closing = if gap >= 0.0 { -approach } else { approach };
            let rival = oag_ai::Rival {
                slot: other as u8,
                gap,
                offset: to_them.dot(right),
                closing,
                drift: (them.physics.body.linear_velocity - body.linear_velocity).dot(right),
                range,
                cos_bearing: if range > f32::EPSILON {
                    to_them.dot(forward) / range
                } else {
                    1.0
                },
            };

            // Alongside first, and exclusively: a craft level with this one is
            // not something to defend against or lift for, it is something to
            // avoid touching.
            if gap.abs() < ALONGSIDE_GAP && rival.offset.abs() < ALONGSIDE_WIDTH {
                if rival.offset.abs() < best_alongside {
                    best_alongside = rival.offset.abs();
                    field.alongside = Some(rival);
                }
            } else if gap >= 0.0 {
                if gap < best_ahead {
                    best_ahead = gap;
                    field.ahead = Some(rival);
                }
            } else if -gap < best_behind {
                best_behind = -gap;
                field.behind = Some(rival);
            }
        }
        field
    }

    /// The lap counter's ring, for a caller that wants to measure against it.
    #[must_use]
    pub fn course(&self) -> Option<&Course> {
        self.course.as_deref()
    }
}

impl SimRace {
    /// Whether the player's craft was destroyed out of a race that then records nothing
    /// (see [`Self::result_forfeited_by`]).
    #[must_use]
    pub fn result_forfeited(&self) -> bool {
        self.result_forfeited_by(self.player_slot())
    }

    /// Whether slot `slot`'s craft was destroyed before crossing the line in a Single Race,
    /// Head2Head or Time Trial: no result, medal, best time or loyalty comes of it, and the
    /// results say "Ship destroyed" instead of a place. A Tournament, an Eliminator, a Zone
    /// run, a Speed Lap and a Detonator record theirs all the same
    /// (`docs/gameplay/race-modes.md`, "A destroyed craft records nothing").
    #[must_use]
    pub fn result_forfeited_by(&self, slot: usize) -> bool {
        use oag_physics::CraftState;
        let ship = &self.sim.world.ships[slot];
        matches!(
            self.sim.world.mode(),
            oag_race::Mode::SingleRace | oag_race::Mode::Head2Head | oag_race::Mode::TimeTrial
        ) && matches!(
            ship.physics.craft_state,
            CraftState::Destroyed | CraftState::Eliminated
        ) && ship.standing.finish_tick.is_none()
    }

    /// The player's own race position, `1`-based.
    #[must_use]
    pub fn player_place(&self) -> u8 {
        self.places()[self.player_slot()]
    }
}

impl Race {
    /// Craft against craft, every pair, once a tick.
    ///
    /// `oag_physics::pair::resolve` is `Body_ResolveContactPair` (`0x0884ef30`),
    /// read off the original. The response is recovered; the
    /// *shape* is not, and `pair::overlap` says so.
    ///
    /// **After every craft has been stepped**, not during. Stepping and
    /// resolving interleaved would let a craft that has already moved this tick
    /// collide with one that has not, which makes the outcome depend on slot
    /// order - and the original resolves contacts in its own pass, after
    /// integration, which
    /// `docs/ghidra/functions/ps2-pulse-eu/craft-update.md` records for the PS2
    /// twin.
    ///
    /// Pairs are visited in slot order, low index first, and each unordered pair
    /// exactly once. `pair::resolve` is symmetric in its two arguments - pinned
    /// by its own test - so the order cannot change the world; visiting in a
    /// fixed order anyway is what
    /// `docs/architecture/determinism.md` asks for, because a *sequence* of
    /// resolutions is order-dependent even when each one is not.
    ///
    /// **A craft in the original's state 6 takes no part.** Its box collider's
    /// enable byte is zero, and `Collision_BoxAgainstBox` refuses a pair when
    /// either side's is - so a wreck that has sat out state 5's `1.5` s is
    /// driven through, while one still exploding, or any Eliminator craft, is
    /// solid. [`oag_physics::damage::solid_to_craft`] is that rule; measured
    /// on PPSSPP, `docs/ghidra/functions/psp-pulse-usa/wreck-collision.md`.
    /// Every title inherits Pulse's rule: no other title has a measured one.
    ///
    /// **Not at all in a Multiplayer Time Trial** ([`Mode::craft_collide`]): craft pass
    /// through each other and only the track stops them. The rule reads the world's own
    /// mode and how many slots a person flies, both hashed, so it is simulation state
    /// without a byte of its own.
    ///
    /// **A touch costs both hulls energy**: [`oag_physics::damage::apply_pair`], the
    /// wall's law on the pair's impulse, for player and opponents alike, so a rival can
    /// be wrecked by a bump.
    pub(super) fn resolve_craft_pairs(&mut self) {
        #[cfg(feature = "view")]
        self.view.clear_pair_contacts();
        let people = self.core.sim.world.human_slots().count();
        if !self.core.sim.world.mode().craft_collide(people) {
            return;
        }
        let eliminator_route = self.core.sim.eliminator_route();
        let rules = self.core.sim.damage_rules();
        let mut touched = [false; oag_gameplay::MAX_SHIPS];
        for a in 0..self.core.sim.world.ship_count as usize {
            for b in (a + 1)..self.core.sim.world.ship_count as usize {
                if !self.core.sim.world.ships[a].in_world()
                    || !self.core.sim.world.ships[b].in_world()
                {
                    continue;
                }
                if !oag_physics::damage::solid_to_craft(
                    &self.core.sim.world.ships[a].physics,
                    eliminator_route,
                ) || !oag_physics::damage::solid_to_craft(
                    &self.core.sim.world.ships[b].physics,
                    eliminator_route,
                ) {
                    continue;
                }
                let (first, second) = self.core.sim.world.ships.split_at_mut(b);
                let ship_a = &mut first[a];
                let ship_b = &mut second[0];
                let a_size = ship_a.handling.dimensions;
                let b_size = ship_b.handling.dimensions;
                let touched_pair = oag_physics::pair::resolve(
                    &mut ship_a.physics,
                    &a_size,
                    &mut ship_b.physics,
                    &b_size,
                );
                if let Some(contact) = touched_pair {
                    // Both bodies' rings get the record (`Body_RecordPairContact`), so each
                    // hull throws from its own nearest locator.
                    #[cfg(feature = "view")]
                    if self.draws() {
                        for slot in [a, b] {
                            self.core.lending_cues(|core, cues| {
                                crate::stage::stage!(self).throw_contact_spark(
                                    core,
                                    cues,
                                    slot,
                                    contact.point,
                                    contact.impulse,
                                    true,
                                )
                            });
                            self.view
                                .note_pair_contact(slot, contact.point, contact.impulse);
                        }
                    }
                    // The ring loop's friction test passes for a pair record, then splits on the
                    // craft's running Shield: unshielded charges the pool and spoils the lap,
                    // shielded bulges the shell instead (`ShipShield_Hit`, `contact-response.md`,
                    // "A craft-to-craft contact bulges a running Shield"). The gate is read
                    // before the charge, so a bump that empties a pool still spoils the lap.
                    // One charge per pair per tick: the original's further records on most
                    // contact ticks are unread (`contact-response.md`, "an
                    // unshielded craft-to-craft bump charges the energy pool", Result 5).
                    touched[a] = true;
                    touched[b] = true;
                    // The impulse law hears the pair's impulse on both hulls. The original's
                    // pair record writes no normal, so the angle reads whatever the ring slot
                    // held before: zero on a craft whose slot no track contact has used
                    // (collision-cues.md, "A pair record has no normal"). The stale normal
                    // that slot otherwise holds is not modelled.
                    for slot in [a, b] {
                        self.core
                            .sim
                            .note_contact_impulse(slot, contact.impulse, true, 0.0);
                    }
                    // The original driver reads the record next tick: its lane
                    // planner pushes away from the rival and its rail lets go.
                    for slot in [a, b] {
                        self.core.sim.original_ai_pair_contact(slot, contact.point);
                    }
                    self.core.sim.report_pair_contact([a, b], &contact);
                    for slot in [a, b] {
                        let ship = &mut self.core.sim.world.ships[slot];
                        let racing = ship.physics.craft_state == oag_physics::CraftState::Racing;
                        let shielded = ship.physics.shield_pickup_timer > 0.0;
                        let dimensions = ship.handling.dimensions;
                        let report = oag_physics::damage::apply_pair(
                            &mut ship.physics,
                            &dimensions,
                            contact.impulse,
                            rules,
                        );
                        self.core.sim.pair_damage[slot] += report.lost;
                        if racing && !shielded {
                            self.core.sim.world.race[slot].spoil_lap();
                        }
                        #[cfg(feature = "view")]
                        {
                            self.view.spoil_lap(slot, racing && !shielded);
                            if racing && shielded {
                                crate::stage::stage!(self).shield_hit(&self.core, slot);
                            }
                        }
                    }
                    #[cfg(test)]
                    {
                        self.pair_contacts.push((a, b));
                        self.pair_impulses.push(contact.impulse);
                    }
                }
            }
        }
        for (ticks, on) in self.core.sim.pair_contact_ticks.iter_mut().zip(touched) {
            *ticks += u32::from(on);
        }
    }
}

/// Advances every active craft's standing, and syncs the player's lap from it.
///
/// Slot order, and slot order only: this feeds the finishing order, which is
/// simulation state. See `docs/architecture/determinism.md`.
///
/// `laps_target` comes from the player's race because it is the *event's*
/// number rather than a craft's - all eight are running the same mode in the
/// same speed class. See [`Field::update_standings`] for why that is still the
/// right reading now that the lap count varies with the class.
pub(super) fn advance_standings(world: &mut World, course: &Course) {
    let tick = world.tick;
    let target = world.laps_target();
    for slot in 0..world.ship_count as usize {
        let ship = &mut world.ships[slot];
        if !ship.active {
            continue;
        }
        let position = ship.physics.body.position;
        ship.standing.update(course, position, tick, target);
    }
    // One lap rule, not two: a displayed lap is the standing's. `RaceState`
    // keeps the clock, the best lap, the Zone counters and the finish
    // condition; `Standing` keeps the lap and the place, and this is the one
    // place the first is told about the second.
    //
    // **Over the human slots rather than slot 0**, which is the same single
    // write while slot 0 is the only human - see `World::human_slots`. An AI
    // slot's `race[i].lap` is deliberately left alone: nothing reads it, and
    // syncing it would put a lap counter into the hash for seven craft that
    // never had one, which is a state change dressed as a refactor.
    //
    // Spelled out rather than `world.human_slots()`, which borrows the world
    // the loop then writes to: collecting it first would put a heap allocation
    // in the 60 Hz step to dodge a borrow. Same slot order, same single write.
    for slot in 0..oag_gameplay::MAX_PLAYERS {
        if world.controllers[slot].is_human() {
            world.race[slot].lap = world.ships[slot].standing.lap;
        }
    }
}

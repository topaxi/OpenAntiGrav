//! Ending a race: the finish condition, and the table it leaves behind.
//!
//! The rule itself is `oag_race`'s - [`oag_race::RaceState::finished`] is set by
//! the lap counter when the player crosses for the last time, and
//! [`oag_race::places`] orders the field. Nothing here re-derives either. What
//! this adds is the *moment*: the tick that flag flips is when the board is
//! taken, and from then on the race has a result.
//!
//! **The simulation is not stopped here.** [`Race::tick`] goes on doing exactly
//! what it did before, byte for byte, so nothing that ticks a race for a fixed
//! count - the trace harness, a headless capture, the disc-backed AI tests -
//! sees a different world than it did. Standing still once the race is over is
//! the *composition root's* call, on the same argument that keeps the camera
//! cycle outside the tick: see `Session::frame`, which stops calling `tick` once
//! [`RaceSim::finished`] answers yes - **unless the player crossed the line**
//! ([`RaceSim::runs_on_after_the_line`]), where the original keeps the race running
//! behind the panels and so does this. The board taken at the line is then kept
//! current as the rest of the field finishes ([`SimRace::refresh_results`]).

use super::*;

use crate::scoreboard::{self, Board, Craft};

/// What a finished run reports about itself that the world does not keep, for
/// `EndRace Results`: the Zone table's two tallies and the lap table's third column.
///
/// **Presentation-side state**, on [`RaceView`]: no field reaches
/// [`RaceSim::state_hash`], so keeping a tally here cannot move a hash or a
/// replay. It is fed from events the simulation already emits and reads nothing
/// back into it.
///
/// Zone's `Laps cleared` and `Perfect laps` (`Zone_Update`'s `+0x1a14`/`+0x1a16`) are not
/// here: the perfect-lap bonus moves the score, so the simulation keeps them
/// (`oag_race::RaceState::laps_cleared`, `perfect_laps`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunStats {
    /// Zones that ended without a wall contact - the `outcome.perfect_zone` edge,
    /// `Zone_Update`'s `+0x1a12`.
    pub perfect_zones: u32,
    /// Speedup pads the player entered on each lap, the `boostimg` column.
    ///
    /// `Ship_ApplySpeedupPad` (`0x08848f9c`) adds one to `craft + 0x900 + lap * 0x10 +
    /// 0x94` each time a human-flown craft **enters a new pad** - the same edge that
    /// arms the exhaust flare and, in Zone, scores 100 - and `Race_BuildEndRaceResult`
    /// copies the four-or-five laps it reports into the third column. Read off a live
    /// write watchpoint: the field's only writer is that instruction.
    /// Indexed by lap - 1, like [`oag_race::RaceState::lap_splits`] and bounded by the
    /// same [`oag_race::MAX_RECORDED_LAPS`].
    pub boosts_by_lap: [u32; oag_race::MAX_RECORDED_LAPS],
    /// Speedup pads over the whole run, laps past the recorded few included.
    pub boosts: u32,
    /// The laps HD's Speed Lap table lists.
    table: LapTable,
    /// The fastest the player's craft has been going, in hundredths of a unit a
    /// second, as `Zone_Update` keeps it: a `u16` of `speed * 100`, replaced when a
    /// larger one comes along.
    top_speed_centi: u16,
}

/// The rows of HD's Speed Lap table.
pub const TABLE_LAPS: usize = 7;

/// One completed lap of the player's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TableLap {
    /// 1-based.
    pub lap: u32,
    pub ticks: u32,
    /// Speedup pads entered on it.
    pub boosts: u32,
}

/// The completed laps a results table can still show: the latest seven and the fastest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct LapTable {
    /// Oldest first; the first [`Self::kept`] entries are laps.
    latest: [TableLap; TABLE_LAPS],
    kept: usize,
    best: Option<TableLap>,
    /// The lap the player was on last tick and where its clock started.
    seen: (u32, u64),
    /// Pads on that lap, and on the one after it: a pad is counted before the tick's lap
    /// change is seen.
    pads: [u32; 2],
}

impl LapTable {
    #[cfg(feature = "view")]
    fn count_boost(&mut self, lap: u32) {
        self.pads[usize::from(lap > self.seen.0 && self.seen.0 > 0)] += 1;
    }

    fn observe(&mut self, race: &oag_race::RaceState) {
        let (lap, started) = self.seen;
        if lap > 0 && race.lap == lap + 1 {
            let ticks = race
                .lap_start_tick
                .saturating_sub(started.max(oag_race::COUNTDOWN_TICKS));
            self.push(TableLap {
                lap,
                ticks: u32::try_from(ticks).unwrap_or(u32::MAX),
                boosts: self.pads[0],
            });
            self.pads = [self.pads[1], 0];
        }
        self.seen = (race.lap, race.lap_start_tick);
    }

    fn push(&mut self, lap: TableLap) {
        if self.kept == TABLE_LAPS {
            self.latest.rotate_left(1);
            self.kept -= 1;
        }
        self.latest[self.kept] = lap;
        self.kept += 1;
        if self.best.is_none_or(|best| lap.ticks < best.ticks) {
            self.best = Some(lap);
        }
    }

    fn rows(&self) -> impl Iterator<Item = TableLap> + use<> {
        let mut rows = self.latest;
        if let Some(best) = self.best
            && self.kept > 0
            && best.lap < rows[0].lap
        {
            rows[0] = best;
        }
        rows.into_iter().take(self.kept)
    }
}

impl RunStats {
    /// Folds one tick's speed in. `speed` is the player's `|dot(velocity, forward)|`,
    /// which is `craft+0x2ec` (`docs/ghidra/functions/psp-pulse-usa/engine.md`) - the
    /// figure `Zone_Update` reads - though not sampled on the original's frame
    /// boundary, so the maximum can differ by a tick's worth of acceleration.
    pub(super) fn observe(&mut self, speed: f32) {
        // `(uint)(speed * 100.0)` masked to sixteen bits, compared as unsigned.
        let centi = ((speed * 100.0) as u32 & 0xffff) as u16;
        self.top_speed_centi = self.top_speed_centi.max(centi);
    }

    #[cfg(feature = "view")]
    /// One speedup pad entered on `lap` (1-based, `RaceState::lap`'s own meaning). A lap
    /// past the recorded few is dropped, as its split is.
    pub(super) fn count_boost(&mut self, lap: u32) {
        let slot = usize::try_from(lap.saturating_sub(1)).unwrap_or(usize::MAX);
        if let Some(count) = self.boosts_by_lap.get_mut(slot) {
            *count += 1;
        }
        self.boosts += 1;
        self.table.count_boost(lap);
    }

    /// Keeps the time of a lap the player's `race` just completed.
    pub(super) fn observe_lap(&mut self, race: &oag_race::RaceState) {
        self.table.observe(race);
    }

    /// The Speed Lap table's rows, in lap order, at most [`TABLE_LAPS`]: the latest laps, with
    /// the run's fastest taking the first row where it is older than those.
    pub fn table_rows(&self) -> impl Iterator<Item = TableLap> + use<> {
        self.table.rows()
    }

    /// `ER_TOP_SPEED`'s number: `top * 0xe10 / 100000` in integers, which is the same
    /// 3.6 the speedometer multiplies by.
    #[must_use]
    pub fn top_speed_kmh(self) -> u32 {
        u32::from(self.top_speed_centi) * 0xe10 / 100_000
    }
}

impl RaceSim {
    /// Whether the race has reached its finish condition.
    ///
    /// **Every person's own condition**, which is what ends the event: the lap
    /// counter sets it when they cross the line for the last time. An opponent
    /// crossing ahead of them finishes *that craft* - it takes a
    /// [`oag_race::Standing::finish_tick`] and stops being ordered by distance -
    /// and does not end the race.
    ///
    /// **With several people, the race ends when each has finished**
    /// (**chosen, not measured**: the original has one player). A person's
    /// race ends by crossing the line, by their craft's wreck outside the
    /// Eliminator, or - in the Eliminator, for all of them at once - by the
    /// kill target; so a person who finishes first sees the race run on, their
    /// craft flown by the driver ([`RaceSim::flown_for_the_player`]), until the
    /// last person is done. With one person this is that person's flag, as it
    /// always was.
    ///
    /// A speed lap and a Zone run have no lap target, so this stays `false` for
    /// them however long they run. See [`oag_race::Mode::laps_target`].
    #[must_use]
    pub fn finished(&self) -> bool {
        let world = &self.world;
        (0..oag_gameplay::MAX_PLAYERS)
            .filter(|&slot| world.person_flown(slot))
            .all(|slot| world.race[slot].finished)
    }

    /// Whether the world goes on being stepped under the end-race screens: the
    /// player crossed the line for the last time, so the craft is the driver's
    /// (see [`RaceSim::flown_for_the_player`]) and the rest of the field is still
    /// lapping.
    ///
    /// **Only the line.** A race that ended any other way - the player's craft
    /// destroyed in a single race, an Eliminator's kill target, a Zone run - is
    /// left standing as before: the original's behaviour there was not measured
    /// (Time Trial and Single Race on Talon's Junction), and a wreck
    /// that respawns under the panels, or a Zone session that restarts itself,
    /// would be an invention. See `docs/gameplay/after-the-finish.md`.
    #[must_use]
    pub fn runs_on_after_the_line(&self) -> bool {
        self.finished()
            && (0..oag_gameplay::MAX_PLAYERS)
                .filter(|&slot| self.world.person_flown(slot))
                .all(|slot| self.world.ships[slot].standing.finished())
    }
}

impl SimRace {
    /// Whether the player's wreck in a **Single Race** is what ended the race: the
    /// one other ending whose world also goes on under the end-race screens.
    ///
    /// **The original never leaves `InGame` after that wreck** - measured,
    /// 17,800+ frames with the field racing on, the HUD hidden and the
    /// spectator camera cutting, no legend and no panel
    /// (`docs/gameplay/after-the-finish.md`). Ours runs the world on in the same
    /// way and then shows `Race End Photo` and the panels, because a wrecked
    /// player needs a way out: a design decision, "hold,
    /// then results". That the legend shows at all, and when, is chosen, not
    /// measured. Zone is not included: it ends the same way but was not looked at.
    #[must_use]
    pub fn runs_on_after_the_wreck(&self) -> bool {
        self.sim.finished()
            && self.sim.world.mode() == Mode::SingleRace
            && self.outcome.wreck_ended_tick.is_some()
    }

    /// Whether the world goes on being stepped under the end-race screens, for
    /// either ending that does it: the player's crossing
    /// ([`RaceSim::runs_on_after_the_line`]) or a Single Race wreck
    /// ([`Self::runs_on_after_the_wreck`]).
    #[must_use]
    pub fn runs_on_after_the_end(&self) -> bool {
        self.sim.runs_on_after_the_line() || self.runs_on_after_the_wreck()
    }
}

impl Race {
    #[cfg(feature = "view")]
    /// One tick of a race that ended another way than the player's crossing:
    /// the world stands still, and only what a player can *see* keeps moving.
    ///
    /// A wreck that ends a Zone run is state 5 (a Single Race's runs the whole
    /// world, [`SimRace::runs_on_after_the_wreck`]), and the original goes on running
    /// behind the panels: the state-5 shake, the
    /// wreck's fire, the big explosion 1.5 s on and its shockwave ring, the
    /// screen flashes and the destroy camera's ease. They are all presentation
    /// state on [`RaceView`] (the particle stage, the shake, the flash, the blast
    /// pool, the camera's easing) and none of them reaches
    /// [`RaceSim::state_hash`]; this writes nothing under `self.core.sim`, `world.tick`
    /// included, so the standings and the board stay frozen exactly as
    /// [`RaceSim::runs_on_after_the_line`]'s own rows say. In [`Race::tick`]'s order.
    ///
    /// **Chosen, not measured:** only the player's wreck was looked at, so every
    /// other thing the original's running world does under the panels (the
    /// opponents flying on, shots in flight, the engines' trails) is left
    /// standing as before.
    pub fn tick_cosmetics(&mut self) {
        // Before the destroy camera eases - see `between_ticks`.
        self.view.capture_poses(&self.core);
        let dt = self.core.sim.dt;
        self.view.contact.shake.advance(dt);
        self.view.advance_seat_shakes(dt);
        self.view.advance_bomb_blast_models(dt);
        self.view.advance_wreck_fx(&self.core);
        self.view.advance_stage(dt);
        self.view.advance_scenery_fx(&self.core, dt);
        if self.core.sim.destroyed.sound.has_blasts() {
            // The sim stands still, so the blasts' cues are raised from here (outside the hash).
            self.core.sim.raise_blast_cues();
        }
        self.view.age_shockwaves(dt);
        self.view.advance_craft_flashes(&self.core);
        self.view.advance_shockwaves(&self.core);
        self.view.advance_destroy_camera(&self.core);
        let eye = self.view.camera_position(&self.core);
        if let Some(flash) = &mut self.view.screen_flash {
            flash.advance(dt, eye);
        }
    }

    /// One tick of a finished race, for whoever drives the frame loop: the
    /// whole world after the player's last crossing ([`RaceSim::runs_on_after_the_line`],
    /// neutral input because the panels consume the pad), only the cosmetics
    /// ([`Race::tick_cosmetics`]) after any other ending.
    pub fn tick_finished(&mut self) {
        self.run_on();
        self.core.refresh_results();
    }

    /// [`Self::tick_finished`] with the board and the recording left as they are: a network race
    /// its server has ended, whose result is the server's.
    #[cfg(feature = "view")]
    pub fn run_on_after_the_servers_end(&mut self) {
        let paused = self.pause_recording();
        self.run_on();
        self.resume_recording(paused);
    }

    /// Brings a race put back to its server's end state up to `tick`, where the prediction on
    /// screen was, so the craft do not jump back. At most two seconds of it.
    #[cfg(feature = "view")]
    pub fn catch_up_after_the_servers_end(&mut self, tick: u64) {
        let paused = self.pause_recording();
        for _ in 0..120 {
            if self.core.sim.world.tick >= tick || !self.core.runs_on_after_the_end() {
                break;
            }
            self.tick_confirmed(&oag_gameplay::PlayerInputs::none());
        }
        self.resume_recording(paused);
    }

    fn run_on(&mut self) {
        if self.core.runs_on_after_the_end() {
            self.tick(&oag_gameplay::PlayerInputs::none());
        } else {
            #[cfg(feature = "view")]
            self.tick_cosmetics();
        }
    }
}

impl SimRace {
    /// The results screens' tallies. See [`RunStats`].
    #[must_use]
    pub fn run_stats(&self) -> RunStats {
        self.sim.run_stats
    }

    /// The team id each grid slot flew, slot 0 the player's - [`SimSetup::slot_teams`].
    ///
    /// What a finished race's tables label a row with. Read here rather than
    /// rebuilt from the catalogue, because the roster is a seeded draw (see
    /// `race::load::roster`) and only the race that drew it knows its seed.
    ///
    /// [`SimSetup::slot_teams`]: crate::SimSetup::slot_teams
    #[must_use]
    pub fn slot_teams(&self) -> &[String] {
        &self.outcome.slot_teams
    }

    /// Names the person flying each slot, by slot (empty for a slot with none): what the end
    /// screens and the multiplayer tags call the people. A network race gives the lobby's names;
    /// a local one gives seat 1 the stored player name
    /// (`oag_game::split_screen::name_first_seat`). Not simulation state: `RaceSim` never reads
    /// it; the board takes its names from here ([`Self::results`]).
    pub fn set_person_names(&mut self, names: Vec<String>) {
        self.outcome.person_names = names;
    }

    /// Names each slot's craft by its team, `name` turning a team's string key into the words a
    /// player reads: what the board calls a craft nobody flew. Not simulation state.
    pub fn name_field(&mut self, name: impl Fn(&str) -> String) {
        self.outcome.craft_names = self.outcome.row_teams.iter().map(|key| name(key)).collect();
    }

    /// [`Self::name_field`]'s names by slot, empty where the race was handed none.
    #[must_use]
    pub fn craft_names(&self) -> &[String] {
        &self.outcome.craft_names
    }

    /// The name of the person who flew each slot ([`Self::set_person_names`]), empty where
    /// the race knows none.
    #[must_use]
    pub fn person_names(&self) -> &[String] {
        &self.outcome.person_names
    }

    /// The results, once there are any.
    ///
    /// `None` for the whole race and `Some` from the finishing tick on. The
    /// table is taken at that instant. After it, only [`SimRace::refresh_results`]
    /// revises it, and only what the rest of the field does: the player's own
    /// row, [`Board::tick`] and the people's names are the ones taken at the
    /// finish.
    #[must_use]
    pub fn results(&self) -> Option<&Board> {
        self.outcome.results.as_ref()
    }

    /// How many times the board has been replaced since it was first taken:
    /// what a screen drawn from a copy of it compares to know it is stale.
    #[must_use]
    pub fn results_revision(&self) -> u32 {
        self.outcome.results_revision
    }
}

impl SimRace {
    /// Re-takes the board from the world as it is now, while the field runs on
    /// behind the end screens ([`RaceSim::runs_on_after_the_line`]): a craft that
    /// crosses after the player gets its time and its place, and one still
    /// lapping its laps and its running place.
    ///
    /// **Presentation-side, like the first capture**: the board is read from
    /// the simulation and nothing is written back, so no hash moves. The
    /// player's row cannot move either - every craft still racing when they
    /// crossed is placed behind them, and `Board::tick` and the names stay as
    /// the finish took them. The revision counts only a board that differs from
    /// the one held, and nothing is done once every craft has finished. A race
    /// that ended any other way stands still and has nothing to refresh.
    ///
    /// Scored races (Eliminator) end on a kill target with no lap target, so
    /// they never run on after the line and their points do not change here.
    pub fn refresh_results(&mut self) {
        if !self.sim.runs_on_after_the_line() {
            return;
        }
        let Some(held) = &self.outcome.results else {
            return;
        };
        if held.rows.iter().all(scoreboard::Row::finished) {
            return;
        }
        let fresh = self.take_board(held.tick);
        if self.outcome.results.as_ref() != Some(&fresh) {
            self.outcome.results = Some(fresh);
            self.outcome.results_revision = self.outcome.results_revision.wrapping_add(1);
        }
    }

    /// Drops a board held over a race that is not finished. With every person's seat away no
    /// craft is person-flown and the race reads as finished, so a board is taken; it is not the
    /// race's result once a person is back (`docs/networking/online-lobby.md`, part 18).
    pub fn discard_unfinished_results(&mut self) {
        if !self.sim.finished() {
            self.outcome.results = None;
        }
    }

    /// Takes the board again from the simulation as it is now, replacing the one
    /// taken at the finish. A network client's: its board was taken on the tick
    /// its *prediction* finished, and the server's confirmed state is the race's
    /// truth, so the board is taken once more when that finishes. A no-op until
    /// the race in `self.sim` is finished.
    pub fn recapture_results(&mut self) {
        if self.sim.finished() {
            self.outcome.results = None;
            self.capture_results();
        }
    }

    /// Takes the board, on the tick the race finishes and only then.
    ///
    /// Called at the end of [`Race::tick`], after the standings have been
    /// advanced, so the last crossing is already in the table it reads.
    pub(super) fn capture_results(&mut self) {
        if !self.sim.finished() || self.outcome.results.is_some() {
            return;
        }
        let board = self.take_board(oag_race::race_clock_ticks(self.sim.world.tick));
        self.outcome.results = Some(board);
        self.outcome.results_revision = self.outcome.results_revision.wrapping_add(1);
    }
}

impl SimRace {
    /// The player's count in an Eliminator: whole points on a score race, kills on a kill race.
    /// What a mod campaign's medal targets for an Eliminator event are read against.
    #[must_use]
    pub fn eliminator_count(&self) -> u32 {
        let standing = &self.sim.world.ships[self.player_slot()].standing;
        if self.sim.score_law.is_some() {
            standing.whole_score()
        } else {
            standing.kills
        }
    }

    /// The player's 1-based place on an Eliminator's end-of-race board, off the standings as
    /// they are now: `oag_race::score::final_places` over each craft's whole points on a score
    /// race, kills on a kill race. The number a campaign cell's medal is read from on a title
    /// that awards it by place (`docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`).
    ///
    /// A kill race (Omega's, whose score law is unmeasured) ranks on kills with the kill count
    /// as the first key and again as the tie-break: chosen, not measured.
    #[must_use]
    pub fn eliminator_place(&self) -> u8 {
        let scored = self.sim.score_law.is_some();
        let field: Vec<oag_race::score::Finisher> = (0..usize::from(self.sim.world.ship_count))
            .map(|slot| {
                let standing = &self.sim.world.ships[slot].standing;
                oag_race::score::Finisher {
                    points: if scored {
                        standing.whole_score()
                    } else {
                        standing.kills
                    },
                    kills: standing.kills,
                    person: self.sim.world.person_flown(slot),
                }
            })
            .collect();
        oag_race::score::final_places(&field)
            .get(self.player_slot())
            .copied()
            .unwrap_or(1)
    }
}

impl SimRace {
    /// The board off the world as it is now, ended on `tick`.
    fn take_board(&self, tick: u64) -> Board {
        let places = self.board_places();
        // Every slot the grid has, whether or not the mode fielded a full one:
        // `ship_count` is 8 for a single race and 1 for the three single-ship
        // modes, and a slot beyond it holds no craft at all.
        //
        // The places are used exactly as `oag_race::places` assigned them,
        // gaps included, rather than renumbered over the rows that survive the
        // cut. That table is what the HUD's own position readout comes from,
        // and a scoreboard that renumbered would contradict the number the
        // player was just looking at.
        let scored = self.sim.score_law.is_some();
        let crafts: Vec<Craft> = (0..usize::from(self.sim.world.ship_count))
            .map(|slot| {
                let ship = &self.sim.world.ships[slot];
                Craft {
                    slot: u8::try_from(slot).unwrap_or(u8::MAX),
                    person: self.sim.world.person_flown(slot),
                    place: places[slot],
                    lap: ship.standing.lap,
                    // The racing clock: the board prints this as the craft's
                    // race time, and the original's own clock starts on the
                    // release, not on the grid.
                    finish_tick: ship.standing.finish_tick.map(oag_race::race_clock_ticks),
                    // The craft's own clock rather than `RaceState`'s, which
                    // only times slot 0 - the two agree there, which is what
                    // `crates/raceplay/tests/lap_times_ground_truth.rs` asserts.
                    best_lap_ticks: ship.standing.best_lap_ticks,
                    points: scored.then(|| scoreboard::Points::of(&ship.standing)),
                }
            })
            .collect();
        let mut board = scoreboard::build(&crafts, self.sim.world.laps_target(), tick);
        // A race names the people it was given names for (the lobby's, or seat 1's stored name).
        for row in &mut board.rows {
            row.zone = self.sim.zone_battle().map(|field| {
                let racer = &field.rules.racers[usize::from(row.slot)];
                scoreboard::RowZone {
                    tenths: (racer.zone.max(0.0) * 10.0).round() as u32,
                    perfect: u32::from(racer.perfect_zones),
                }
            });
            let names = if row.player {
                &self.outcome.person_names
            } else {
                &self.outcome.craft_names
            };
            row.name = names
                .get(usize::from(row.slot))
                .filter(|name| !name.is_empty())
                .cloned();
        }
        board
    }
}

impl crate::SimRace {
    /// Where a destroyed player stands on a title that places the wreck (2048): behind every
    /// craft still flying, and behind a wreck that got further
    /// (`docs/ghidra/functions/vita-2048-eu-v104/destroyed-event.md`).
    #[must_use]
    pub fn wrecked_place(&self) -> u8 {
        use oag_physics::CraftState;
        let places = self.places();
        let mine = self.player_slot();
        let ahead = (0..self.sim.world.ship_count as usize)
            .filter(|&slot| slot != mine)
            .filter(|&slot| {
                !matches!(
                    self.sim.world.ships[slot].physics.craft_state,
                    CraftState::Destroyed | CraftState::Eliminated
                ) || places[slot] < places[mine]
            })
            .count();
        u8::try_from(ahead + 1).unwrap_or(u8::MAX)
    }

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
}

#[cfg(test)]
mod tests;

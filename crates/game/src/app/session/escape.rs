//! What escape does, and the other half of leaving a race: pausing it under
//! the menus on the activity stack and popping back to it later.
//!
//! Split out of `session/menus.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py` - a move, with no behaviour change. This is
//! also the seam `crate::records`'s own module doc points at as "the
//! other capture site": [`Session::escape`] is where a race that never calls
//! [`oag_raceplay::RaceSim::finished`] - Speed Lap and Zone, since
//! [`oag_race::Mode::laps_target`] is `None` for both - still gets its
//! result recorded, on the way out rather than on a finish transition that
//! for those two modes never comes. See
//! `docs/architecture/adr/0049-race-records-are-a-chosen-schema-captured-outside-the-tick.md`.

use log::{debug, error, info};

use crate::records;
use oag_ui::strings;

use crate::app::activity_stack::Popped;
use crate::app::hints;
use crate::app::run_context::Origin;
use crate::app::stage::Stage;

use super::Session;

#[cfg(test)]
mod tests;

/// Where leaving a live race lands.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RaceExit {
    /// The menus, with the race parked behind them.
    Menus,
    /// The 2048 campaign map the event was launched from.
    CampaignMap,
    /// `Cell Selection` on the cell the race was launched from.
    CellSelection {
        cell: String,
        difficulty: Option<oag_tables::race_campaign::Difficulty>,
    },
}

/// A race launched off the 2048 map leaves to the map, whether or not it carries
/// a cell (a downloadable campaign's does). Otherwise one launched from a
/// campaign cell, in any mode, leaves to that cell's `Cell Selection`, and every
/// other race leaves to the menus. See [`Session::quit_campaign_race`].
pub(crate) fn race_exit(
    origin: Option<Origin>,
    cell: Option<&oag_tables::race_campaign::Cell>,
    difficulty: Option<oag_tables::race_campaign::Difficulty>,
) -> RaceExit {
    if origin == Some(Origin::CampaignMap) {
        return RaceExit::CampaignMap;
    }
    match cell {
        Some(cell) => RaceExit::CellSelection {
            cell: cell.name.clone(),
            difficulty,
        },
        None => RaceExit::Menus,
    }
}

impl Session {
    /// Swaps the menus for the race `escape` parked over them - the other half
    /// of [`Session::open_menus`] parking one. Reached only from
    /// [`Session::handle_menu`], on [`oag_ui::menu::MenuEvent::Closed`] while
    /// a race is paused under the menus: a pop.
    ///
    /// A no-op if nothing is parked, which cannot happen through
    /// `handle_menu`'s own guard but is cheap to make true unconditionally
    /// rather than only where it is currently checked.
    pub(crate) fn resume_race(&mut self) {
        self.resume_race_holding(false);
    }

    /// [`Self::resume_race`], leaving the voices the pause held where they stand when
    /// `holding_voices`: the PHOTO MODE row, whose mode is a pause of its own and lets them go on
    /// when it closes ([`Self::leave_photo`]).
    pub(crate) fn resume_race_holding(&mut self, holding_voices: bool) {
        if self.stack.paused_race_depth() != Some(1) {
            return;
        }
        let Some(menus) = self.pop_activity() else {
            return;
        };
        // Put aside as `Session::launch_race` does, so the next menus go on from this frame.
        if let Stage::Menu(mut stage) = menus {
            self.held_menu_backdrop = stage.backdrop.take();
            if let Some(backdrop) = &self.held_menu_backdrop {
                log::debug!(
                    "menu backdrop: kept at position {}",
                    backdrop.player.position()
                );
            }
        }
        self.resumed_holding(holding_voices);
        // The rows changed under the menus reach the race here, before its next tick.
        self.follow_live_choices();
    }

    /// A race paused under the menus is dropped, on a thread of its own: releasing a whole race
    /// scene measured 86 ms on the frame thread (`docs/architecture/race-load-transition.md`).
    pub(crate) fn drop_paused_race(&mut self) {
        if let Some(parked) = self.stack.take_paused_race() {
            crate::app::race_build::drop_off_thread(parked);
        }
    }

    /// Back to the entry under the top, which is returned. A run that no entry left names ends
    /// with it: the pending one is dropped (`Session::end_run`); a race's went with its race.
    /// The entry now on top is not told it is resumed ([`Self::resumed`]).
    pub(crate) fn pop_activity(&mut self) -> Option<Stage> {
        let popped = self.stack.pop()?;
        Some(self.ended_with(popped))
    }

    /// The entry taken off the stack, its run ended with it where no entry left names it.
    pub(crate) fn ended_with(&mut self, popped: Popped<Stage>) -> Stage {
        if popped.run_ended
            && popped.entry.run.is_some()
            && self.run.as_ref().map(|run| run.id) == popped.entry.run
        {
            self.end_run();
        }
        popped.entry.activity
    }

    /// The entry under a popped one is on top again: what the popped activity changed across
    /// the session comes back (ADR-0099, decision 4). A race gets its music, sound, rumble and
    /// window title back; it is not rebuilt.
    pub(crate) fn resumed(&mut self) {
        self.resumed_holding(false);
    }

    /// [`Self::resumed`], with the race's voices that a pause held kept held when
    /// `holding_voices`.
    fn resumed_holding(&mut self, holding_voices: bool) {
        let Stage::Race(stage) = self.stack.top_mut() else {
            return;
        };
        // **Cleared, not left as `escape` set it.** `result_saved` means
        // "saved since this stage last became live", and parking a race does
        // not end its life the way finishing or truly leaving it does - the
        // player is about to keep racing under the same key. Left set, a
        // Speed Lap improved after a resume would never be recorded (the
        // `escape` guard would see it as already saved), and a Time Trial
        // that is escaped mid-race and then resumed to a real finish would
        // have that finish silently dropped by `Session::frame`'s own guard.
        // The race was genuinely captured once, on the way in here - this
        // does not lose that write, only stops it from blocking the next
        // one.
        //
        // A finished race popped back to keeps it set: its result was saved when it finished.
        // Its effect voices are rebuilt from where it stands instead, as a replay seek does: the
        // watch over it played its own through the same voices.
        if !holding_voices {
            self.audio.resume_race_voices();
        }
        if crate::app::activity_stack::rearms_on_resume(stage.race.core.sim.finished()) {
            stage.result_saved = false;
        } else {
            let at = stage.race.core.sim.world.tick;
            crate::sound::rebuild(&mut self.audio, &mut stage.race, at);
        }
        // Its last tick is a trip through the menus ago: drawn as it stands
        // until it steps again, rather than blended from a tick long past.
        stage.race.settle_poses();
        // Never left mid-freeze by a pause that predates the trip through the
        // menus - see `Session::launch_race`, which resets this for the same
        // reason on a fresh race.
        self.pause = crate::pause::State::Running;
        self.arm_rumble();
        // The playlist's own resume: `pause_race_music` (called on the way
        // into the menus) saved the position and left `race_index` alone, so
        // this continues the same track rather than starting a new one - see
        // its doc comment.
        self.audio.start_race_music(
            &self.music_discs,
            self.music_source(),
            &oag_source::cache::default_audio_cache_dir(),
        );
        let strings = strings::project_table(self.settings.language.as_deref());
        self.gpu
            .output
            .window
            .set_title(&hints::race_title(&strings));
        println!(
            "\n{}{}",
            hints::race_keys(&strings),
            hints::esc_to_menu(&strings)
        );
    }

    /// Leaving a campaign cell's race lands on `Cell Selection`, in every
    /// campaign mode.
    ///
    /// **Measured, PPSSPP (USA):** pause, QUIT RACE on a campaign
    /// Single Race and on a Head2Head cell (`grid4_5_2`) both land on
    /// `Cell Selection`, and from the Head2Head cell the cursor is on the
    /// grid's default cell, not the one raced. The authored road is
    /// `Kill Game Transition` -> `Kill Game` -> `Show Unlocks`, whose
    /// `Main Menu Redirect` sends `Main Menu->Mode == FE_RACE_CAM` to
    /// `Cell Selection` (`FUN_088e92f8` enables it; `InGame_Definition.xml`
    /// and the `Show Unlocks` screen in `Data.wad`). Every pause menu's QUIT
    /// row (Single Player, Time Trial, Speed Lap, Tournament) goes to
    /// `Kill Game Transition`, so the other modes follow by the same data;
    /// only Single Race and Head2Head were walked.
    /// `EndRace`'s `RETURN TO GRID` keeps the cell instead
    /// (`Session::return_to_campaign`).
    ///
    /// **Measured, PPSSPP (USA):** a QUIT RACE from a Time Trial and from a
    /// Single Race cell reopens `Cell Selection` on the cell raced, and so does
    /// a finished race, because the slot is shared and outlives the race
    /// (`docs/ui/campaign-screens.md`, "The original's rules, read off the
    /// running game"). Launching a cell here files the campaign's shared cursor
    /// slot, so the restore inside `open_cell_selection` does the same (when
    /// the cell shows no lock glyph). The Head2Head reading above, which saw
    /// the default cell, was not reproduced and is the one case left open
    /// (`campaign_cursor_ground_truth`).
    ///
    /// **Chosen, not measured:** on a title without a pause screen escape is
    /// the pause menu's QUIT RACE row and the race is discarded rather than
    /// parked - a campaign race cannot be resumed from the menus the way a
    /// custom one can. Where the title has one (`Title::pause_menu`) escape
    /// opens it and its QUIT RACE row comes here
    /// ([`Session::quit_parked_race`]). The result capture at the top of [`Session::escape`]
    /// has already run, so a Speed Lap or Time Trial best is kept. HD and
    /// Fury keep the raced cell under the cursor (chosen, nothing measured).
    pub(super) fn quit_campaign_race(
        &mut self,
        cell: &str,
        difficulty: Option<oag_tables::race_campaign::Difficulty>,
    ) {
        // Wipeout Pure's chain has no screen to come back to: every way out of its race lands
        // on `Main Menu` (`docs/formats/pure-campaign.md`, "After a race").
        let chain = self
            .shell
            .as_ref()
            .is_some_and(|shell| shell.title.campaign.list_entry.is_some());
        if chain {
            info!("leaving the chain's race for the main menu");
        } else {
            info!("leaving the campaign race for Cell Selection");
        }
        self.leave_finished_race();
        drop(self.stack.take_paused_race());
        if !chain {
            self.reopen_cell_selection(cell, difficulty, true);
        }
    }

    /// The Android system Back (gesture or key): exactly [`Self::escape`],
    /// except that it never quits.
    ///
    /// **Chosen, not measured.** On the front end's root page, the disc
    /// chooser, the boot movies and `PRESS START` there is no level behind,
    /// and Android's own convention would hand the phone back to its launcher.
    /// A swipe by accident closing the game is worse than one that does
    /// nothing, and the root has a QUIT row for the player who means it, so
    /// those places ignore Back. In a race it is the pause menu: escape parks
    /// the race and opens the menus, and backing out of them resumes it.
    pub(crate) fn back(&mut self) {
        debug!("system back");
        // Abandoning a benchmark is its own exit, and a run started on the command line has
        // nothing behind it, so it ends the process.
        if self.on_benchmark() {
            self.escape_benchmark();
            return;
        }
        let was_quitting = self.quit;
        self.escape();
        self.quit = was_quitting;
    }

    /// What escape does, which is **back one level** and not quit.
    ///
    /// One rule, five places it lands:
    ///
    /// - on a screen over the menus (ADR-0104), it is that screen's own BACK: a step back
    ///   inside it, or at its first step a pop off the activity stack to what it was pushed
    ///   over. A modal prompt over a screen that yields to it takes the key first;
    /// - in the menus, it pops a page, exactly as circle does. On the root page
    ///   `Menu::back` raises `Closed`, which means "there is nothing behind the
    ///   menus" - which quits, unless a race is parked underneath, in which
    ///   case there is, and that fourth place is [`Session::resume_race`];
    /// - in a race, it hands the window back to the menus;
    /// - in the front end, in the disc chooser, or in a `--race` run that never
    ///   had menus, there is no level behind and it quits. The chooser is the
    ///   clearest case of the rule rather than an exception to it: it is the
    ///   first thing a run shows, so behind it is the desktop.
    ///
    /// **Leaving a race parks it, unless the race is over.** A race still
    /// running is kept under the menus on the stack rather than dropped, and
    /// backing all the way out of the menus resumes it exactly where it was
    /// left - a player who backs out mid-race expects to be able to get back
    /// to it. A finished race is different: there is a results table behind it
    /// rather than a track, and nothing there to resume into, so that one is
    /// still discarded the way every race used to be.
    pub(crate) fn escape(&mut self) {
        // A network race whose link is gone: BACK gives up the wait and leaves it.
        if self.give_up_reconnecting() {
            return;
        }
        if self.leave_loading_race() || self.asks_before_leaving() {
            return;
        }
        // An attract demo is left, not parked: a wallpaper quits instead.
        if self.in_demo() {
            self.escape_demo();
            return;
        }
        // A benchmark is left, not parked: the stats screen's BACK, or no result.
        if self.in_benchmark() || self.on_benchmark_screen() {
            self.escape_benchmark();
            return;
        }
        // Photo mode is a level of its own: escape leaves it, back to the race it holds, and
        // goes no further. **Chosen, not measured.**
        if self.photo.is_some() {
            self.leave_photo();
            return;
        }
        // A recording being watched is left for the REPLAYS page: nothing to save, nothing parked.
        if self.viewer.is_some() {
            self.leave_viewer();
            return;
        }
        // **The other capture site** - see `crate::records`'s own module
        // doc for why there have to be two. This one exists for the three
        // modes `Session::frame`'s finish-transition arm can never reach:
        // `SpeedLap` and `Zone` never set `RaceSim::finished` at all, and an
        // abandoned `TimeTrial` leaves through here too. Guarded by
        // `result_saved` the same way the other site is, so a race that
        // already saved on finishing and is *then* escaped from its own
        // results table does not write the file a second time for nothing
        // new to say.
        //
        // Read into locals and the borrow of `self.stack` ended before
        // `self.records` is touched - the same borrow-splitting
        // `Session::frame`'s own capture uses, and for the same reason:
        // `stage` and `self.records` are different fields of the same
        // `self`, so the first has to stop being borrowed before the second
        // can be.
        self.capture_race_result();

        // A running unpack takes escape whole: it stops the unpack and does not quit.
        if let Stage::Launcher(stage) = self.stack.top_mut()
            && (stage.launcher.cancel_index() || stage.launcher.escape_add())
        {
            return;
        }
        // A screen over the menus takes escape as its own Back: a step back inside it (`Cell
        // Selection` to `Grid Selection`), or a pop. A prompt over a screen that yields to it
        // takes it first, below.
        if self.screen_takes_input() {
            self.screen_back();
            return;
        }
        // 2048's touch front end (its campaign map, Team, Options...) answers Back with the
        // pad's back button, which steps to the screen behind: so Escape and the system Back
        // are that press, tapped onto the controls for the frontend's next tick.
        if let Stage::Frontend(stage) = self.stack.top()
            && stage.frontend.steps_back()
        {
            let back = self.roles().back;
            self.controls.tap(back);
            return;
        }
        // Collected before anything else touches `self`: `handle_menu` takes
        // `&mut self` and the events borrow the stage.
        let paused = self.stack.paused_race().is_some();
        if let Some(stage) = self.stack.menus_mut() {
            // **A modal prompt takes escape first, and takes it whole.**
            // `Menu::back` is called here out of band with the tick loop -
            // see its own doc - so without this, escape over an open keyboard
            // would pop the page *behind* the overlay and leave the prompt
            // hanging over a page it was never opened from. Cancelling is
            // also what escape means in the one other modal state this build
            // has: `rebind::Capture::Cancel`.
            if let Some(prompt) = stage.prompt.take() {
                // Escape is the failed save's "continue": left unanswered it would ask again.
                if let crate::app::overlay::Purpose::SaveFailed(source) = prompt.purpose {
                    self.save_answered(source, false);
                }
                return;
            }
            if stage.drops_presses() {
                return;
            }
            let before = stage.menu.page().id.clone();
            let leaving = stage.leaving_page(&|button| self.controls.bound_keys(button), paused);
            stage.menu.take_step();
            let events = stage.menu.back();
            if stage.menu.page().id != before {
                stage.begin_change(leaving);
            }
            for event in events {
                self.handle_menu(&event);
            }
            return;
        }

        // A finished race off the 2048 map leaves as its end pages' exit does, back to the
        // map: its Escape and the built-in results table's dismissal come through here.
        if self.shell.is_some()
            && matches!(self.stack.top(), Stage::Race(stage)
                if stage.race.core.sim.finished() && stage.run.origin == Some(Origin::CampaignMap))
        {
            self.leave_finished_race();
            return;
        }

        if self.shell.is_some()
            && let Stage::Race(stage) = self.stack.top()
            && !self.pause_screen_applies(stage)
            && let RaceExit::CellSelection { cell, difficulty } = race_exit(
                stage.run.origin,
                stage.run.campaign_cell.as_ref(),
                stage.run.campaign_difficulty,
            )
        {
            self.quit_campaign_race(&cell, difficulty);
            return;
        }

        if matches!(self.stack.top(), Stage::Race(_)) && self.shell.is_some() {
            info!("leaving the race");
            // Before `open_menus`, not after: the menu voice this resumes has
            // to be sounding by the time the menus themselves draw. See
            // `Audio::pause_race_music`. A title's own pause screen is silent
            // instead (`Audio::hold_race_music`).
            let pause_screen =
                matches!(self.stack.top(), Stage::Race(stage) if self.pause_screen_applies(stage));
            if pause_screen {
                self.audio.hold_race_music();
            } else {
                self.audio.pause_race_music();
            }
            self.save_race_music();
            // The engine is a *held* voice - `~ENGINE` - so leaving the race
            // has to release it. Without this the menus hum.
            // A pause screen keeps the race: the cues still sounding (the countdown's
            // voice, the flyby's, a weapon, the announcer) wait with it and go on when it
            // resumes.
            if pause_screen {
                self.audio.park_race_sfx();
                debug!(
                    "pause: {} race voice(s) held",
                    self.audio.held_race_voices()
                );
            } else {
                self.audio.stop_race_sfx();
            }
            match self.open_menus() {
                Ok(()) => println!("\n{}", self.shell_keys_hint()),
                // Reported rather than fatal, and then it quits: a race whose
                // menus cannot be rebuilt has nothing left to offer, but a
                // window that vanished with no message would read as a crash.
                Err(e) => {
                    error!("cannot return to the menus: {e:#}");
                    self.quit = true;
                }
            }
            return;
        }

        self.quit = true;
    }
}

impl Session {
    /// A Speed Lap event's RESTART keeps the best lap and its ghost, as the original's does, and
    /// still no medal (`docs/ghidra/functions/vita-2048-eu-v104/pause-quit.md`, "Restart").
    pub(crate) fn keep_restarted_lap(&mut self) {
        if self.race_is_unofficial() || self.net.is_some() {
            return;
        }
        let Some(stage) = self.stack.paused_race_mut() else {
            return;
        };
        if !stage.result_held_to_race_end()
            || stage.race.core.sim.world.mode() != oag_race::Mode::SpeedLap
        {
            return;
        }
        crate::app::race_stage::ghost::save(&mut stage.race, &stage.result_key);
        let key = stage.result_key.clone();
        let observation = oag_records::Observation {
            campaign_medal: None,
            ..stage.observation()
        };
        self.records
            .record_run(key, observation, &mut stage.run.filed.counted);
        records::save_in_background(&self.records);
    }

    /// A network race counts in the lifetime statistics (laps, race time) and pays the team's
    /// loyalty, and nothing else: no record, medal or ghost. This machine's craft only, at the
    /// finish and on leaving for the menus. A race that finished is counted and paid once; a
    /// filing while it still runs adds only what came since and pays nothing. Not on a lost
    /// device: that run can REJOIN, and would count twice
    /// (`docs/architecture/persistence.md`, "Network races").
    pub(crate) fn count_network_race(&mut self) {
        if self.net.is_none() || self.race_is_unofficial() {
            return;
        }
        let Stage::Race(stage) = self.stack.top_mut() else {
            return;
        };
        if stage.result_saved || stage.race.view_state().viewport_count() > 1 {
            return;
        }
        stage.result_saved = stage.race.core.sim.finished();
        let observation = stage.observation();
        let options = stage.run.options.as_ref().or(self.race_options.as_ref());
        if let (true, Some(shell), Some(options)) =
            (stage.result_saved, self.shell.as_ref(), options)
        {
            super::loyalty_award::bank_race(
                &mut self.records,
                shell.title,
                options.team.as_deref(),
                stage,
                observation.laps_completed,
            );
        }
        self.records.count_run(
            &stage.result_key,
            &observation,
            &mut stage.run.filed.counted,
        );
        records::save_in_background(&self.records);
    }

    /// Writes the race on screen into the records and the ghost, as leaving it does: the second
    /// capture site, for the modes the finish never reaches (`SpeedLap`, `Zone`) and an abandoned
    /// `TimeTrial`. Guarded by `result_saved`, so a race that saved on finishing writes nothing
    /// twice. A lost device calls it too (`Session::device_check`).
    pub(crate) fn capture_race_result(&mut self) {
        // A network race files no record and no ghost, left or finished (`docs/networking/README.md`,
        // "Held fixed in a network race"); `count_network_race` keeps its statistics.
        let unofficial = self.race_is_unofficial() || self.net.is_some();
        if let Stage::Race(stage) = self.stack.top_mut()
            && !unofficial
            && !stage.result_held_to_race_end()
        {
            crate::app::race_stage::ghost::save(&mut stage.race, &stage.result_key);
        }
        let campaign_title = self.campaign_title();
        if let Stage::Race(stage) = self.stack.top_mut()
            && !unofficial
            && !stage.result_saved
            // Not a split screen's: see the finish site in `Session::frame`.
            && stage.race.view_state().viewport_count() <= 1
        {
            let key = stage.result_key.clone();
            if stage.campaign_2048_event.is_some() && !stage.race.core.sim.finished() {
                log::debug!(
                    "event: paused unfinished, medal met so far {:?}",
                    stage.observation().campaign_medal
                );
            }
            // Only the play statistics move; the finish files the rest.
            if stage.result_held_to_race_end() {
                let observation = stage.observation();
                self.records
                    .count_run(&key, &observation, &mut stage.run.filed.counted);
                records::save_in_background(&self.records);
                return;
            }
            stage.result_saved = true;
            let forfeited = stage.race.core.result_forfeited();
            let observation = stage.observation();
            let cell_row = stage.run.campaign_cell.as_ref().filter(|_| !forfeited);
            if let (Some(cell), Some(launch)) = (cell_row, stage.run.campaign_custom.as_ref()) {
                launch.record_result(
                    &mut self.records,
                    &cell.name,
                    stage.campaign_tier_name().as_deref(),
                    observation.campaign_difficulty,
                );
            }
            let cell_name = cell_row
                .filter(|_| stage.run.campaign_custom.is_none())
                .map(|cell| cell.name.clone());
            if let Some(progress) = stage.campaign_2048_event.as_ref() {
                stage.run.filed.record_2048(
                    &mut self.records,
                    campaign_title.as_deref().unwrap_or(&key.title),
                    &progress.name,
                    &observation,
                );
            }
            // Kept for the finish, before this filing moves it.
            stage.run.filed.row_before(&self.records, &key);
            // A mod campaign's medal lives only under its own title.
            let observation = oag_records::Observation {
                campaign_medal: observation
                    .campaign_medal
                    .filter(|_| stage.run.campaign_custom.is_none()),
                ..observation
            };
            let title = campaign_title.as_deref().unwrap_or(&key.title).to_owned();
            oag_raceplay::campaign::filing::file_run(
                &mut self.records,
                key,
                observation,
                &mut stage.run.filed.counted,
                cell_name
                    .as_deref()
                    .map(|cell| oag_raceplay::campaign::filing::Row {
                        title: &title,
                        cell,
                    }),
            );
            records::save_in_background(&self.records);
        }
    }
}

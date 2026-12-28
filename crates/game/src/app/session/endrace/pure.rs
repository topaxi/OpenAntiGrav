//! Builds and drives Wipeout Pure's end-of-race screens - the
//! `oag_title::EndRaceDialect::Pure` counterpart of [`super::super::endrace`]. The runtime is
//! `crate::app::race_stage::endrace_pure::PureRuntime`.

use log::warn;

use crate::app::race_stage::endrace_pure::{PureRuntime, Rebuild};
use crate::app::race_stage::endrace_touch::EndRace;
use crate::app::stage::Stage;
use crate::endrace::own::OwnRun;
use oag_gameplay::input::Button;
use oag_raceplay::pure_pages::{Facts, model, shown_medal};
use oag_ui_screens::endrace::pure::{Choice, Press};

use super::super::Session;
use super::prefetch::EndRaceBuilt;

impl Session {
    /// [`Session::build_endrace`]'s Pure branch, reached once per finished race from its
    /// guards: words the race and builds the runtime over what the worker prepared.
    /// Any failure marks the race `endrace_unavailable` so the built-in results table stays,
    /// and says why.
    pub(in crate::app::session) fn build_endrace_pure(&mut self) {
        let Stage::Race(stage) = self.stack.top() else {
            return;
        };
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let title = shell.title;
        // The pages summarise one racer, so for a race several people flew the built-in table,
        // which names every person, stays. Chosen, not measured: the original's split screen
        // is not read.
        let several_over_the_network = (self.net.is_some() || stage.watching)
            && stage
                .race
                .core
                .results()
                .is_some_and(|board| board.persons() > 1);
        if stage.race.view_state().viewport_count() > 1 || several_over_the_network {
            log::debug!("several people: keeping the built-in results table over Pure's screens");
            self.mark_endrace_unavailable();
            return;
        }
        let board = stage.race.core.results().cloned();
        let own = OwnRun::of(&stage.race);
        let laps: Vec<u32> = own.standing.lap_splits.iter().flatten().copied().collect();
        let zone = (stage.race.core.sim.world.mode() == oag_race::Mode::Zone).then(|| {
            oag_ui_screens::endrace::build::zone_results(
                &own.state,
                own.stats.perfect_zones,
                own.stats.top_speed_kmh(),
            )
        });
        let roster = stage.race.core.slot_teams().to_vec();
        let observation = stage.observation();
        let teams = shell.team_details.clone();
        let medal = shown_medal(
            stage.run.campaign_cell.is_some().then(|| {
                observation
                    .campaign_medal
                    .map(crate::app::race_stage::endrace::to_campaign_medal)
            }),
            &stage.race.core,
            title,
            stage
                .kept
                .as_ref()
                .and_then(|kept| kept.track_stats.as_ref()),
            &stage.result_key.class,
        );
        let facts = Facts {
            board: board.as_ref(),
            roster: &roster,
            teams: &teams,
            laps: &laps,
            zone: zone.clone(),
            tournament: stage.run.tournament.as_ref(),
            medal,
        };
        let strings = shell.strings.clone();
        let words = model(&facts, title, &strings);
        let rebuild = Rebuild {
            title,
            roster: roster.clone(),
            teams: teams.clone(),
            laps: laps.clone(),
            zone,
            tournament: stage.run.tournament.clone(),
            medal: facts.medal,
            revision: stage.race.core.results_revision(),
        };
        let next_leg = words.plan.tournament == Some(oag_ui_screens::endrace::pure::Leg::HasNext);
        let Some(EndRaceBuilt::Pure(prep)) = self.take_endrace_prep() else {
            self.mark_endrace_unavailable();
            return;
        };
        if next_leg {
            crate::app::race_cache::between_races();
            self.start_next_leg_read_ahead();
        }
        let mut runtime = PureRuntime::new(*prep, words, rebuild, strings);
        if let Stage::Race(stage) = self.stack.top_mut() {
            if stage.watching {
                runtime.read_only();
            }
            stage.endrace = Some(EndRace::Pure(Box::new(runtime)));
        }
    }

    /// One tick of the open screens: the pad, the pointer and the clock. Cross or Start turns a
    /// page or takes the menu's row; Up and Down move the cursor; a click does the same.
    pub(super) fn tick_endrace_pure(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let mut presses = Vec::new();
        for (button, press) in [
            (Button::Up, Press::Up),
            (Button::Down, Press::Down),
            (Button::Cross, Press::Confirm),
            (Button::Start, Press::Confirm),
        ] {
            if self.controls.buttons_mut().take(button) {
                presses.push(press);
            }
        }
        let Stage::Race(stage) = self.stack.top_mut() else {
            return;
        };
        let Some(EndRace::Pure(runtime)) = stage.endrace.as_mut() else {
            return;
        };
        runtime.tick();
        let mut choice = None;
        for press in presses {
            choice = choice.or(runtime.press(press));
        }
        choice = choice.or(runtime.pointer(pointer));
        if let Some(choice) = choice {
            self.take_pure_choice(choice);
        }
    }

    /// What a menu row does: the finished race's own relaunch and leave paths, no second one.
    /// Leaving runs `Show Unlocks` over the main menu ([`Session::leave_race`]); RACE AGAIN and
    /// NEXT RACE do not pass through it (**chosen, not measured**: the original's own order for
    /// them was not walked).
    fn take_pure_choice(&mut self, choice: Choice) {
        match choice {
            Choice::ReturnToMainMenu | Choice::QuitTournament => self.leave_finished_race(),
            Choice::RaceAgain => self.race_again(),
            Choice::NextRace => {
                if self.tournament_has_next_leg() {
                    self.advance_tournament_leg();
                } else {
                    self.next_single_race();
                }
            }
        }
    }

    /// `Next Race` after a Single Race: the next circuit of the list the CIRCUIT row shows
    /// (`next_circuit`), past the ones the profile has not opened, raced as the finished race
    /// was (same mode, class and craft). A
    /// campaign event's medal belongs to its
    /// own circuit, so the next race carries no cell and judges nothing.
    fn next_single_race(&mut self) {
        let Some(mode) = self.race_options.as_ref().map(|options| options.mode) else {
            return;
        };
        let gate = self.unlock_gate();
        let class = self.pending_race().class;
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let campaign_title = oag_records::campaign_title(shell.title, shell.platform);
        let raced = oag_raceplay::campaign::unlock::Raced {
            mode,
            class: class.trim(),
        };
        let after: Vec<String> = shell
            .tracks_for(mode)
            .iter()
            .filter(|(track, _)| gate.offers(track, &self.records, &campaign_title, raced))
            .map(|(track, _)| track.entry_name())
            .collect();
        if after.is_empty() {
            warn!("Next Race with no circuit list - ignoring");
            return;
        }
        self.rerun_race_on_screen();
        let Some(run) = self.run.as_mut() else {
            return;
        };
        run.campaign_cell = None;
        let Some(options) = run.options.as_mut() else {
            return;
        };
        options.track =
            oag_ui_screens::endrace::pure::next_circuit(&after, options.track.as_deref()).cloned();
        self.finish_launch();
    }
}

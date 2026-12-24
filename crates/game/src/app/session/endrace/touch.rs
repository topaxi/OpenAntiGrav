//! Builds and drives Wipeout 2048's end-of-race pages - the
//! `oag_title::EndRaceDialect::Touch` counterpart of
//! [`super::endrace`]. The runtime is
//! `crate::app::race_stage::endrace_touch::TouchRuntime`.

use crate::endrace::touch::{Facts, event_outcome, summary, xp_result, zone_battle_results};
use oag_gameplay::input::Button;
use oag_ui_screens::endrace::TouchResults;
use oag_ui_screens::endrace::touch::{Hit, Tone};

use crate::app::race_stage::endrace_touch::{Action, EndRace, Press, TouchRuntime};
use crate::app::session::endrace::prefetch::EndRaceBuilt;
use crate::app::stage::Stage;

use super::Session;

impl Session {
    /// [`Session::build_endrace`]'s touch branch, reached once per finished
    /// race from its guards: takes the pages the worker built while the race ran,
    /// words the race and puts the runtime together. Any failure marks the race
    /// `endrace_unavailable` so the built-in results table stays; the worker says why.
    pub(super) fn build_endrace_touch(&mut self) {
        let Stage::Race(stage) = self.stack.top() else {
            return;
        };
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        // The pages summarise one racer (their place, medal and records), so for a
        // race several people flew they would be slot 0's alone: the built-in
        // table, which names every person, stays instead. Chosen, not measured -
        // 2048's own split screen is not read. A network race several people flew is the same:
        // each person is named on that table by the name they raced under.
        let several_over_the_network = (self.net.is_some() || stage.watching)
            && stage
                .race
                .core
                .results()
                .is_some_and(|board| board.persons() > 1);
        // A network Tournament's standings are on that table too, whoever is left in it.
        let tournament = self
            .net
            .as_ref()
            .is_some_and(|net| net.params().series.is_some());
        if stage.race.view_state().viewport_count() > 1 || several_over_the_network || tournament {
            log::debug!("several people: keeping the built-in results table over the touch pages");
            self.mark_endrace_unavailable();
            return;
        }
        let facts = Facts::from_race(
            &stage.race,
            stage
                .campaign_2048_event
                .as_ref()
                .or(stage.watched_event.as_ref())
                .and_then(|progress| progress.objectives),
        );
        let strings = shell.strings.clone();
        let xp = stage
            .xp_banked
            .zip(
                stage
                    .campaign_2048_event
                    .as_ref()
                    .and_then(|progress| progress.xp_ranks.as_ref()),
            )
            .and_then(|(banked, ranks)| xp_result(banked, ranks, &strings));
        let place = event_outcome(&stage.race).place;
        let mut model = summary(&facts, &strings, xp);
        if let Some(field) = zone_battle_results(&stage.race, shell.title) {
            model.results = Some(TouchResults::ZoneBattle(field));
        }
        let Some(EndRaceBuilt::Touch(prep)) = self.take_endrace_prep() else {
            self.mark_endrace_unavailable();
            return;
        };
        if let Stage::Race(stage) = self.stack.top_mut() {
            // The announcer's verdict, once, as the summary writes its medal caption
            // (`docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md`, "Pass and elite"). Silent
            // where the race loaded no line.
            let verdict = match model.tone {
                _ if stage.watching => None,
                Tone::Pass => Some(oag_gameplay::cue::Cue::PassVoice),
                Tone::Elite => Some(oag_gameplay::cue::Cue::ElitePassVoice),
                Tone::Fail | Tone::Unjudged => None,
            };
            if let Some(cue) = verdict {
                stage.race.core.raise_cue(cue);
            }
            // The lines an HD-lineage race ends with that only the results know of
            // (`docs/ghidra/functions/vita-2048-eu-v104/hd-lineage-sounds.md`, "Announcer").
            // Raised here rather than on the finishing tick, chosen.
            if !stage.watching && stage.race.sounds().lineage_voices.is_some() {
                let last_round = stage
                    .run
                    .tournament
                    .as_ref()
                    .is_some_and(oag_raceplay::tournament::Progress::is_last_leg);
                let medal = stage.observation().campaign_medal;
                for cue in crate::endrace_voice::lineage_result_cues(last_round, medal) {
                    stage.race.core.raise_cue(cue);
                }
            }
            let mut runtime = TouchRuntime::new(*prep, model, strings, place);
            if stage.watching {
                runtime.read_only();
            }
            stage.endrace = Some(EndRace::Touch(Box::new(runtime)));
        }
    }

    /// One tick of the open pages: the pad, the pointer and the clock.
    ///
    /// **Pad is chosen, not measured**: the original is a touch screen.
    /// Left/Right move the cursor between the two tiles, Up/Down turn the page,
    /// Cross or Start press the tile under the cursor.
    pub(super) fn tick_endrace_touch(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let mut presses = Vec::new();
        for (button, press) in [
            (Button::Left, Press::Sideways),
            (Button::Right, Press::Sideways),
            (Button::Up, Press::Previous),
            (Button::Down, Press::Next),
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
        let Some(EndRace::Touch(runtime)) = stage.endrace.as_mut() else {
            return;
        };
        let hit = runtime.pointer_hit(pointer);
        let flow = runtime.flow_mut();
        flow.tick();
        let mut action = None;
        for press in presses {
            action = action.or(flow.press(press));
        }
        match hit {
            Some(Hit::Tile(button)) => action = action.or(flow.tap_tile(button)),
            Some(Hit::Panel) => flow.tap_panel(),
            None => {}
        }
        let sounds: Vec<_> = flow
            .take_sounds()
            .map(oag_ui::menu::nav::Nav::Touch)
            .collect();
        let results_opened = flow.take_results_opened();
        if let Some(cue) = results_opened
            .then(|| stage.race.place_voice(runtime.place()))
            .flatten()
        {
            stage.race.core.raise_cue(cue);
        }
        self.play_navs(sounds);
        match action {
            Some(Action::Exit) => self.leave_finished_race(),
            Some(Action::Restart) => self.race_again(),
            None => {}
        }
    }
}

//! A 2048 campaign event on a title whose results screen has a group of its own for it
//! (Omega): which races it is shown for, and what it is filled with.

use oag_ui_screens::endrace::touch::Tone;

use super::Session;
use crate::app::race_stage::endrace::EndRaceRuntime;
use crate::app::stage::Stage;
use crate::endrace::touch::{Facts, summary, xp_result};

/// The modes `FUN_014c52e0` titles and judges (`docs/ui/endrace-screens.md`, "Omega's 2048
/// event page"). Its Detonator branch (mode `4`) shows a race time where the medal goes,
/// which no 2048 event reaches; any other mode was not read.
fn mode_is_read(mode: oag_race::Mode) -> bool {
    matches!(
        mode,
        oag_race::Mode::SingleRace
            | oag_race::Mode::TimeTrial
            | oag_race::Mode::SpeedLap
            | oag_race::Mode::Zone
            | oag_race::Mode::Eliminator
    )
}

impl Session {
    /// Whether this race's event page is the one to show: a title with the groups, one person,
    /// no network race, and a mode the group was read for.
    pub(super) fn event_page_fits(&self) -> bool {
        let Stage::Race(stage) = self.stack.top() else {
            return false;
        };
        let has_groups = self.shell.as_ref().is_some_and(|shell| {
            shell
                .title
                .front_end
                .and_then(|front| front.endrace_style)
                .is_some_and(|style| style.events.is_some())
        });
        has_groups
            && self.net.is_none()
            && stage.race.view_state().viewport_count() <= 1
            && mode_is_read(stage.race.core.sim.world.mode())
    }

    /// Fills `runtime`'s event page from the finished race: the verdict, words and XP the
    /// 2048 summary says for the same facts, and the announcer's verdict.
    pub(super) fn show_event_page(&mut self, runtime: &mut EndRaceRuntime) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let strings = shell.strings.clone();
        let Stage::Race(stage) = self.stack.top_mut() else {
            return;
        };
        let progress = stage
            .campaign_2048_event
            .as_ref()
            .or(stage.watched_event.as_ref());
        let facts = Facts::from_race(&stage.race, progress.and_then(|p| p.objectives));
        let xp = stage
            .xp_banked
            .zip(progress.and_then(|p| p.xp_ranks.as_ref()))
            .and_then(|(banked, ranks)| xp_result(banked, ranks, &strings));
        let model = summary(&facts, &strings, xp);
        // `FUN_014c52e0` plays `RACE_Pass` or `RACE_Elite_pass` as it writes the medal; silent
        // where the race loaded no line.
        let cue = match model.tone {
            _ if stage.watching => None,
            Tone::Pass => Some(oag_gameplay::cue::Cue::PassVoice),
            Tone::Elite => Some(oag_gameplay::cue::Cue::ElitePassVoice),
            Tone::Fail | Tone::Unjudged => None,
        };
        if let Some(cue) = cue {
            stage.race.core.raise_cue(cue);
        }
        runtime.show_event(model);
    }
}

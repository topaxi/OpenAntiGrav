//! A network Tournament's end screens: the standings off the server's board, NEXT RACE, and the
//! leg that starts by itself (`docs/networking/tournament.md`). Offline Tournaments are
//! `session::tournament`.

use web_time::{Duration, Instant};

use oag_gameplay::input::Button;

use crate::scoreboard::FINAL_HOLD_TICKS;

use super::Session;
use super::menus::combine_variant;
use crate::app::race_stage::endrace_touch::EndRace;
use crate::app::stage::Stage;

/// How long the results stay before the next leg is asked for by itself. Chosen: under the
/// lobby's and the LAN host's own waits, so a person who only watches is not left behind.
const NEXT_LEG_AFTER: Duration = Duration::from_secs(40);

/// Drops the circuits `race` does not run a Tournament's race on in `class`.
fn keep_raced(race: &oag_title::RaceDefaults, tracks: &mut Vec<String>, class: &str) {
    let mode = oag_race::Mode::Tournament.name();
    tracks.retain(|track| race.class_refusal(track, mode, class).is_none());
}

impl Session {
    /// The circuits after `track` of the Tournament the RACE page holds: none unless the race
    /// runs as a Single Race (`single`) on a title with a network Tournament and the MODE row
    /// is Tournament.
    pub(super) fn tournament_legs(&self, single: bool, track: &str) -> Vec<String> {
        let Some(shell) = self.shell.as_ref() else {
            return Vec::new();
        };
        if !single || !self.settings.race.picks_tournament() || self.tournament_title().is_none() {
            return Vec::new();
        }
        let mut tracks: Vec<String> = shell
            .tracks
            .iter()
            .map(|(track, _)| track.entry_name().to_string())
            .collect();
        let first = if track.is_empty() {
            tracks.first().map_or("", String::as_str)
        } else {
            track
        };
        // A room open to the family takes only the circuits its titles share, round that list.
        let class = &self.settings.race.class;
        let shared = |track: &str| {
            shell
                .half
                .is_some_and(|half| half.shares(track, "tournament", class).is_some())
        };
        let (team, ..) = combine_variant(
            shell.title,
            &self.settings.race.team,
            &self.settings.race.variant,
        );
        let mixed = shell.half.is_some_and(|half| half.flies(&team)) && shared(first);
        let first = first.to_string();
        if mixed {
            tracks.retain(|track| shared(track));
        }
        keep_raced(shell.title.race, &mut tracks, class);
        crate::online_screen::tournament_legs(&tracks, &first, &self.settings.race.tournament_races)
    }

    /// Whether the race on screen is a network Tournament's leg with another to come.
    pub(super) fn net_has_next_leg(&self) -> bool {
        self.net
            .as_ref()
            .and_then(|net| net.params().series.as_ref())
            .is_some_and(|series| !series.is_last_leg())
    }

    /// One tick of a network Tournament's end screens: the standings page is retaken, and
    /// the next leg is asked for once the results have stood long enough. `true` once it was,
    /// the race being gone.
    pub(super) fn tick_net_tournament(&mut self) -> bool {
        let Some(net) = self.net.as_ref() else {
            self.net_results_since = None;
            return false;
        };
        let Some(series) = net.params().series.as_ref() else {
            self.net_results_since = None;
            return false;
        };
        let Some(title) = self.shell.as_ref().map(|shell| shell.title) else {
            return false;
        };
        let next = self.net_has_next_leg().then(|| {
            let label = self.shell.as_ref().map_or("NEXT RACE", |shell| {
                shell.strings.get_or_fallback("ER_NEXT_RACE", "NEXT RACE")
            });
            format!("X {}", label.to_uppercase())
        });
        let heading = self.shell.as_ref().map(|shell| {
            shell
                .strings
                .get_or_fallback("ER_TOUR_STAN", "TOURNAMENT STANDINGS")
                .to_string()
        });
        let over = self.net_leg_over();
        let last = next.is_none();
        let lost = net.over().is_some();
        let Stage::Race(stage) = self.stack.top_mut() else {
            return false;
        };
        // Until the server's result is in, Cross does nothing on the built-in table, so it
        // offers nothing: taken on from there, a person would never see the standings. The
        // last standings are the server's on either surface, never this machine's guess.
        if !over && (last || stage.endrace.is_none()) {
            if stage.endrace.is_none()
                && let Some(table) = stage.scoreboard.as_mut()
            {
                table.set_series(crate::scoreboard::Series {
                    standings: Vec::new(),
                    heading: String::new(),
                    // With the link gone no result is coming, and leaving is all there is.
                    next: (!lost).then(String::new),
                });
            }
            return false;
        }
        let Some(board) = stage.race.core.results() else {
            return false;
        };
        let roster = crate::results_tables::team_keys(title, stage.race.core.slot_teams());
        let rows = crate::results_tables::standings_rows(
            board,
            &roster,
            &series.totals,
            net.server_board().as_ref(),
        );
        match stage.endrace.as_mut() {
            Some(EndRace::Disc(endrace)) => endrace.set_standings(rows),
            Some(_) => {}
            // The built-in table, where a title's own end screens sum up one racer.
            None => {
                let strings = self.shell.as_ref().map(|shell| &shell.strings);
                let standings = crate::scoreboard::standings_of(rows, |team| {
                    strings.map_or(team, |s| s.get_or_id(team)).to_string()
                });
                if let (Some(table), Some(heading)) = (stage.scoreboard.as_mut(), heading) {
                    table.set_series(crate::scoreboard::Series {
                        standings,
                        heading,
                        next,
                    });
                    table.tick_series();
                }
            }
        }
        // The next leg is asked for only once this one is over for everybody: the host
        // takes a redial then, and the room is open again.
        if !self.net_has_next_leg() || !self.net_leg_over() {
            return false;
        }
        let since = *self.net_results_since.get_or_insert_with(Instant::now);
        if since.elapsed() < NEXT_LEG_AFTER {
            return false;
        }
        self.advance_net_leg();
        true
    }

    /// Whether the race on screen is a network Tournament's last leg with a result to show
    /// or to come. A link that ended with no result holds nothing.
    pub(super) fn net_final_leg(&self) -> bool {
        self.net.as_ref().is_some_and(|net| {
            net.params()
                .series
                .as_ref()
                .is_some_and(|series| series.is_last_leg())
                && (net.over().is_none() || net.server_board().is_some())
        })
    }

    /// Cross, Start or a click on the built-in table: `true` while it does not leave a
    /// Tournament's final results ([`crate::scoreboard::FINAL_HOLD_TICKS`]). HD's own screen
    /// asks the same of itself.
    pub(super) fn swallow_final_confirm(&mut self) -> bool {
        if !self.net_final_leg() {
            return false;
        }
        let Stage::Race(stage) = self.stack.top_mut() else {
            return false;
        };
        stage.endrace.is_none()
            && stage
                .scoreboard
                .as_mut()
                .is_some_and(|table| table.swallow_final_confirm())
    }

    /// Whether Back was pressed while this machine's craft has finished a Tournament's last
    /// race and waits for the others ([`back_leaves_the_wait`]). Called once a tick: it
    /// counts them.
    pub(super) fn leaves_final_wait(&mut self, back: Button, pointer_back: bool) -> bool {
        let own_finished = matches!(self.stack.top(), Stage::Race(stage)
            if stage.race.core.sim.world.race[stage.race.core.player_slot()].finished);
        let Some(net) = &self.net else {
            return false;
        };
        let finished_for = net.count_finished_tick(own_finished);
        // Taken from the first tick of the wait, so no earlier press is carried into it.
        let pressed = own_finished
            && self.net_final_leg()
            && !self.net_leg_over()
            && (self.controls.take_presses(back) != 0 || pointer_back);
        pressed && back_leaves_the_wait(finished_for)
    }

    /// Whether the server's result of this leg is in, everybody having finished.
    pub(super) fn net_leg_over(&self) -> bool {
        self.net
            .as_ref()
            .is_some_and(|net| net.server_board().is_some())
    }

    /// Whether this leg's result will never come: the race's link ended without it.
    pub(super) fn net_leg_dead(&self) -> bool {
        self.net
            .as_ref()
            .is_some_and(|net| net.over().is_some() && net.server_board().is_none())
    }

    /// NEXT RACE, or the wait running out: online, the room is told and waited in until it
    /// hands off the next leg; on a LAN the host is dialled again. With no result to come it
    /// leaves the Tournament instead, saying why as a race that ended early does.
    pub(super) fn advance_net_leg(&mut self) {
        if self.net_leg_dead() {
            let why = self.net.as_ref().and_then(|net| net.over());
            let early = why.and_then(|why| self.race_ended_early(&why));
            self.leave_finished_race();
            self.say_race_ended(early);
            return;
        }
        if !self.net_leg_over() {
            // Pressed while others still race: the leg is asked for when their result lands.
            self.net_results_since = Instant::now().checked_sub(NEXT_LEG_AFTER);
            return;
        }
        self.net_results_since = None;
        if self.lan.is_some() {
            self.lan_next_leg();
        } else {
            self.online_rematch();
            self.leave_finished_race();
        }
    }
}

/// Whether a Back pressed in a last leg's wait leaves the race: only once this craft has been
/// finished for [`FINAL_HOLD_TICKS`]. Back is also absorb, so one pressed across the line is a
/// pickup being absorbed (`docs/networking/tournament.md`, "The final standings").
fn back_leaves_the_wait(finished_for: u32) -> bool {
    finished_for > FINAL_HOLD_TICKS
}

#[cfg(test)]
mod tests {
    use super::{FINAL_HOLD_TICKS, back_leaves_the_wait};

    #[test]
    fn a_slow_tournament_leaves_out_the_circuit_its_title_refuses() {
        let all: Vec<String> = ["mall", "sol", "square"]
            .map(|name| format!(r"data\environments2048\{name}\track.vex"))
            .into();
        let legs = |class: &str| {
            let mut tracks = all.clone();
            super::keep_raced(oag_omega::TITLE.race, &mut tracks, class);
            tracks
        };
        assert_eq!(legs("RAPIER"), [all[0].clone(), all[2].clone()]);
        assert_eq!(legs("PHANTOM"), all);
    }

    #[test]
    fn back_leaves_the_wait_only_three_seconds_after_the_finish() {
        assert!(!back_leaves_the_wait(0), "still racing");
        assert!(
            !back_leaves_the_wait(1),
            "just finished: that press is an absorb"
        );
        assert!(!back_leaves_the_wait(FINAL_HOLD_TICKS));
        assert!(back_leaves_the_wait(FINAL_HOLD_TICKS + 1), "3 s later");
    }
}

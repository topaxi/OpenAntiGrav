//! What one launched run carries across its stages (ADR-0099, decision 1).
//!
//! A run is what one launch started and every relaunch of it continues: a single race and its
//! RACE AGAINs, a campaign cell, an attract demo, a benchmark. `Session::run` holds the run being
//! launched; the race build moves it into the `RaceStage`, and RACE AGAIN, NEXT RACE and RESTART
//! relaunch from the race's copy (`docs/architecture/navigation-map.md`, "Single-slot holders").

use oag_raceplay as race;

/// The launch slots of one run.
#[derive(Default, Clone)]
pub(crate) struct RunContext {
    /// Which run this is: kept by every relaunch, new for every launch. The stack entries that
    /// belong to the run name it (`crate::app::activity_stack`).
    pub(crate) id: crate::app::activity_stack::RunId,
    /// Where leaving the run lands, when that is not wherever its race would leave to.
    pub(crate) origin: Option<Origin>,
    /// The race options as the launch saw them, before `Session::launch_race`'s per-launch
    /// refresh (seed, language, render profile, mods), which every relaunch runs again. `None`
    /// until the launch reaches `launch_race`, which takes them from `Session::race_options`.
    /// A demo, a benchmark and every relaunch set them beforehand, so the menus' own
    /// `race_options` stay the player's.
    pub(crate) options: Option<race::Options>,
    /// What a Racebox launch asked of the AI (`[ai] driver`, `[ai] prototypes`); `None` on
    /// every other run.
    pub(crate) racebox_ai: Option<crate::app::session::RaceboxAi>,
    /// What the run's last launch built its drawn half for, which RACE AGAIN and RESTART RACE
    /// compare their own with (`Session::race_again`). `None` on a run `launch_race` did not
    /// load.
    pub(crate) drawn: Option<crate::app::session::race_again::DrawnFor>,
    /// The campaign cell this run races. The mirror of `DAT_08b30ffc`,
    /// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "current campaign cell"; not
    /// carried through `race::Options` because nothing in `oag_race`/`oag_gameplay` may know a
    /// campaign exists. `None` on every run but a campaign launch.
    pub(crate) campaign_cell: Option<oag_tables::race_campaign::Cell>,
    /// A mod campaign event's extras for [`Self::campaign_cell`] (ADR-0077): where its medal is
    /// kept, and its AI. `None` for the disc's own.
    pub(crate) campaign_custom: Option<crate::campaign::custom::Launch>,
    /// [`Self::campaign_cell`]'s own difficulty rung, as `Cell Selection` confirmed it. Read by
    /// the medal evaluation and the skill level of the launch.
    pub(crate) campaign_difficulty: Option<oag_tables::race_campaign::Difficulty>,
    /// [`Self::campaign_cell`]'s own resolved AI skill scale (`AI_ResolveSkillScale` against
    /// the rung and the first leg's `stats.xml`), resolved once at the cell's launch and applied
    /// when the race stage is built. `None` whenever [`Self::campaign_difficulty`] is, or the
    /// resolution fell through.
    pub(crate) campaign_ai_skill_scale: Option<f32>,
    /// A downloadable campaign's cell opens no campaign screen, so its scale is resolved from the
    /// `stats.xml` the race load reads (`Session::arrange_race`).
    pub(crate) campaign_skill_from_load: bool,
    /// The downloadable campaign a 2048 tier cell belongs to: its craft fly instead of the
    /// player's pick. Taken by `Session::launch_campaign_race`.
    pub(crate) campaign_add_on: Option<&'static oag_title::AddOn>,
    /// What a mod campaign event replaced in the menus' `race_options`, put back when the menus
    /// return (`Session::restore_campaign_home`) or the next cell launches.
    pub(crate) campaign_home: Option<CampaignHome>,
    /// The Wipeout 2048 campaign event this run starts, by its `SP.xml` name; taken by the
    /// load (`oag_raceplay::load_event`). `None` is an ordinary race.
    pub(crate) pending_event: Option<String>,
    /// The card that event was launched from, which the race load draws behind its box.
    pub(crate) pending_card: Option<oag_ui::frontend::LaunchedCard>,
    /// The card the run was launched from, which every pause screen of its races draws
    /// (2048's `<Callout CurGameMode>`). Kept across relaunches; `None` on a run launched from
    /// no card.
    pub(crate) event_card: Option<oag_ui::frontend::LaunchedCard>,
    /// A Tournament cell's leg list and running standings (`race::tournament::Progress`), from
    /// the cell's launch until its run ends: its last leg's `EndRace Menu` left, a leg that will
    /// not load, Team Selection backed out of, or any other launch. Each leg's relaunch carries
    /// it on; nothing saves it past the run (no `Tournament_SaveProgress`/`_LoadProgress`).
    pub(crate) tournament: Option<race::tournament::Progress>,
    /// What the records already hold of the race being flown. Each race of a run starts it
    /// empty (`Session::arrange_race`).
    pub(crate) filed: Filed,
}

/// What a race has filed so far: a pause files it, and its end files it again.
#[derive(Default, Clone)]
pub(crate) struct Filed {
    pub(crate) counted: oag_records::Counted,
    /// The 2048 event's best medal as it stood before this race's first filing.
    medal_before: Option<Option<oag_records::Medal>>,
    /// The race's records row as it stood before this race's first filing: one row, none
    /// for a key never raced.
    row_before: Option<Option<oag_records::Record>>,
}

impl Filed {
    /// The row `key` held before this race filed anything: what its personal best is judged
    /// against. Asked before every filing, so the first one fixes the answer.
    pub(crate) fn row_before(
        &mut self,
        records: &oag_records::Store,
        key: &oag_records::Key,
    ) -> Option<&oag_records::Record> {
        self.row_before
            .get_or_insert_with(|| records.get(key).cloned())
            .as_ref()
    }

    /// What this race has to announce at its finish: `obs` against [`Self::row_before`], not
    /// against what a pause has since folded in. The results table's "personal best" line is
    /// the one reader.
    pub(crate) fn personal_best(
        &mut self,
        records: &oag_records::Store,
        key: &oag_records::Key,
        obs: &oag_records::Observation,
    ) -> oag_records::PersonalBest {
        let best =
            oag_records::PersonalBest::compare(&key.mode, self.row_before(records, key), obs);
        log::debug!(
            "personal best: lap new {}, total new {}, medal new {}",
            best.lap_improved,
            best.total_improved,
            best.medal_improved,
        );
        best
    }

    /// `records` as the unlock cards' "before" profile: with this event's medal back to what
    /// it was before this race filed anything, which a pause may already have moved.
    pub(crate) fn unlock_baseline(
        &mut self,
        records: &oag_records::Store,
        title: &str,
        cell: &str,
    ) -> oag_records::Store {
        let prior = self.medal_before(records, title, cell);
        let held = records
            .campaign_medal(title, cell)
            .and_then(|row| row.best_medal);
        if held != prior {
            log::debug!("unlocks: a pause had filed {held:?} on {cell}, {prior:?} before it");
        }
        records.with_campaign_medal(title, cell, prior)
    }

    fn medal_before(
        &mut self,
        records: &oag_records::Store,
        title: &str,
        cell: &str,
    ) -> Option<oag_records::Medal> {
        *self.medal_before.get_or_insert_with(|| {
            records
                .campaign_medal(title, cell)
                .and_then(|row| row.best_medal)
        })
    }

    /// Records this race's medal on a 2048 event, and answers the best the event held before
    /// this race filed anything: what its completion XP is paid against, which a pause's
    /// own filing of the medal must not move.
    pub(crate) fn record_2048(
        &mut self,
        records: &mut oag_records::Store,
        title: &str,
        cell: &str,
        observation: &oag_records::Observation,
    ) -> Option<oag_records::Medal> {
        let before = self.medal_before(records, title, cell);
        records.record_campaign(title, cell, observation.campaign_medal, None);
        if observation.finished {
            records.record_campaign_time(title, cell, observation.tick);
        }
        before
    }
}

/// The screen a run returns to when it ends (ADR-0099, decision 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// The REPLAYS page: a recording WATCHed from its list goes back to it.
    Replays,
    /// Whatever the run was pushed over: WATCH REPLAY's end menu.
    Pop,
    /// The 2048 campaign map the event was launched from, on that event's cell
    /// (`Session::show_campaign_map`).
    CampaignMap,
}

/// The race options a mod campaign event replaces: a cross-disc event's
/// sources, an event's AI level.
#[derive(Clone)]
pub(crate) struct CampaignHome {
    pub(crate) source: String,
    pub(crate) craft_source: Option<String>,
    pub(crate) difficulty: oag_ai::Difficulty,
}

impl crate::app::race_stage::RaceStage {
    /// Whether this run files nothing yet: a campaign event of a title that files at the race's
    /// end only ([`oag_title::Campaign::events_file_at_race_end`]), still being raced.
    pub(crate) fn result_held_to_race_end(&self) -> bool {
        self.campaign_2048_event.is_some()
            && self.title.campaign.events_file_at_race_end
            && !self.race.core.sim.finished()
    }
}

impl crate::app::session::Session {
    /// The options of the race on screen, or else of the one being launched: its run's
    /// snapshot, else the menus' own (a watched recording takes no snapshot).
    pub(crate) fn race_options_now(&self) -> Option<&race::Options> {
        self.current_run()
            .and_then(|run| run.options.as_ref())
            .or(self.race_options.as_ref())
    }

    /// The run of the race on screen, else the one being launched, else the race parked behind
    /// the menus'.
    pub(crate) fn current_run(&self) -> Option<&RunContext> {
        match self.stack.top() {
            crate::app::stage::Stage::Race(stage) => Some(&stage.run),
            _ => self
                .run
                .as_ref()
                .or(self.stack.paused_race().map(|stage| &stage.run)),
        }
    }

    /// The campaign cell of the run being launched.
    pub(crate) fn launch_cell(&self) -> Option<&oag_tables::race_campaign::Cell> {
        self.run.as_ref().and_then(|run| run.campaign_cell.as_ref())
    }

    /// The run being launched, started empty when there is none.
    pub(crate) fn run_mut(&mut self) -> &mut RunContext {
        self.run.get_or_insert_default()
    }

    /// NEXT RACE: the run of the race on screen becomes the run being launched,
    /// as it launched. No race on screen leaves no run.
    pub(crate) fn rerun_race_on_screen(&mut self) {
        self.run = match self.stack.top() {
            crate::app::stage::Stage::Race(stage) => Some(stage.run.clone()),
            _ => None,
        };
    }

    /// Ends the run being launched before a new one starts: what a mod campaign event replaced
    /// in the menus' options goes back, and the run is returned.
    pub(crate) fn end_run(&mut self) -> Option<RunContext> {
        self.restore_campaign_home();
        self.run.take()
    }
}

#[cfg(test)]
mod tests {
    use super::Filed;
    use oag_records::{Key, Medal, Observation, Store};

    fn lap(ticks: u32) -> Observation {
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: u64::from(ticks) * 3,
            best_lap_ticks: Some(ticks),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        }
    }

    #[test]
    fn a_pauses_own_lap_is_still_a_personal_best_at_the_finish() {
        let key = Key::new("t", Some("track"), "time_trial", "venom");
        let mut records = Store::default();
        records.record(key.clone(), lap(900));
        let mut filed = Filed::default();
        // Three pauses, then the finish.
        for _ in 0..3 {
            filed.row_before(&records, &key);
            records.record_run(key.clone(), lap(800), &mut filed.counted);
        }
        assert!(filed.personal_best(&records, &key, &lap(800)).lap_improved);
        // The next run is judged against what that one left.
        let mut next = Filed::default();
        assert!(!next.personal_best(&records, &key, &lap(800)).lap_improved);
    }

    fn bronze() -> oag_records::Observation {
        oag_records::Observation {
            finished: false,
            place: None,
            laps_completed: 0,
            tick: 0,
            best_lap_ticks: None,
            campaign_medal: Some(Medal::Bronze),
            campaign_difficulty: None,
            zone: None,
        }
    }

    #[test]
    fn a_2048_event_keeps_its_fastest_finish() {
        let mut records = Store::default();
        let mut file = |finished, tick| {
            let observation = Observation {
                finished,
                tick,
                ..bronze()
            };
            Filed::default().record_2048(&mut records, "t", "event", &observation);
            records
                .campaign_medal("t", "event")
                .and_then(|row| row.best_time_ticks)
        };
        assert_eq!(file(false, 500), None);
        assert_eq!(file(true, 900), Some(900));
        assert_eq!(file(true, 1000), Some(900));
        assert_eq!(file(true, 800), Some(800));
    }

    #[test]
    fn a_medal_a_pause_filed_is_still_new_to_the_unlock_cards() {
        let passed = |records: &Store| {
            records
                .campaign_medal("t", "event")
                .is_some_and(|row| row.best_medal.is_some())
        };
        let mut records = Store::default();
        let mut filed = Filed::default();
        filed.record_2048(&mut records, "t", "event", &bronze());
        assert!(passed(&records));
        assert!(!passed(&filed.unlock_baseline(&records, "t", "event")));
        // A medal the event held before this race is not new.
        let mut next = Filed::default();
        assert!(passed(&next.unlock_baseline(&records, "t", "event")));
    }

    #[test]
    fn a_pauses_own_medal_is_not_the_best_the_race_started_with() {
        let mut records = Store::default();
        let mut filed = Filed::default();
        let mut file = |filed: &mut Filed| filed.record_2048(&mut records, "t", "event", &bronze());
        assert_eq!(file(&mut filed), None, "the pause");
        assert_eq!(file(&mut filed), None, "the finish of the same race");
        assert_eq!(
            file(&mut Filed::default()),
            Some(Medal::Bronze),
            "the next race"
        );
    }
}

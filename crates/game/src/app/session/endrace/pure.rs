//! Builds and drives Wipeout Pure's end-of-race screens - the
//! `oag_title::EndRaceDialect::Pure` counterpart of [`super::super::endrace`]. The runtime is
//! `crate::app::race_stage::endrace_pure::PureRuntime`.

use log::warn;

use crate::app::race_stage::endrace_pure::{Build, PureRuntime, Rebuild, RevealParts};
use crate::app::race_stage::endrace_touch::EndRace;
use crate::app::stage::Stage;
use crate::endrace::pure::{Facts, load, model};
use oag_gameplay::input::Button;
use oag_tables::pure_ai_stats::PureClass;
use oag_ui_screens::endrace::pure::{Choice, Press};

use super::super::Session;

impl Session {
    /// [`Session::build_endrace`]'s Pure branch, reached once per finished race from its
    /// guards: opens the source, reads the screens, words the race and builds the runtime.
    /// Any failure marks the race `endrace_unavailable` so the built-in results table stays,
    /// and says why.
    pub(in crate::app::session) fn build_endrace_pure(&mut self) {
        let Stage::Race(stage) = self.stack.top() else {
            return;
        };
        let (Some(shell), Some(race_options)) = (self.shell.as_ref(), self.race_options.as_ref())
        else {
            return;
        };
        let title = shell.title;
        // The pages summarise one racer, so for a race several people flew the built-in table,
        // which names every person, stays. Chosen, not measured: the original's split screen
        // is not read.
        let several_over_the_network = self.net.is_some()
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
        let Some(entry) = title.front_end.and_then(|f| f.endrace_entry) else {
            warn!("{} names no EndRace definition", title.name);
            self.mark_endrace_unavailable();
            return;
        };
        let board = stage.race.core.results().cloned();
        let standing = &stage.race.core.sim.world.ships[0].standing;
        let laps: Vec<u32> = standing.lap_splits.iter().flatten().copied().collect();
        let world = &stage.race.core.sim.world;
        let zone = (world.primary_race().mode == oag_race::Mode::Zone).then(|| {
            crate::app::race_stage::endrace::zone_results(
                world.primary_race(),
                stage.race.core.run_stats(),
            )
        });
        let roster = stage.race.core.slot_teams().to_vec();
        let observation = stage.observation();
        let facts = Facts {
            board: board.as_ref(),
            roster: &roster,
            laps: &laps,
            zone: zone.clone(),
            tournament: stage.run.tournament.as_ref(),
            medal: observation
                .campaign_medal
                .map(crate::app::race_stage::endrace::to_campaign_medal),
        };
        let strings = shell.strings.clone();
        let words = model(&facts, title, &strings);
        let rebuild = Rebuild {
            title,
            roster: roster.clone(),
            laps: laps.clone(),
            zone,
            tournament: stage.run.tournament.clone(),
            medal: facts.medal,
            revision: stage.race.core.results_revision(),
        };
        let faces = oag_ui_screens::picker::FaceScales {
            default: oag_ui_screens::picker::FaceScales::default_ratio(
                shell.font.line_height,
                shell.menu_font.as_ref().map(|menu| menu.line_height),
                shell.menu_skin.default_face_is_row_face,
            ),
            ..oag_ui_screens::picker::FaceScales::default()
        };
        let grid = [shell.space.size.0, shell.space.size.1];
        let globals: Vec<(String, String)> = shell
            .globals
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let global_refs: Vec<(&str, &str)> = globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let (source, dlc) = (race_options.source.clone(), race_options.dlc.clone());
        let (sprites, space) = (shell.sprites.clone(), shell.space);
        let atlas = shell
            .menu_font
            .clone()
            .unwrap_or_else(|| shell.font.clone());
        let (packs, pure_packs, problems) =
            oag_source::dlc::packs_from_defaults(&dlc, &oag_source::cache::default_dlc_cache_dir());
        for problem in problems {
            warn!("{problem}");
        }
        let mut archives = match oag_source::title::open_source(&source, packs, pure_packs) {
            Ok(opened) => opened.archives,
            Err(error) => {
                warn!("cannot open {source} for Pure's EndRace screens: {error:#}");
                self.mark_endrace_unavailable();
                return;
            }
        };
        let screens = match load(&mut archives, entry, &strings, faces, grid, &global_refs) {
            Ok(screens) => screens,
            Err(error) => {
                warn!("{error:#} - keeping the built-in results table");
                self.mark_endrace_unavailable();
                return;
            }
        };
        let reveal = title
            .front_end
            .map(|front_end| front_end.root)
            .and_then(|root| {
                crate::endrace::pure::load_reveal(
                    &mut archives,
                    root,
                    &strings,
                    faces,
                    grid,
                    &global_refs,
                )
                .inspect_err(|error| warn!("{error:#} - no Show Unlocks reveal"))
                .ok()
            })
            .zip(crate::campaign::pure_list::load(&mut archives, title).ok())
            .map(|(layout, campaign)| RevealParts {
                layout,
                campaign,
                sprites: sprites.clone(),
            });
        if words.plan.tournament == Some(oag_ui_screens::endrace::pure::Leg::HasNext) {
            crate::app::race_cache::between_races();
            self.start_next_leg_read_ahead();
        }
        match PureRuntime::new(Build {
            device: &self.gpu.device,
            queue: &self.gpu.queue,
            format: self.gpu.output.config.format,
            anisotropy: self.anisotropy,
            screens,
            model: words,
            rebuild,
            strings,
            space,
            atlas,
            sprites: &sprites,
            reveal,
        }) {
            Ok(runtime) => {
                if let Stage::Race(stage) = self.stack.top_mut() {
                    stage.endrace = Some(EndRace::Pure(Box::new(runtime)));
                }
            }
            Err(error) => {
                warn!("cannot build Pure's EndRace renderer: {error:#}");
                self.mark_endrace_unavailable();
            }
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
    fn take_pure_choice(&mut self, choice: Choice) {
        if matches!(choice, Choice::ReturnToMainMenu | Choice::QuitTournament)
            && self.open_unlock_reveal(choice)
        {
            return;
        }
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

    /// What the race opened, shown before the main menu as the original's `Show Unlocks`
    /// does (`docs/formats/pure-campaign.md`, "What the original reveals after a race"):
    /// the profile as the race was set up (`Session::unlock_before`) against the profile now.
    /// `false` when nothing opened, so the caller leaves at once. **Chosen, not measured**:
    /// RACE AGAIN and NEXT RACE do not pass through it; the original's own order for them was
    /// not walked.
    fn open_unlock_reveal(&mut self, leave: Choice) -> bool {
        let (Some(shell), Some(before)) = (self.shell.as_ref(), self.unlock_before.as_deref())
        else {
            return false;
        };
        let title = shell.title;
        let Stage::Race(stage) = self.stack.top() else {
            return false;
        };
        let Some(EndRace::Pure(runtime)) = stage.endrace.as_ref() else {
            return false;
        };
        if runtime.revealed() {
            return false;
        }
        let Some(parts) = runtime.reveal_parts() else {
            return false;
        };
        let raced = self
            .race_options_now()
            .and_then(|options| {
                PureClass::ALL
                    .into_iter()
                    .find(|class| class.title().eq_ignore_ascii_case(&options.class))
            })
            .unwrap_or(PureClass::Vector);
        let tiers = oag_tables::race_campaign::MedalTiers::standard();
        let was = crate::unlock::campaign_medal_of(before, title.name, tiers);
        let now = crate::unlock::campaign_medal_of(&self.records, title.name, tiers);
        let opened_by = title
            .campaign
            .classes_at_start
            .map_or("", |gate| gate.opened_by);
        let entries = crate::campaign::pure_unlocks::opened_since(
            &parts.campaign,
            &was,
            &now,
            raced,
            opened_by,
        );
        let pages: Vec<String> = entries
            .iter()
            .map(|entry| entry.words(&shell.strings))
            .collect();
        let Stage::Race(stage) = self.stack.top_mut() else {
            return false;
        };
        let Some(EndRace::Pure(runtime)) = stage.endrace.as_mut() else {
            return false;
        };
        runtime.open_reveal(pages, leave)
    }

    /// `Next Race` after a Single Race: the next circuit of the list the CIRCUIT row shows,
    /// raced as the finished race was (same mode, class and craft). **Chosen, not measured**:
    /// what the original's row launches was not read. A campaign event's medal belongs to its
    /// own circuit, so the next race carries no cell and judges nothing.
    fn next_single_race(&mut self) {
        let Some(mode) = self.race_options.as_ref().map(|options| options.mode) else {
            return;
        };
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let after: Vec<String> = shell
            .tracks_for(mode)
            .iter()
            .map(|(track, _)| track.entry_name())
            .collect();
        let Some(first) = after.first().cloned() else {
            warn!("Next Race with no circuit list - ignoring");
            return;
        };
        self.rerun_race_on_screen();
        let Some(run) = self.run.as_mut() else {
            return;
        };
        run.campaign_cell = None;
        let Some(options) = run.options.as_mut() else {
            return;
        };
        let next = options
            .track
            .as_ref()
            .and_then(|current| after.iter().position(|entry| entry == current))
            .and_then(|index| after.get(index + 1).cloned())
            .unwrap_or(first);
        options.track = Some(next);
        self.finish_launch();
    }
}

//! Builds and drives the EndRace flow a finished race holds open - the same
//! split `crate::app::session::campaign` makes for the Race Campaign's own
//! screens. See `crate::app::race_stage::endrace` for the runtime this
//! module builds and drives, and `oag_ui_screens::endrace` for the model.

use log::warn;
use oag_raceplay::campaign::loyalty::{
    LoyaltyInputs, loyalty_award, loyalty_lap_terms, loyalty_reasons,
};

use oag_ui_screens::endrace::build::{elimination_results, headline, menu_options, zone_results};
use oag_ui_screens::endrace::{Event, LapTable, MenuOption, ZoneRun};

use crate::app::race_stage::endrace::{
    EndRaceRuntime, ResultsModel, WatchReplayOffer, to_campaign_medal, tournament_results,
    voice_for,
};
use crate::app::race_stage::endrace_touch::EndRace;
use crate::app::race_stage::hd_loyalty::{HdRace, hd_award};
use crate::app::run_context::Origin;
use crate::app::stage::Stage;
use crate::endrace::own::OwnRun;

use super::Session;

mod event;
pub(crate) mod prefetch;
mod pure;
mod touch;

/// HD's Speed Lap table rows.
fn speed_lap_rows(stats: oag_raceplay::RunStats) -> Vec<oag_ui_screens::endrace::LapSplit> {
    stats
        .table_rows()
        .map(|row| oag_ui_screens::endrace::LapSplit {
            lap: row.lap,
            ticks: row.ticks,
            boosts: Some(row.boosts),
        })
        .collect()
}

impl Session {
    /// Attempts to build the EndRace flow for the race that just finished in
    /// `Stage::Race`. A no-op once `stage.endrace` is already built, and on
    /// a source with no `EndRace_Definition.xml` or whose read failed -
    /// `RaceStage::draw_hud` falls back to `scoreboard::Overlay` exactly as
    /// before this existed. See `RaceStage::endrace`'s own doc.
    ///
    /// **Both halves of "no-op" are carried by a flag of their own**, because
    /// `Session::frame` calls this every frame a finished race sits on
    /// screen: `stage.endrace` for the built case and
    /// `RaceStage::endrace_unavailable` for the failed one. Everything past
    /// the early guards - `dlc::packs_from_defaults`, `open_source`, reading
    /// the screens - is expensive enough that retrying it per frame is a
    /// performance bug rather than a log one.
    pub(crate) fn build_endrace(&mut self) {
        if matches!(self.stack.top(), Stage::Race(stage) if stage.race.core.sim.finished()) {
            self.count_network_race();
        }
        let Stage::Race(stage) = self.stack.top() else {
            return;
        };
        // A demo that finishes is over: no results, no end-of-race voice.
        if stage.demo.is_some() || stage.benchmark.is_some() {
            return;
        }
        if !stage.race.core.sim.finished() || stage.endrace.is_some() || stage.endrace_unavailable {
            return;
        }
        // The prefetch still running on its worker: try again next frame rather than wait on it.
        if stage
            .endrace_prefetch
            .as_ref()
            .is_some_and(|prefetch| !prefetch.is_ready())
        {
            return;
        }
        let event_2048 = stage.campaign_2048_event.is_some() || stage.watched_event.is_some();
        // Once per finished race, like the line below: the guards above let only one frame by.
        self.prepare_campaign_return();
        let (Some(shell), Some(_)) = (self.shell.as_ref(), self.race_options.as_ref()) else {
            return;
        };
        // Past the guards that make this run once per finished race, so the
        // line is the race ending, not a per-frame retry.
        log::info!("race finished");
        match crate::endrace::dialect(shell.title) {
            Some(oag_title::EndRaceDialect::Touch) => {
                self.build_endrace_touch();
                return;
            }
            Some(oag_title::EndRaceDialect::Pure) => {
                self.build_endrace_pure();
                return;
            }
            // A 2048 event on a Field title whose screen has no group for it, or in a race or
            // mode that group was not read for, keeps the built-in table
            // (`docs/ui/endrace-screens.md`, "Omega's 2048 event page").
            Some(oag_title::EndRaceDialect::Field) if event_2048 && !self.event_page_fits() => {
                self.mark_endrace_unavailable();
                return;
            }
            _ => {}
        }
        // The screens, the renderer and the trophy previews do not depend on how the race went,
        // so a worker built them while it ran. Only a race that began before there was a
        // prefetch, or one whose worker failed, builds them here.
        let Some(prefetch::EndRaceBuilt::Disc(prep)) = self.take_endrace_prep() else {
            self.mark_endrace_unavailable();
            return;
        };
        let Stage::Race(stage) = self.stack.top() else {
            return;
        };
        let (Some(shell), Some(race_options)) = (self.shell.as_ref(), self.race_options.as_ref())
        else {
            return;
        };
        let screens = prep.screens();

        // A network race is the server's and a replay is its recording's: the mode and the team
        // this seat flew are the race's own, not whatever this machine's RACE page last held.
        // A replay banks nothing and offers nothing: it is a page to read
        // (`docs/ui/replays.md`, "The end of a replay").
        let watching = stage.watching;
        // An event launched off the map carries its own mode, which the RACE page's is not.
        let from_race = self.net.is_some() || watching || event_2048;
        let mode = if from_race {
            stage.race.core.sim.world.mode()
        } else {
            race_options.mode
        };
        let team = if from_race {
            stage
                .race
                .core
                .slot_teams()
                .get(stage.race.core.player_slot())
                .cloned()
        } else {
            race_options.team.clone()
        };
        let campaign = stage.run.campaign_cell.is_some();
        // The actual title package, not the display name above - what
        // `crate::endrace::load`'s own title dispatch needs, and what
        // this function's own dispatch (Pulse's per-lap `Results` versus
        // Wipeout HD/Fury's whole-field `FieldResults`) needs too. Read out
        // of `shell` before the mutable borrows below, the same "clone now,
        // `shell` cannot survive past this point" idiom
        // `Session::open_campaign`'s own `title_ref` already uses.
        let title_ref = shell.title;
        // Several people flew this race (a split screen): its results are nobody's
        // record, so no loyalty is banked, no campaign medal is in play and
        // nothing is announced; the table names every person. Chosen, not
        // measured - the original's split screen is not read beyond the PS2's
        // authored `EndRace Results Split`, `docs/ui/split-end-race.md`.
        let split = stage.race.view_state().viewport_count() > 1;
        let own = OwnRun::of(&stage.race);
        let board = stage.race.core.results().cloned();
        let board_revision = stage.race.core.results_revision();
        // A network race several people flew names every person in its table (by the name
        // they raced under), as a split screen's does, but is otherwise this machine's own
        // race: loyalty, the medal and the menu rows are as for any other.
        let net_people = from_race && board.as_ref().is_some_and(|board| board.persons() > 1);
        // The roster this race drew, slot 0 the player's - read off the race
        // rather than rebuilt, because the draw is seeded and only the race
        // knows its seed (`race::load::roster`).
        let roster = stage.race.core.slot_teams().to_vec();
        let observation = stage.observation();
        // Destroyed out of the race: "Ship destroyed" for a headline, no place spoken and
        // nothing banked.
        let forfeited = stage.race.core.result_forfeited();
        let place = observation.place.filter(|_| !forfeited);
        // A scored race (an HD Eliminator) is placed on its points, which `observation.place`
        // already is; its headline is that place, where a race position has no Eliminator headline.
        let scored_place = board
            .as_ref()
            .filter(|board| board.scored() && !split)
            .and_then(|board| board.row_of(own.slot))
            .map(|row| row.place);
        let standing = &own.standing;
        // Laps flown, for what is paid per lap. A Detonator run destroyed in stage 5 reads
        // `finished`, which pads the observation's laps to the target (14), where the original
        // pays on the laps completed (4): the scoreboard's row keeps that count.
        let laps_flown = match (
            mode,
            board.as_ref().and_then(|board| board.row_of(own.slot)),
        ) {
            (oag_race::Mode::Detonator, Some(row)) => row.laps_completed,
            _ => observation.laps_completed,
        };
        let boosts = own.stats.boosts_by_lap;
        let laps = own.laps();
        // The menu's new-ghost line, which a mode that keeps no lap time has none of.
        let new_best_lap_ticks = standing
            .best_lap_ticks
            .filter(|_| oag_records::keeps_times(&stage.result_key.mode));
        // `Race End Photo` follows a finish by the line (measured) and a Single
        // Race wreck ("hold, then results": the
        // original never leaves `InGame` after one, so that the legend shows at
        // all is chosen). Both are the endings whose world keeps running; an
        // Eliminator or Zone ending was not looked at and keeps its panels at
        // once (`docs/gameplay/after-the-finish.md`).
        let runs_on_after_the_end = stage.race.core.runs_on_after_the_end() && !watching;

        // `Race_ComputeLoyaltyAward`'s own inputs - see `LoyaltyInputs`'s own
        // doc for why `perfect_laps`/`perfect_zones` are `0` outside Zone,
        // `suggested_ship` is `false` and `difficulty` is `None` in this build.
        let zone_race = &own.state;
        let (loyalty_laps, perfect_laps, perfect_zones) =
            loyalty_lap_terms(zone_race, laps_flown, own.stats.perfect_zones);
        let loyalty_inputs = LoyaltyInputs {
            mode,
            laps: loyalty_laps,
            perfect_laps,
            kills: standing.kills,
            zones: u32::from(zone_race.zone),
            perfect_zones,
            difficulty: None,
            suggested_ship: false,
        };
        let (award, reasons) = if forfeited {
            (0, Vec::new())
        } else {
            (
                loyalty_award(loyalty_inputs),
                loyalty_reasons(loyalty_inputs),
            )
        };

        let mut strings = shell.strings.clone();
        if let Some(launch) = stage.run.campaign_custom.as_ref() {
            crate::campaign::custom::layer_words(
                &mut strings,
                &launch.words,
                self.settings.language.as_deref(),
            );
        }
        let skin_line_height = shell.menu_font.as_ref().unwrap_or(&shell.font).line_height;
        let skin = oag_ui::menu::Skin::new(shell.menu_skin, shell.space, skin_line_height);
        let frame = shell.frame.clone();

        let is_hd = crate::endrace::dialect(title_ref) == Some(oag_title::EndRaceDialect::Field);

        // HD shows its loyalty on `Results` itself. The law is HD's own
        // (`oag_hd::loyalty`), not the Pulse `award` above, which only the
        // Pulse `Rewards` row below reads. `None` when this launch named no
        // team, which draws the block absent rather than inventing one.
        // A 2048 event's page has no loyalty block: its groups are the XP's and the medal's.
        let hd_loyalty = if is_hd && !split && !watching && !event_2048 {
            team.clone().map(|team| {
                let award = if forfeited {
                    0
                } else {
                    hd_award(HdRace {
                        mode,
                        laps: laps_flown,
                        kills: standing.kills,
                        zones: own.zones(),
                        difficulty: stage.run.campaign_difficulty,
                    })
                };
                let total =
                    super::loyalty_award::screen_total(&mut self.records, title_ref, &team, award);
                oag_ui_screens::endrace::HdLoyalty { award, total }
            })
        } else {
            None
        };

        // HD's original never enters its own `EndRace Rewards` (no redirect
        // names it and the executable registers no screen class for it -
        // `docs/formats/hd-endrace-screens.md`), so this flow does not
        // either: no `Rewards` model means `EndRaceRuntime::advance` goes
        // Results -> Menu, the route HD's own `EndRaceMenuRedirect` authors.
        // Its loyalty is `hd_loyalty` above, on `Results`, not a Rewards row.
        let rewards = if is_hd || split || watching {
            None
        } else {
            // The loyalty row - `None` when this launch named no team at all
            // (a `--race` run with no `--team`), which draws the row absent
            // rather than a blank name. A real launch through `Team
            // Selection` always names one.
            let loyalty = team.clone().map(|team| {
                let total = self.records.record_loyalty(title_ref, &team, award);
                crate::records::save_in_background(&self.records);
                oag_ui_screens::endrace::Loyalty {
                    team_name: team,
                    award,
                    total,
                    reveal: oag_ui_screens::endrace::reveal::Reveal::new(
                        reasons,
                        observation.campaign_medal.is_some(),
                    ),
                }
            });
            Some(oag_ui_screens::endrace::Rewards {
                medal: observation.campaign_medal.map(to_campaign_medal),
                tier: stage
                    .run
                    .campaign_custom
                    .as_ref()
                    .zip(stage.campaign_tier_name())
                    .and_then(|(launch, name)| launch.own_phrase_tier(&name)),
                campaign,
                loyalty,
            })
        };

        // A Tournament leg's own standings, off its run's `tournament` (already
        // folded with this leg's own points -
        // `Session::record_finished_leg` runs before `build_endrace` in the
        // same frame, see `tournament_results`'s own doc) and this leg's
        // grid roster, as the race itself drew it. `None` (no team named at
        // all) draws every row's own name absent rather than invented.
        // The ids are folder names; the draw resolves each to its display
        // name through the string table, as the original's own `localise` does.
        let slot_teams = (!is_hd
            && matches!(
                mode,
                oag_race::Mode::Tournament | oag_race::Mode::Eliminator
            )
            && team.is_some())
        .then_some(roster);
        let pulse_tournament = (!is_hd && mode == oag_race::Mode::Tournament)
            .then(|| self.current_run().and_then(|run| run.tournament.as_ref()))
            .flatten()
            .and_then(|progress| {
                tournament_results(
                    board.as_ref(),
                    progress,
                    slot_teams.as_deref(),
                    progress.is_last_leg(),
                    own.slot,
                )
            });

        // Two people on a pressing that has `EndRace Results Split` (the disc's own on
        // the PS2, borrowed on the PSP): a lap table and a rewards panel each. Any other
        // count, or a title with no such screen, keeps the one table that names everyone.
        //
        // **Only a local split screen.** A network race's table is the multiplayer one that
        // names each person (`PRO_NAME`), which the original's own network-play branch
        // fills: two stacked tables that say only a place would leave the two people unnamed.
        let two_people = board.as_ref().filter(|board| {
            split
                && !is_hd
                && board.persons() == 2
                && screens.results_split.is_some()
                && screens.rewards_split.is_some()
        });
        let mut split_rewards = Vec::new();
        let split_results: Option<Vec<oag_ui_screens::endrace::Results>> =
            two_people.map(|board| {
                let world = &stage.race.core.sim.world;
                crate::results_tables::split_people(board, world, &boosts)
                    .into_iter()
                    .map(|person| {
                        // Each person banks their own team's loyalty, under the law a
                        // one-person race does. Chosen: the PS2's authored Rewards Split
                        // shows a loyalty row and bar per person, which has nothing to
                        // show unless it was earned.
                        let team = stage.race.core.slot_teams().get(person.slot);
                        let loyalty = team.filter(|_| !watching).map(|team| {
                            // Perfect zones are counted for the primary seat only
                            // (`RunStats`), so a split seat's are `0`.
                            let (laps, perfect_laps, perfect_zones) = loyalty_lap_terms(
                                &stage.race.core.sim.world.race[person.slot],
                                person.laps_completed,
                                0,
                            );
                            let destroyed = stage.race.core.result_forfeited_by(person.slot);
                            let award = loyalty_award(LoyaltyInputs {
                                mode,
                                laps,
                                perfect_laps,
                                kills: person.kills,
                                zones: u32::from(person.zone),
                                perfect_zones,
                                difficulty: None,
                                suggested_ship: false,
                            });
                            let award = if destroyed { 0 } else { award };
                            let total = self.records.record_loyalty(title_ref, team, award);
                            oag_ui_screens::endrace::Loyalty {
                                team_name: strings.get_or_id(team).to_string(),
                                award,
                                total,
                                reveal: Default::default(),
                            }
                        });
                        split_rewards.push(oag_ui_screens::endrace::Rewards {
                            medal: None,
                            tier: None,
                            campaign: false,
                            loyalty,
                        });
                        person.results(headline(mode, person.place))
                    })
                    .collect()
            });
        if split_results.is_some() && !watching {
            crate::records::save_in_background(&self.records);
        }

        // Only where the mode has no table of its own (Eliminator's and Zone's keep theirs).
        let net_people = net_people
            && !matches!(
                mode,
                oag_race::Mode::Tournament | oag_race::Mode::Eliminator | oag_race::Mode::Zone
            );
        let people = ((split || net_people) && !is_hd && split_results.is_none())
            .then(|| {
                crate::results_tables::people_rows(board.as_ref(), stage.race.core.slot_teams())
            })
            .flatten();
        let results = if let Some(split_results) = split_results {
            ResultsModel::PulseSplit(split_results)
        } else if let Some(people) = people {
            ResultsModel::PulsePeople(people)
        } else if let Some(tournament) = pulse_tournament {
            ResultsModel::PulseTournament(tournament)
        } else if !is_hd && mode == oag_race::Mode::Eliminator {
            let world = &stage.race.core.sim.world;
            ResultsModel::PulseElimination(elimination_results(
                &world.ships[..usize::from(world.ship_count)],
                slot_teams.as_deref(),
                own.slot,
            ))
        } else if !is_hd && mode == oag_race::Mode::Zone {
            ResultsModel::PulseZone(zone_results(
                &own.state,
                own.stats.perfect_zones,
                own.stats.top_speed_kmh(),
            ))
        } else if is_hd {
            let mut rows = crate::results_tables::field_rows(
                board.as_ref(),
                &crate::results_tables::team_keys(title_ref, stage.race.core.slot_teams()),
            );
            crate::results_tables::fill_zones(&mut rows, board.as_ref(), &stage.race.core.sim);
            // A race the save did not judge (a network seat) shows the standing best.
            let record = stage.score_record.unwrap_or_else(|| {
                oag_records::ScoreRecord::judge(0, self.records.best_score(&stage.result_key))
            });
            let detonator = (mode == oag_race::Mode::Detonator && !split)
                .then(|| {
                    crate::results_tables::detonator_results(&stage.race.core.sim, board.as_ref())
                })
                .flatten()
                .map(|mut results| {
                    results.record = record;
                    results
                });
            ResultsModel::Hd(oag_ui_screens::endrace::FieldResults {
                detonator,
                zone_run: (mode == oag_race::Mode::Zone && !split).then(|| ZoneRun {
                    tallies: zone_results(
                        &own.state,
                        own.stats.perfect_zones,
                        own.stats.top_speed_kmh(),
                    ),
                    speed_pads: own.stats.boosts,
                    total_ticks: observation.tick,
                    distance: own.distance,
                    record,
                }),
                lap_table: match mode {
                    _ if split => None,
                    oag_race::Mode::SpeedLap => Some(LapTable::SpeedLap(speed_lap_rows(
                        stage.race.core.run_stats(),
                    ))),
                    oag_race::Mode::TimeTrial => Some(LapTable::TimeTrial {
                        laps,
                        total_ticks: rows
                            .iter()
                            .find(|row| row.player)
                            .and_then(|row| row.time_ticks),
                    }),
                    _ => None,
                },
                headline: if split {
                    oag_ui_screens::endrace::Headline::Several
                } else if let Some(place) = scored_place {
                    oag_ui_screens::endrace::Headline::Position(place)
                } else {
                    headline(mode, place)
                },
                rows,
                loyalty: hd_loyalty,
            })
        } else {
            ResultsModel::Pulse(oag_ui_screens::endrace::Results {
                headline: headline(mode, place),
                laps,
                total_ticks: observation.tick,
            })
        };
        // The tables that list the field are rebuilt from the board as the rest of the field
        // finishes (`RaceStage::refresh_endrace_board`).
        let field_roster = match &results {
            ResultsModel::Hd(_) => Some(crate::results_tables::team_keys(
                title_ref,
                stage.race.core.slot_teams(),
            )),
            ResultsModel::PulsePeople(_) => Some(stage.race.core.slot_teams().to_vec()),
            _ => None,
        };
        // The place and the medal, under the title's own law
        // (`oag_title::ResultsLaw`): Pulse's `EndRaceResults_Update` and
        // `EndRaceRewards_OnEnter`, HD's `EndRaceResults` entry and `EndRacePhoto`.
        let voice = voice_for(
            title_ref
                .race
                .sounds
                .frontend
                .and_then(|front| front.results)
                .map(|results| results.law),
            mode,
            &results,
            place,
            campaign,
            observation.campaign_medal.map(to_campaign_medal),
        )
        .filter(|_| !split);
        let tournament_next_leg = !split && self.tournament_has_next_leg();
        // The next leg loads a new circuit straight from these screens, with no menu between
        // (`race_cache::between_races`); the race is finished, so nothing it draws reads the store.
        if tournament_next_leg {
            crate::app::race_cache::between_races();
            self.start_next_leg_read_ahead();
        }
        let watch_replay = WatchReplayOffer {
            recorded: matches!(self.stack.top(), Stage::Race(stage) if stage.auto_replay),
            original_menu: self.original_menu,
            networked: self.net.is_some(),
        }
        .on(crate::endrace::dialect(title_ref));
        let menu = oag_ui_screens::endrace::EndRaceMenu::new(
            menu_options(
                campaign,
                tournament_next_leg || self.net_has_next_leg(),
                watch_replay,
            ),
            new_best_lap_ticks,
        );

        let mut runtime = EndRaceRuntime::new(
            *prep,
            skin,
            frame,
            strings,
            results,
            rewards,
            split_rewards,
            menu,
            runs_on_after_the_end,
            voice,
        );
        if event_2048 {
            self.show_event_page(&mut runtime);
        }
        if let Some(roster) = field_roster {
            runtime.follow_board(roster, board_revision);
        }
        if watching {
            runtime.read_only();
        }
        if let Stage::Race(stage) = self.stack.top_mut() {
            stage.endrace = Some(EndRace::Disc(Box::new(runtime)));
        }
    }

    /// Records that this race's EndRace flow could not be built, so that
    /// [`Self::build_endrace`] stops at its own guard from the next frame
    /// on. See `RaceStage::endrace_unavailable`.
    pub(super) fn mark_endrace_unavailable(&mut self) {
        if let Stage::Race(stage) = self.stack.top_mut() {
            stage.endrace_unavailable = true;
        }
    }

    /// One tick of an open EndRace flow: pad and pointer input, and what
    /// came of either. A no-op unless `Stage::Race`'s own `endrace` is
    /// built.
    pub(crate) fn tick_endrace(&mut self, pointer: &oag_ui::pointer::Pointer) {
        if self.tick_net_tournament() {
            return;
        }
        let roles = self.roles();
        let final_leg = self.net_final_leg();
        let mut confirmed_option = None;
        let mut navs = Vec::new();
        let voice: Option<oag_gameplay::cue::Cue>;
        {
            let Stage::Race(stage) = self.stack.top_mut() else {
                return;
            };
            let Some(endrace) = stage.endrace.as_mut() else {
                return;
            };
            let endrace = match endrace {
                EndRace::Disc(endrace) => endrace,
                // Each other title's pages answer a pointer and pad of their own - see
                // `Session::tick_endrace_touch` and `Session::tick_endrace_pure`.
                EndRace::Touch(_) => {
                    self.tick_endrace_touch(pointer);
                    return;
                }
                EndRace::Pure(_) => {
                    self.tick_endrace_pure(pointer);
                    return;
                }
            };
            endrace.confirm_held = final_leg && endrace.confirm_is_dead();
            endrace.tick_flow();
            endrace.tick_tournament_table();
            voice = endrace.voice_tick();
            if endrace.is_menu() {
                endrace.menu_mut().set_roles(roles);
                let mut events = endrace.menu_mut().update(self.controls.buttons_mut());
                // No pointer-target list here: `EndRace Menu`'s own row
                // rects need the layout `endrace` already owns, which
                // `EndRaceRuntime::menu_targets` reads directly, dispatched
                // to the right title's own row geometry - see that method's
                // own doc for why `Results`/`Rewards` need no target list of
                // their own.
                let targets = endrace.menu_targets();
                events.extend(endrace.menu_mut().pointer(pointer, &targets));
                for event in events {
                    navs.push(event.nav());
                    match event {
                        Event::Confirmed => confirmed_option = endrace.menu().selected(),
                        Event::Moved | Event::Back => {}
                    }
                }
                // After this tick's move, so a newly focused option starts
                // easing and blinking on the same tick it is picked - the
                // order `Block_Update` sees focus in. Wipeout HD/Fury's
                // option blocks draw it; Pulse's list ignores it.
                endrace.menu_mut().tick();
            } else {
                // `Results`/`Rewards` answer only a confirm - cross, start
                // or a click anywhere, the same `ContinueButton` press
                // either screen's own XML authors and nothing else.
                let confirmed = self
                    .controls
                    .buttons_mut()
                    .take(oag_gameplay::input::Button::Cross)
                    || self
                        .controls
                        .buttons_mut()
                        .take(oag_gameplay::input::Button::Start)
                    || pointer.clicked;
                // Read either way, so a press made before `Race End Photo`
                // is entered is spent there rather than carried into the
                // panels as an edge of its own.
                if confirmed
                    && endrace.takes_confirm()
                    && !(final_leg && endrace.swallow_final_confirm())
                {
                    endrace.advance();
                    navs.push(oag_ui::menu::nav::Nav::Accept);
                }
                // `RaceManager_Update`'s d-pad on `Race End Photo`, once it is entered: the
                // spectator camera's mode and the craft it watches.
                if endrace.is_photo() && endrace.takes_confirm() {
                    use oag_gameplay::input::Button;
                    for button in [Button::Up, Button::Down, Button::Left, Button::Right] {
                        if self.controls.buttons_mut().take(button) {
                            stage.race.spectator_press(button);
                        }
                    }
                }
            }
        }
        self.play_navs(navs);
        if let Some(cue) = voice {
            self.play_voice(cue);
        }
        if let Some(option) = confirmed_option {
            self.handle_endrace_menu_option(option);
        }
    }

    /// What confirming a row on `EndRace Menu` does - the disc's own
    /// `<Redirect>` table (`docs/formats/endrace-screens.md`), reproduced
    /// through this project's existing campaign/relaunch machinery rather
    /// than a parallel path of its own.
    fn handle_endrace_menu_option(&mut self, option: MenuOption) {
        match option {
            MenuOption::ViewResultsAgain => {
                if let Stage::Race(stage) = self.stack.top_mut()
                    && let Some(EndRace::Disc(endrace)) = stage.endrace.as_mut()
                {
                    endrace.view_results_again();
                }
            }
            MenuOption::WatchReplay | MenuOption::ContinueReplay => self.watch_last_race(),
            MenuOption::RaceAgain => {
                // A LAN race ended on its server; a rematch is the lobby's, so the menus come back.
                if self.net.is_some() {
                    // An online race also tells its room this person wants another; the
                    // menus come back to the room either way.
                    self.online_rematch();
                    self.leave_finished_race();
                    return;
                }
                self.race_again();
            }
            MenuOption::ReturnToGrid => self.return_to_campaign(),
            MenuOption::ReturnToMenu => self.leave_finished_race(),
            MenuOption::NextRace if self.net.is_some() => self.advance_net_leg(),
            MenuOption::NextRace => self.advance_tournament_leg(),
        }
    }

    /// `RETURN TO GRID`: leaves the race and reopens `Cell Selection` on the
    /// same cell - the flow `Session::launch_campaign_cell` already opened
    /// it from, run in reverse, rather than a parallel "go back to this
    /// cell" mechanism of its own.
    fn return_to_campaign(&mut self) {
        let cell = match self.stack.top() {
            Stage::Race(stage) => stage.run.campaign_cell.clone(),
            _ => None,
        };
        self.leave_finished_race();
        let Some(cell) = cell else {
            return;
        };
        self.reopen_cell_selection(&cell.name, None, false);
    }

    /// Opens the campaign and lands `Cell Selection` on the cell named
    /// `cell`, on `difficulty` where one is given - `RETURN TO GRID`'s
    /// half, and Wipeout HD/Fury's `Team Selection` Back
    /// (`Session::handle_picker`), whose `TeamRedirectBack` authors no
    /// `goto` and so returns to the screen it came from.
    pub(crate) fn reopen_cell_selection(
        &mut self,
        cell: &str,
        difficulty: Option<oag_tables::race_campaign::Difficulty>,
        default_cursor_on_pulse: bool,
    ) {
        self.open_campaign();
        let Some(campaign) = self.stack.campaign_mut() else {
            return;
        };
        let Some(which) = campaign
            .grids()
            .iter()
            .position(|grid| grid.cells.iter().any(|c| c.name == cell))
        else {
            warn!(
                "{cell} is not on any of this source's own grids any more - staying on Grid Selection"
            );
            return;
        };
        let keep_cursor = !default_cursor_on_pulse || campaign.has_selection();
        if campaign.open_cell_selection(which)
            && let crate::app::campaign_stage::Screen::Cell { model, .. } = &mut campaign.screen
        {
            // Pulse's pause-menu QUIT RACE lands on `Cell Selection`'s own
            // default cell whichever cell was raced (measured, see
            // `Session::quit_campaign_race`); the selection-screen titles
            // keep the cell.
            if keep_cursor {
                model.select_by_name(cell);
            }
            if let Some(difficulty) = difficulty {
                model.set_difficulty(difficulty);
            }
        }
    }

    /// The shared half of `RETURN TO GRID`/`RETURN TO MENU`: hands the
    /// window back to the menus, the same way `Session::escape` does for a
    /// live race - see that function's own doc on why a *finished* race is
    /// discarded rather than parked. A race off the 2048 map lands on the map
    /// (`Session::open_menus_from`).
    pub(super) fn leave_finished_race(&mut self) {
        let origin = match self.stack.top() {
            Stage::Race(stage) => stage.run.origin,
            _ => None,
        };
        // A watch's own origin (REPLAYS, the end menu) is the viewer's to follow.
        self.leave_race(origin.filter(|origin| *origin == Origin::CampaignMap));
    }

    /// [`Self::leave_finished_race`] with where to land, for a race already off the stack
    /// (the pause menu's QUIT).
    pub(super) fn leave_race(&mut self, origin: Option<Origin>) {
        // A next leg's circuit read for NEXT RACE is for nothing once the race is left.
        self.read_ahead = None;
        self.net_results_since = None;
        // A multiplayer race that was not the campaign's lands back on the RACE page with the
        // same people seated (`Session::reenter_multiplayer`): change the track, race again.
        let multiplayer = matches!(
            self.stack.top(),
            Stage::Race(stage) if stage.race.view_state().viewport_count() >= 2 && stage.run.campaign_cell.is_none()
        );
        // Whether the tournament just finished its last leg or is being abandoned early, it
        // ends with its run, which goes with the race (`RunContext::tournament`).
        self.audio.pause_race_music();
        self.save_race_music();
        self.audio.stop_race_sfx();
        if let Err(error) = self.open_menus_from(origin) {
            log::error!("cannot return to the menus: {error:#}");
            self.quit = true;
        } else if multiplayer {
            self.reenter_multiplayer();
        } else {
            self.open_pure_reveal();
        }
        crate::app::race_cache::between_races();
    }
}

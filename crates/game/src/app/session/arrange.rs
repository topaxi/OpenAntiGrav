//! The writes a race takes between being built and its first tick, and the pre-race flyby:
//! the same for a race a load built and one run again over a finished race's drawn half
//! (`Session::race_again`).

use super::Session;
use crate::app::race_stage::RaceStage;
use oag_raceplay::campaign::cell::{campaign_level, campaign_skill_level};

impl Session {
    /// Hands the launch's run to `race_stage` and applies who is seated and who flies what:
    /// the benchmark, a network race, a demo, a watched recording, else the people's seats,
    /// the windows, the campaign's skill and the AI choice, then the speed plans and the
    /// recording. `Some` is why the race cannot be run.
    pub(super) fn arrange_race(&mut self, race_stage: &mut RaceStage) -> Option<anyhow::Error> {
        let ai_choice = self.ai_choice;
        let cut = self.split_cut;
        let ai_difficulty = crate::app::args::resolve_difficulty(&self.settings);
        let open_windows = self.open_windows();
        let wanted_layout = self.window_layout.clone();
        let mut join_error = None;
        // Moved here, not copied: where a launch's run and a stage that is about to become
        // live meet (`RaceStage::run`). It leaves `self.run` empty for whatever races next.
        race_stage.run = self.run.take().unwrap_or_default();
        race_stage.run.filed = Default::default();
        race_stage.file_free_play_apart();
        // The benchmark: its race, timed. Nothing it does is a result or a ghost.
        if let Some(live) = self.benchmark.take_launch() {
            race_stage.benchmark = Some(Box::new(live));
            race_stage.result_saved = true;
            race_stage.race.set_ghost_visible(false);
        }
        // A LAN race is the host's: its start state is what this machine proves
        // before it says it is ready, and its AI, seats and views are the server's
        // (`NetPlay::begin_join`), so none of the local launch below applies.
        if let Some(net) = &self.net {
            let title = self.shell.as_ref().map_or("", |shell| shell.title.name);
            if let Err(e) = net.begin_join(&mut race_stage.race, title) {
                join_error = Some(e);
            } else if self.settings.replay.record && crate::replays::WRITES {
                // The confirmed run, rebuilt as the room's race (the room is in the
                // header, and a mixed room's states are recorded beside the inputs).
                // Armed after `begin_join`: the tick-zero hash is the prepared state.
                match net.replay_options() {
                    Ok(options) => {
                        race_stage.replay_header.options = options;
                        race_stage.arm_auto_replay();
                    }
                    Err(e) => join_error = Some(e),
                }
            }
        } else if let Some(run) = self.demo.loading.take() {
            // An attract demo: the race a player would have, with nobody in it. The
            // opponents' driver is chosen while a person is still seated, then the
            // person's slot goes to the AI too.
            crate::ai_choice::apply(
                &mut race_stage.race,
                ai_choice,
                crate::ai_choice::Source::Free(ai_difficulty),
            );
            // Several windows (a wallpaper on several monitors): a camera each, on
            // craft of its own, and nobody seated.
            if let Some(shell) = &self.shell {
                crate::demo::hand_over(&mut race_stage.race, &shell.title.demo, open_windows);
            }
            race_stage.race.core.begin_speed_plans();
            race_stage.demo = Some(run);
            // Never the player's best-lap ghost.
            race_stage.race.set_ghost_visible(false);
            // Nothing a demo does is a result.
            race_stage.result_saved = true;
        } else if let Some(watching) = self.watching.take() {
            // A recording: the viewer seats the race from the header and moves it; the
            // lobby, the windows and the AI choice of a launch are not its.
            match super::replays::open_viewer(
                &mut self.replay_refused,
                self.settings.language.as_deref(),
                race_stage,
                *watching,
            ) {
                Ok(active) => {
                    if let Some(differ) = &active.mods_differ {
                        self.notice = Some(super::shot_open::Notice::mods(differ));
                    }
                    self.viewer = Some(active);
                    self.shot_pending = false;
                }
                Err(e) => join_error = Some(e),
            }
        } else {
            // The join screen's players: the views, the local slots and the
            // devices on them. Drained here, with the cell, for the same
            // reason - this is where a launch and a live stage meet.
            crate::split_screen::seat_for_launch(
                &mut self.split_lobby,
                &mut self.controls,
                &mut race_stage.race,
                cut,
            );
            // Several windows are open: deal the people across them, window 1 first, each
            // window cutting its own seats. With one window the split is its, as ever,
            // unless the seat assignment ran (`pane_people`): its answer says who sits in
            // which view, which only `deal_windows` carries out.
            if crate::split_screen::deals_the_panes(open_windows, &self.pane_people) {
                let layout = crate::split_screen::layout_for(
                    Some(&wanted_layout),
                    race_stage.race.view_state().viewport_count(),
                    open_windows,
                    cut,
                );
                crate::split_screen::deal_windows(&mut race_stage.race, &layout, &self.pane_people);
            }
            if let Some(event) = &race_stage.campaign_2048_event {
                let goal = crate::records::zone_event_goal(
                    &self.records,
                    &race_stage.result_key,
                    self.campaign_title().as_deref(),
                    event,
                );
                race_stage.race.set_zone_target(goal);
                if let Some(goal) = goal {
                    race_stage
                        .replay_header
                        .options
                        .insert("zone_target".to_string(), goal.to_string());
                }
            }
            // Applied here, once, before the stage ever ticks - see
            // `RunContext::campaign_ai_skill_scale`'s own doc.
            // `oag_ai::Difficulty::tune_at_scale` is the continuous
            // generalisation of `SimSetup::difficulty`'s own discrete
            // `tune()`, which `race::Race::start` already ran once with
            // whatever ambient difficulty the RACE page had selected -
            // this overrides it with the campaign's own resolved
            // position rather than adding to it, the same "replaces,
            // not adds" shape `AI_ResolveSkillScale`'s own campaign
            // branch has.
            // The finished player's thrust reads the same scale:
            // `AI_ResolveSkillScale` is its one source too.
            // A downloadable tier cell's comes from the stats this race's load read: the
            // original loads the circuit's curve into its track record and applies the cell's
            // skill to it (`docs/ghidra/functions/vita-2048-eu-v104/ai-controls.md`,
            // "A downloadable campaign cell").
            if race_stage.run.campaign_skill_from_load
                && race_stage.run.campaign_ai_skill_scale.is_none()
            {
                let stats = race_stage
                    .kept
                    .as_ref()
                    .and_then(|kept| kept.track_stats.as_ref());
                race_stage.run.campaign_ai_skill_scale =
                    race_stage.run.campaign_cell.as_ref().and_then(|cell| {
                        oag_raceplay::campaign::cell::skill_scale(
                            cell,
                            race_stage.run.campaign_difficulty,
                            stats,
                        )
                    });
            }
            if let Some(scale) = race_stage.run.campaign_ai_skill_scale {
                race_stage.race.core.sim.apply_campaign_skill(scale);
            }
            // **Whose driver flies the opponents** (`crate::ai_choice`):
            // the original's, in every race with opponents, unless
            // `--ai ours`. A campaign cell brings its resolved scale (else
            // the race's ambient `AI_ResolveSkillScale` value the load
            // already took) and the rung the pack shuffle reads, which
            // `CellSelection_CommitSelection` writes to the original's
            // `g_skill_level`; a 2048 event brings its own `m_skillScale`
            // and level and the two AI skills the ring rate follows; any
            // other race takes its `[ai] difficulty` as the rung. A class
            // with no tables keeps this project's driver.
            // A mod campaign event's own AI (ADR-0077): its pilot for
            // every opponent, and whose driver flies.
            let custom = race_stage.run.campaign_custom.clone();
            // The rung the load took for the shield pools, recorded so a rebuild
            // repeats it.
            let shield_rung = campaign_skill_level(
                race_stage.run.campaign_cell.is_some(),
                custom.as_ref().and_then(|c| c.level),
                race_stage.run.campaign_difficulty,
            );
            if let Some(pilot) = custom.as_ref().and_then(|c| c.pilot.as_ref()) {
                race_stage
                    .race
                    .core
                    .sim
                    .set_opponent_pilot(pilot, ai_difficulty);
            }
            let source = if let Some(custom) = custom.as_ref()
                && custom.ai == crate::campaign::custom::Ai::Ours
            {
                None
            } else if race_stage.run.campaign_cell.is_some() {
                Some(crate::ai_choice::Source::Campaign {
                    skill: race_stage.run.campaign_ai_skill_scale,
                    level: campaign_level(
                        custom.as_ref().and_then(|c| c.level),
                        race_stage.run.campaign_difficulty,
                    ),
                })
            } else if let Some(event) = race_stage.campaign_2048_event.as_ref() {
                Some(crate::ai_choice::Source::Event2048(event.ai))
            } else {
                Some(crate::ai_choice::Source::Free(ai_difficulty))
            };
            match source {
                Some(source) => {
                    // What the original driver was asked goes into the header, so a
                    // rebuild of the race flies the same opponents.
                    let chosen = if matches!(source, crate::ai_choice::Source::Free(_))
                        && race_stage.run.racebox_ai.is_some_and(|ai| ai.ours)
                    {
                        crate::ai_choice::AiChoice::Ours
                    } else {
                        ai_choice
                    };
                    let (_, original) =
                        crate::ai_choice::apply_noting(&mut race_stage.race, chosen, source);
                    race_stage.note_ai(original, shield_rung);
                }
                None => {
                    race_stage.note_ai(None, shield_rung);
                    log::info!("AI: this project's driver flies (the campaign event asks for it)");
                }
            }
            // Last, once nothing else will change the race before its first
            // tick: the speed plans are learned on a thread while the loading
            // screen runs out, and the hand-over below waits for them, so the
            // first tick does not (a fork's route plans cost 1.6 s on the Deck).
            // Where our driver flies a circuit with a fork, the job started on the load
            // thread already (`PlansAhead` in `launch_race`) and is kept if it still fits.
            race_stage.race.core.begin_speed_plans();
            // After everything above that writes to the race, so the recording's
            // tick-zero hash is the one a rebuild from its header must reproduce.
            if self.settings.replay.record
                && crate::replays::WRITES
                && race_stage.benchmark.is_none()
            {
                race_stage.arm_auto_replay();
            }
        }

        join_error
    }

    /// Starts the pre-race flyby of a race about to go on screen. Begun at the hand-over, so no
    /// frame is drawn with the chase camera and the HUD before the flyby's first tick. A race
    /// resumed from the menus (`escape.rs`) is not a new one and does not come through here. A
    /// recording being watched has no flyby: the viewer owns the camera from tick 0.
    pub(super) fn begin_race_intro(&mut self, race_stage: &mut RaceStage) {
        if !self.no_intro
            && self.net.is_none()
            && self.viewer.is_none()
            && (race_stage.demo.is_none() || self.demo_plays_intro())
            && race_stage.race.begin_intro()
        {
            crate::sound::prepare_intro_voice(&mut self.audio, &self.music_discs, &race_stage.race);
        }
    }
}

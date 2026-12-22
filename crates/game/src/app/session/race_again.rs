//! RACE AGAIN and RESTART RACE without a load: the race on screen, or the one parked under the
//! pause screen, is run again over its own drawn half wherever a load would draw the same one
//! (`docs/ui/endrace-screens.md`, "RACE AGAIN without a load").

use log::debug;

use crate::app::race_stage::drawn_half::{Flags, Next};
use crate::app::race_stage::{RaceStage, WarmUp};
use crate::app::stage::Stage;

use super::Session;
use super::load::Planned;

/// Set to any value to load the race on every RACE AGAIN and RESTART RACE, for a run that
/// compares the two ways of starting it.
const ALWAYS_LOAD: &str = "OAG_RACE_AGAIN_LOADS";

/// What a race's drawn half was built for, as the launch that built it saw it. A race run again
/// keeps the half only where the new launch's is equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DrawnFor {
    /// What the loader was asked, without its seeds.
    asked: String,
    /// The mods' switches and picks, which the load's finders close over.
    mods: String,
    /// The settings the scene and the overlays are built with that the loader is not asked.
    built: String,
    /// What the grid's roster was drawn from, which the race run again keeps.
    roster_seed: u64,
}

impl DrawnFor {
    /// What the grid's roster was drawn from: a Tournament's next leg draws from the same
    /// (`session::tournament`).
    pub(super) fn roster_seed(&self) -> u64 {
        self.roster_seed
    }

    /// A launch that drew its field from `roster_seed` and nothing else of note.
    #[cfg(test)]
    pub(super) fn of_field(roster_seed: u64) -> Self {
        Self {
            asked: String::new(),
            mods: String::new(),
            built: String::new(),
            roster_seed,
        }
    }

    /// What `new` draws differently from `self`, if anything. The roster seeds are not
    /// compared: a race run again is given the old one.
    fn differs_from(&self, new: &Self) -> Option<&'static str> {
        if self.asked != new.asked {
            Some("the loader would be asked for something else")
        } else if self.mods != new.mods {
            Some("the mods or their picks changed")
        } else if self.built != new.built {
            Some("a setting the scene or the HUD is built with changed")
        } else {
            None
        }
    }
}

/// The race a RACE AGAIN or a RESTART RACE runs again: the one on screen, else the one parked
/// under the menus.
fn rerun_source(
    stack: &mut crate::app::activity_stack::ActivityStack<Stage>,
) -> Option<&mut RaceStage> {
    if matches!(stack.top(), Stage::Race(_)) {
        match stack.top_mut() {
            Stage::Race(stage) => Some(stage),
            _ => None,
        }
    } else {
        stack.paused_race_mut()
    }
}

impl Session {
    /// The launch flags a race stage's race is armed with.
    pub(super) fn race_flags(&self) -> Flags {
        Flags {
            scheme: self.scheme,
            autopilot: self.autopilot,
            autopilot_pilot: self.autopilot_pilot,
            autopilot_skill: self.autopilot_skill,
        }
    }

    /// What a launch with `options` builds the drawn half for.
    pub(super) fn drawn_for(&self, options: &oag_raceplay::Options) -> DrawnFor {
        let roster_seed = options
            .roster_seed
            .or(options.seed)
            .unwrap_or(oag_raceplay::SEED);
        let mut asked = options.clone();
        asked.seed = None;
        asked.roster_seed = None;
        let graphics = &self.settings.graphics;
        DrawnFor {
            asked: format!("{asked:?}"),
            mods: format!("{:?}", (&self.settings.mods, &self.settings.mod_settings)),
            built: format!(
                "{:?}",
                (
                    self.anisotropy,
                    self.render_profile().msaa,
                    graphics.hud_scale,
                    graphics.hud_safe_area,
                    self.settings.display.dynamic_hud,
                    graphics.texture_compression,
                    self.gpu.output.config.format,
                )
            ),
            roster_seed,
        }
    }

    /// RACE AGAIN, RESTART RACE and 2048's touch restart: the race of the run again, from the
    /// grid, against the same field under a fresh seed. Over its own drawn half where that is
    /// what a load would draw, else loaded as a launch.
    ///
    /// The run goes with it (ADR-0099): its options, its campaign cell, rung and skill scale,
    /// without which the race would lose its medal evaluation and race the cell at the ambient
    /// scale.
    pub(super) fn race_again(&mut self) {
        let Some(stage) = rerun_source(&mut self.stack) else {
            return;
        };
        // The start of the wait a player sees; `first race frame` is its end.
        debug!("race again: asked for");
        self.launch_began = Some(web_time::Instant::now());
        let run = stage.run.clone();
        let event = stage
            .campaign_2048_event
            .as_ref()
            .map(|progress| progress.name.clone());
        self.run = Some(run);
        if let Some(run) = self.run.as_mut() {
            run.pending_event = event;
            // The field the race drew, whatever the new seed would draw.
            if let (Some(options), Some(drawn)) = (run.options.as_mut(), run.drawn.as_ref()) {
                options.roster_seed = Some(drawn.roster_seed);
            }
        }
        // A race on a server is the lobby's to start again.
        if self.net.is_some() {
            self.finish_launch();
            return;
        }
        self.stalled = true;
        let planned = match self.plan_launch() {
            Ok(planned) => planned,
            Err(e) => {
                self.report_launch(Err(e));
                return;
            }
        };
        let launched = match self.reload_reason(&planned) {
            None => self.start_over(&planned),
            Some(why) => {
                debug!("race again: loading the race again, {why}");
                self.drop_paused_race();
                self.load_planned(planned)
            }
        };
        self.report_launch(launched);
    }

    /// Why `planned` cannot run over the drawn half of the race run again, or `None` where it
    /// can.
    fn reload_reason(&mut self, planned: &Planned) -> Option<&'static str> {
        if std::env::var_os(ALWAYS_LOAD).is_some() {
            return Some("OAG_RACE_AGAIN_LOADS is set");
        }
        let drawn = self.drawn_for(&planned.options);
        let Some(stage) = rerun_source(&mut self.stack) else {
            return Some("no race to run again");
        };
        if stage.watching || stage.demo.is_some() || stage.benchmark.is_some() {
            return Some("the race is not one a player set up");
        }
        if !stage.can_start_over() {
            return Some("the race kept no drawn half to start over");
        }
        if stage
            .campaign_2048_event
            .as_ref()
            .is_some_and(|event| event.deals_grid)
        {
            // The drawn half holds each slot's craft in the order just dealt.
            return Some("the event deals its grid afresh each run");
        }
        match stage.run.drawn.as_ref() {
            Some(held) => held.differs_from(&drawn),
            None => Some("the race was not launched from the menus"),
        }
    }

    /// Puts a race started over the drawn half of the one run again on screen, as a load's
    /// hand-over does, and drops the old one.
    ///
    /// # Errors
    ///
    /// The race cannot be built over the half, which [`Self::reload_reason`] rules out.
    fn start_over(&mut self, planned: &Planned) -> anyhow::Result<()> {
        let started = web_time::Instant::now();
        let flags = self.race_flags();
        let seed = planned.options.seed.unwrap_or(oag_raceplay::SEED);
        let drawn = self.drawn_for(&planned.options);
        if let Some(run) = self.run.as_mut() {
            run.drawn = Some(drawn);
            run.pending_event = None;
            run.pending_card = None;
        }
        let Some(source) = rerun_source(&mut self.stack) else {
            anyhow::bail!("no race to run again");
        };
        let Some(mut race_stage) = source.over_drawn_half(
            &self.gpu.queue,
            &self.settings,
            &self.records,
            &flags,
            Next::Again { seed },
        ) else {
            anyhow::bail!("the race kept no drawn half to start over");
        };
        let built = started.elapsed();
        self.races_launched = self.races_launched.saturating_add(1);
        if let Some(scene) = race_stage.scene.as_mut() {
            // A resize since the half was built, while the menus drew instead of it.
            scene.resize(
                &self.gpu.device,
                self.gpu.output.config.format,
                self.framebuffer.allocation(),
            );
        }
        self.warm_up_kept(&mut race_stage);
        let warmed = started.elapsed() - built;
        // Only a network race or a watched recording can be refused here, and neither is run
        // again this way.
        if let Some(e) = self.arrange_race(&mut race_stage) {
            return Err(e);
        }
        self.begin_race_intro(&mut race_stage);
        self.held_menu_backdrop = self
            .stack
            .menus_mut()
            .and_then(|stage| stage.backdrop.as_mut())
            .and_then(|backdrop| backdrop.held.take());
        self.controls.silence_motors();
        self.resume_race_music();
        let music = self.audio.race_music_fetch(
            &self.music_discs,
            self.music_source(),
            &oag_source::cache::default_audio_cache_dir(),
        );
        let id = Some(race_stage.run.id);
        // The old race goes off the frame thread, as a parked race does.
        for gone in self.stack.replace_all(Stage::Race(race_stage), id) {
            if let Stage::Race(old) = gone {
                crate::app::race_build::drop_off_thread(old);
            }
        }
        self.race_on_screen(music);
        // As a load's hand-off stamps it, for the first race frame's lines.
        self.race_ready_at = Some(web_time::Instant::now());
        debug!(
            "race again: started over the drawn half, seed {seed:#x}, in {:?} on the frame \
             thread (race started {built:?}, frame warmed {warmed:?})",
            started.elapsed()
        );
        Ok(())
    }

    /// The frame a load draws behind its loading screen (`race_build::warm`), for a race
    /// that starts over a drawn half without one.
    pub(super) fn warm_up_kept(&self, stage: &mut RaceStage) {
        let extent = self.framebuffer.extent();
        stage.warm_up(
            &self.gpu,
            WarmUp {
                target: self.framebuffer.view(),
                target_size: self.framebuffer.allocation(),
                viewport: (0.0, 0.0, extent.0 as f32, extent.1 as f32),
                squeeze: self.scene_squeeze,
                fov: self.settings.graphics.fov,
                cull: self.settings.graphics.frustum_culling,
                pvs_cull: self.pvs_culling(),
                anim_seconds: self.anim_seconds,
            },
        );
    }
}

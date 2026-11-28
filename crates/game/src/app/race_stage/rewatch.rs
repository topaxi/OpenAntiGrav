//! A finished race watched again from its end menu without a load: the watch's stage is built
//! from the finished race's drawn half (its scene and overlays) and a fresh race started from
//! the same load's setup (`docs/ui/replays.md`, "WATCH REPLAY without a load").

use log::info;
use oag_gameplay::ControlScheme;
use oag_raceplay as race;

use super::RaceStage;
use crate::settings;

/// What a race stage keeps of its load, beyond the keeper's setup, to start the same race again.
#[derive(Debug)]
pub(crate) struct Rewatch {
    /// What the lap lines read of the HUD assets ([`race::Race::watch_laps`]).
    pub(crate) laps: race::LapArt,
    /// The circuit's `stats.xml`, for the `RECORD` readout's target.
    pub(crate) track_stats: Option<oag_tables::track_stats::TrackStats>,
    /// The player's team, which the ghost and the replay header are filed under.
    pub(crate) team: String,
}

/// What [`arm`] sets on a race just started.
pub(crate) struct Arm<'a> {
    pub(crate) settings: &'a settings::Settings,
    pub(crate) title: &'static oag_title::Title,
    pub(crate) scheme: ControlScheme,
    pub(crate) difficulty: oag_ai::Difficulty,
    pub(crate) autopilot: bool,
    pub(crate) autopilot_pilot: Option<oag_ai::Pilot>,
    pub(crate) autopilot_skill: Option<oag_ai::Difficulty>,
    pub(crate) campaign_2048_event: Option<&'a race::Campaign2048Progress>,
    pub(crate) result_key: &'a crate::records::Key,
    pub(crate) mode: oag_race::Mode,
    pub(crate) seed: u64,
    pub(crate) team: &'a str,
}

/// Sets what a race stage's race takes before its first tick, the same for a race built from a
/// load and one started again for a watch: the view settings, the launch, the autopilot, the
/// ghost. Returns the header a recording of it is filed under.
pub(crate) fn arm(race: &mut race::Race, arm: &Arm<'_>) -> oag_replay::Header {
    let Arm {
        settings,
        title,
        scheme,
        difficulty,
        autopilot,
        autopilot_pilot,
        autopilot_skill,
        campaign_2048_event,
        result_key,
        mode,
        seed,
        team,
    } = *arm;
    race.set_boost_fov_kick(settings.graphics.boost_fov_kick);
    // The reticle projects through the same field the picture is drawn at.
    race.set_sight_fov(settings.graphics.fov);
    // Applied before the first tick, but unlike the kick this one is also
    // set again whenever the cycle button or the menu row moves it - see
    // `Session::cycle_camera_view`.
    race.set_camera_view(settings.graphics.camera_view);
    let launch = race::Launch {
        scheme,
        difficulty,
        autopilot,
        pilot_assist: settings.controls.pilot_assist,
        original_ai: None,
        campaign_skill: None,
        skill_level: None,
    };
    race.core.sim.apply_launch(&launch);
    if let Some(progress) = campaign_2048_event {
        race.core.sim.arm_event_xp(progress);
    }
    if autopilot {
        info!("--autopilot: the player's craft is being flown for them");
        let skill = autopilot_skill.unwrap_or(difficulty);
        if let Some(pilot) = autopilot_pilot {
            race.core.sim.set_autopilot_pilot(pilot, skill);
        }
        if let Some(skill) = autopilot_skill {
            info!("--autopilot-skill: flying at {}", skill.name());
            race.core
                .sim
                .set_autopilot_tuning(skill.tune(&oag_ai::Tuning::default()));
        }
    }
    race.set_ghost_visible(settings.display.ghost_ship_shown(title));
    race.set_player_tags(settings.display.multiplayer_tags_shown(title));
    crate::split_screen::name_first_seat(race, &settings.player, &title.profile);
    let replay_header = super::ghost::header_for(result_key, team, seed, launch.to_table());
    super::ghost::arm(
        race,
        result_key,
        mode,
        settings.display.ghost_auto_loads(title),
        team,
        seed,
        launch.to_table(),
    );
    replay_header
}

/// How the session's launch flags arm a race ([`Arm`]'s fields that are not the stage's).
pub(crate) struct Flags {
    pub(crate) scheme: ControlScheme,
    pub(crate) autopilot: bool,
    pub(crate) autopilot_pilot: Option<oag_ai::Pilot>,
    pub(crate) autopilot_skill: Option<oag_ai::Difficulty>,
}

impl RaceStage {
    /// A stage for watching this finished race again: its scene and overlays, moved out of it,
    /// over a race started from the same setup and armed as a load would arm it. `None`, with
    /// nothing moved, where this stage cannot give one: it kept no setup (no keeper: a build that
    /// cannot write a photo), no rewatch, or it has no scene.
    pub(crate) fn rewatch(
        &mut self,
        queue: &wgpu::Queue,
        settings: &settings::Settings,
        flags: &Flags,
    ) -> Option<Box<RaceStage>> {
        let rewatch = self.rewatch.as_ref()?;
        let keeper = self.keeper.as_ref()?;
        self.scene.as_ref()?;
        let (setup, view, modules) = keeper.setup();
        let (setup, view, modules) = (setup.clone(), view.clone(), modules.clone());
        let difficulty = setup.difficulty;
        let (mode, seed) = (setup.mode, setup.seed);
        let class = setup.class.clone();
        let keeper_setup =
            crate::photo::WRITES.then(|| (setup.clone(), view.clone(), modules.clone()));
        let mut race = Box::new(race::Race::start(setup, view, modules));
        // The bests as they stand now, which count the race just finished, as a load for the
        // watch would read them.
        let standing = crate::records::load();
        let standing = standing.get(&self.result_key);
        let best_lap = standing.and_then(|record| record.best_lap_ticks);
        let record_target = oag_hud::RecordTarget::new(
            mode,
            &class,
            rewatch.track_stats.as_ref(),
            standing.and_then(|record| record.best_total_ticks),
            best_lap,
        );
        race.watch_laps_by(rewatch.laps, best_lap);
        let replay_header = arm(
            &mut race,
            &Arm {
                settings,
                title: self.title,
                scheme: flags.scheme,
                difficulty,
                autopilot: flags.autopilot,
                autopilot_pilot: flags.autopilot_pilot,
                autopilot_skill: flags.autopilot_skill,
                // A watch loads no campaign event (`Options::for_replay`).
                campaign_2048_event: None,
                result_key: &self.result_key,
                mode,
                seed,
                team: &rewatch.team,
            },
        );
        let keeper = keeper_setup.map(|(setup, view, modules)| {
            Box::new(race::timeline::Keeper::new(setup, view, modules, &race))
        });
        let mut scene = self.scene.take()?;
        scene.start_over(queue);
        Some(Box::new(RaceStage {
            scene: Some(scene),
            race,
            keeper,
            hud: self.hud.take(),
            scoreboard: self.scoreboard.take(),
            countdown: self.countdown.take(),
            medals: self.medals.take(),
            resume_art: None,
            resume_go: String::new(),
            track_panel: None,
            demo_overlay: None,
            result_key: self.result_key.clone(),
            circuit: self.circuit.clone(),
            record_target,
            personal_best: None,
            score_record: None,
            result_saved: false,
            run: crate::app::run_context::RunContext::default(),
            title: self.title,
            tournament_final_rank: None,
            shared_frame_work: false,
            campaign_2048_event: None,
            xp_banked: None,
            endrace: None,
            endrace_unavailable: false,
            endrace_prefetch: None,
            endrace_prefetch_started: false,
            endrace_cancel: std::sync::Arc::default(),
            earned_medal: None,
            replay_header,
            auto_replay: false,
            recorded: None,
            watching: false,
            demo: None,
            benchmark: None,
            rewatch: None,
            rewatched: true,
        }))
    }

    /// Takes back the drawn half [`Self::rewatch`] lent `watch`, which is being popped.
    pub(crate) fn take_back(&mut self, watch: &mut RaceStage) {
        if self.scene.is_none() {
            self.scene = watch.scene.take();
        }
        if !watch.rewatched {
            return;
        }
        if self.hud.is_none() {
            self.hud = watch.hud.take();
        }
        if self.scoreboard.is_none() {
            self.scoreboard = watch.scoreboard.take();
        }
        if self.countdown.is_none() {
            self.countdown = watch.countdown.take();
        }
        if self.medals.is_none() {
            self.medals = watch.medals.take();
        }
    }
}

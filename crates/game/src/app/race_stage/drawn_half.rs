//! A race stage built over another's drawn half (its scene and overlays), with a fresh race
//! started from the same load's setup, so nothing is loaded: a finished race watched again from
//! its end menu (`docs/ui/replays.md`, "WATCH REPLAY without a load"), and a race run again by
//! RACE AGAIN or RESTART RACE (`docs/ui/endrace-screens.md`, "RACE AGAIN without a load").

use log::info;
use oag_gameplay::ControlScheme;
use oag_raceplay as race;

use super::RaceStage;
use crate::settings;

/// The setup, view and modules a race was started from.
pub(crate) type Start = (race::SimSetup, race::ViewSetup, race::extensions::Prepared);

/// What a race stage keeps of its load to start the same race again.
#[derive(Debug)]
pub(crate) struct KeptLoad {
    /// What the lap lines read of the HUD assets ([`race::Race::watch_laps`]).
    pub(crate) laps: race::LapArt,
    /// The circuit's `stats.xml`, for the `RECORD` readout's target.
    pub(crate) track_stats: Option<oag_tables::track_stats::TrackStats>,
    /// The player's team, which the ghost and the replay header are filed under.
    pub(crate) team: String,
    /// The start, held here only where no photo keeper holds it (`crate::photo::WRITES`).
    pub(crate) spare: Option<Box<Start>>,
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
    pub(crate) result_key: &'a oag_records::Key,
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
    let offered = title.looks.sinking_chase_camera.applies_everywhere();
    race.set_chase_camera(settings.graphics.chase_camera.flown(offered));
    let launch = race::Launch {
        scheme,
        difficulty,
        autopilot,
        pilot_assist: settings.controls.pilot_assist,
        original_ai: None,
        zone_target: None,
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
                .set_autopilot_tuning(skill.tune(&race.core.sim.ai_measured()));
        }
    }
    race.set_ghost_visible(settings.display.ghost_ship_shown(title));
    race.set_player_tags(settings.display.multiplayer_tags_shown(title));
    race.set_player_tag_law(title.hud.player_tags.map(|tags| tags.law));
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

/// What the race started over a drawn half is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// A recording of the race, watched. The scene and overlays go back when it pops
    /// ([`RaceStage::take_back`]).
    Watch,
    /// The race run again, on a fresh world seed. The stage it is built from is dropped.
    Again { seed: u64 },
}

impl RaceStage {
    /// The start this race's load made, held by the photo keeper or by [`KeptLoad::spare`].
    fn start_of_load(&self) -> Option<Start> {
        if let Some(keeper) = self.keeper.as_ref() {
            let (setup, view, modules) = keeper.setup();
            return Some((setup.clone(), view.clone(), modules.clone()));
        }
        let spare = self.kept.as_ref()?.spare.as_deref()?;
        Some((spare.0.clone(), spare.1.clone(), spare.2.clone()))
    }

    /// Whether [`Self::over_drawn_half`] can build from this stage: it has its scene, and kept
    /// what its load started from. A stage that is itself a watch kept neither.
    pub(crate) fn can_start_over(&self) -> bool {
        self.scene.is_some()
            && self.kept.is_some()
            && (self.keeper.is_some()
                || self.kept.as_ref().is_some_and(|kept| kept.spare.is_some()))
    }

    /// A stage over this one's scene and overlays, moved out of it, with a race started from the
    /// same setup and armed as a load would arm it. `None`, with nothing moved, where
    /// [`Self::can_start_over`] says no.
    ///
    /// The caller still has to do to the race what a load's hand-over does
    /// (`Session::arrange_race`), for [`Next::Again`].
    pub(crate) fn over_drawn_half(
        &mut self,
        queue: &wgpu::Queue,
        settings: &settings::Settings,
        records: &oag_records::Store,
        flags: &Flags,
        next: Next,
    ) -> Option<Box<RaceStage>> {
        if !self.can_start_over() {
            return None;
        }
        let (mut setup, view, modules) = self.start_of_load()?;
        if let Next::Again { seed } = next {
            setup.seed = seed;
        }
        let kept = self.kept.as_ref()?;
        let difficulty = setup.difficulty;
        let (mode, seed) = (setup.mode, setup.seed);
        let class = setup.class.clone();
        let keeper_setup =
            crate::photo::WRITES.then(|| (setup.clone(), view.clone(), modules.clone()));
        let spare = (!crate::photo::WRITES)
            .then(|| Box::new((setup.clone(), view.clone(), modules.clone())));
        let mut race = Box::new(race::Race::start(setup, view, modules));
        // The bests as they stand now, which count the race just finished, as a load would
        // read them.
        let standing = records.get(&self.result_key);
        let best_lap = standing.and_then(|record| record.best_lap_ticks);
        let mut record_target = oag_hud::RecordTarget::new(
            mode,
            &class,
            kept.track_stats.as_ref(),
            standing.and_then(|record| record.best_total_ticks),
            best_lap,
        );
        race.watch_laps_by(kept.laps, best_lap);
        // A watch loads no campaign event (`Options::for_replay`).
        let campaign_2048_event = match next {
            Next::Watch => None,
            Next::Again { .. } => self.campaign_2048_event.clone(),
        };
        crate::hud_views::dress_record_target(
            &mut record_target,
            &settings.player,
            self.record_target
                .as_ref()
                .is_some_and(|target| target.total_counts_up),
        );
        crate::hud_views::arm_event_target(
            &mut record_target,
            mode,
            campaign_2048_event.as_ref(),
            campaign_2048_event
                .as_ref()
                .and_then(|event| records.campaign_medal(self.title.name, &event.name)),
        );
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
                campaign_2048_event: campaign_2048_event.as_ref(),
                result_key: &self.result_key,
                mode,
                seed,
                team: &kept.team,
            },
        );
        let again = matches!(next, Next::Again { .. });
        let kept = again.then(|| {
            Box::new(KeptLoad {
                laps: kept.laps,
                track_stats: kept.track_stats,
                team: kept.team.clone(),
                spare,
            })
        });
        let keeper = keeper_setup.map(|(setup, view, modules)| {
            Box::new(race::timeline::Keeper::new(setup, view, modules, &race))
        });
        let mut scene = self.scene.take()?;
        scene.start_over(queue);
        Some(Box::new(RaceStage {
            stereo: Default::default(),
            scene: Some(scene),
            race,
            keeper,
            hud: self.hud.take(),
            scoreboard: self.scoreboard.take(),
            countdown: self.countdown.take(),
            medals: self.medals.take(),
            resume_art: None,
            count_go: String::new(),
            count_shown: None,
            // The pre-race flyby is a race's, which a watch does not fly.
            track_panel: if again { self.track_panel.take() } else { None },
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
            campaign_2048_event,
            watched_event: None,
            xp_banked: None,
            endrace: None,
            endrace_unavailable: false,
            endrace_prefetch: None,
            endrace_prefetch_started: false,
            endrace_cancel: std::sync::Arc::default(),
            earned_medal: None,
            replay_header,
            auto_replay: false,
            recording_clock: Default::default(),
            recorded: None,
            watching: false,
            demo: None,
            benchmark: None,
            kept,
            rewatched: !again,
        }))
    }

    /// Takes back the drawn half [`Self::over_drawn_half`] lent `watch`, which is being popped.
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

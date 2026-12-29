//! The title's own pause screen over a parked race: when it applies, what it is built from,
//! and what its RESTART RACE and QUIT RACE rows do.
//!
//! The rows are the disc's (`oag_title::PauseMenu`), put at the root of the menu tree by
//! `oag_ui::menu::Definition::open_on_pause_screen`. A title that authors none, a split-screen
//! race and a network race keep what they did: the front end's main page over the parked race.

use log::{debug, info, warn};

use oag_ui::menu::Definition;

use crate::app::race_stage::RaceStage;
use crate::app::run_context::Origin;
use crate::app::stage::Stage;

use super::Session;

/// The key a race's pause screen is chosen by: its mode's name, or `free_play` for a Free Play
/// event (Pure's, which this build races as a single race, `docs/formats/pure-campaign.md`).
fn pause_mode(stage: &RaceStage) -> &str {
    match &stage.run.campaign_cell {
        Some(cell) if oag_tables::pure_campaign::is_free_play(&cell.name) => "free_play",
        _ => stage.race.core.sim.world.mode().name(),
    }
}

impl RaceStage {
    /// The finishing place a run pays XP for: a speed lap pays none, the award being the arcade
    /// race's alone (`docs/ghidra/functions/vita-2048-eu-v104/speed-lap-end.md`).
    pub(super) fn place_paid(&self, place: Option<u8>) -> Option<u8> {
        place.filter(|_| self.race.core.sim.world.mode() != oag_race::Mode::SpeedLap)
    }
}

impl Session {
    /// Whether the race in `stage` pauses into the title's own pause screen: the title authors
    /// one, and the race has one view and is not a network race.
    pub(crate) fn pause_screen_applies(&self, stage: &RaceStage) -> bool {
        self.net.is_none()
            && stage.race.view_state().viewport_count() <= 1
            && !stage.race.windowed()
            && self
                .shell
                .as_ref()
                .is_some_and(|shell| shell.title.pause_menu.is_some())
    }

    /// Whether the menus opened over `stage` keep it parked to resume. A race that has finished
    /// is left, not paused. A demo is not paused into: leaving it is the main menu. Nor is a
    /// recording being watched: the viewer's exit lands on REPLAYS and nothing is parked to
    /// resume or quit. Nor is a benchmark: leaving it ends the run, and the menus opened over it
    /// are the main menu's.
    pub(super) fn race_parks(stage: &RaceStage) -> bool {
        !stage.race.core.sim.finished()
            && stage.demo.is_none()
            && stage.benchmark.is_none()
            && !stage.watching
    }

    /// The race the menus are over: the live one when they open over it and it parks, or the one
    /// already parked behind them. The one answer to "is a race held behind these menus", for
    /// the rows only a held race has (PHOTO MODE) and the ones it hides (BENCHMARK).
    pub(super) fn held_race(&self) -> Option<&RaceStage> {
        match self.stack.top() {
            Stage::Race(stage) if Self::race_parks(stage) => Some(&**stage),
            _ => self.stack.paused_race(),
        }
    }

    /// The race the pause screen is for: the live one, or the one parked behind the menus.
    fn pausing_race(&self) -> Option<&RaceStage> {
        self.held_race()
            .filter(|stage| self.pause_screen_applies(stage))
    }

    /// The disc's own layout of the pause screen for the race held, when the title carries it.
    pub(crate) fn pause_view(&self) -> Option<crate::app::menu_stage::PauseView> {
        let shell = self.shell.as_ref()?;
        let table = shell.title.pause_menu?;
        let stage = self.pausing_race()?;
        let screens = shell.pause_screens.for_mode(table, pause_mode(stage))?;
        let sprites = screens
            .sprite_srcs()
            .into_iter()
            .filter_map(|src| Some((src.to_string(), shell.sprites.get(src)?)))
            .collect();
        Some(crate::app::menu_stage::PauseView {
            card: Self::pause_card(stage, shell),
            screens,
            table,
            sprites,
        })
    }

    /// The page of tiles OPTIONS is, where the title draws one: over the race held, or over
    /// the front end's backdrop. A compare shot keeps the front end's own panels.
    pub(crate) fn options_hub(&self) -> Option<oag_ui_screens::options_hub::Hub> {
        let shell = self.shell.as_ref()?;
        let table = shell.title.pause_menu?;
        let racing = self.pausing_race();
        if racing.is_none() && self.original_menu {
            return None;
        }
        let mode = racing.map_or("", pause_mode);
        let screens = shell.pause_screens.for_mode(table, mode)?;
        let mut hub = oag_ui_screens::options_hub::Hub::new(screens.hub.clone()?, racing.is_some());
        hub.place_pictures(&shell.sprites.rgba, shell.sprites.width, &|src| {
            shell.sprites.get(src)
        });
        Some(hub)
    }

    /// The card of the event `stage` was launched from. A Tournament cell words its current
    /// leg under the title (`"%s (%d/%d)"`).
    fn pause_card(stage: &RaceStage, shell: &super::Shell) -> Option<oag_ui::frontend::PauseCard> {
        let card = oag_ui::frontend::PauseCard::new(stage.run.event_card.clone()?);
        let leg = stage.run.tournament.as_ref().and_then(|progress| {
            let tracks = &stage.run.campaign_cell.as_ref()?.tournament_tracks;
            let id = tracks.get(progress.leg_number() as usize - 1)?;
            let aliases = shell.title.front_end?.card_track_aliases;
            let name = crate::boot::tiers2048::alias_title(aliases, id, &shell.strings)
                .unwrap_or_else(|| id.clone());
            Some(format!(
                "{name} ({}/{})",
                progress.leg_number(),
                progress.leg_count()
            ))
        });
        Some(match leg {
            Some(leg) => card.with_subtitle(leg),
            None => card,
        })
    }

    /// Puts the pause screen at the root of `definition` when a race that pauses into one is
    /// held. Returns whether it did; nothing changes otherwise, and when the disc's words for
    /// the rows cannot be found (no CONTINUE row), which falls back to the main page.
    pub(crate) fn add_pause_screen(&self, definition: &mut Definition) -> bool {
        let Some(shell) = self.shell.as_ref() else {
            return false;
        };
        let (Some(pause), Some(stage)) = (shell.title.pause_menu, self.pausing_race()) else {
            return false;
        };
        let mode = pause_mode(stage);
        let mut trial = definition.clone();
        let strings = if pause.layout.is_some() {
            &shell.pause_screens.strings
        } else {
            &shell.strings
        };
        // A compare shot lists the disc's rows: none of the ones this build adds.
        let built = if self.original_menu {
            trial.open_on_pause_screen_as_authored(pause, mode, strings)
        } else {
            trial.open_on_pause_screen(pause, mode, strings)
        };
        let resumes = trial
            .page(oag_ui::menu::PAUSE_PAGE)
            .is_some_and(|page| page.row_with_id("pause_resume").is_some());
        if !resumes {
            warn!(
                "{}: the disc's words for {:?} did not resolve, so the main page is the pause \
                 menu",
                built.screen, built.unworded
            );
            return false;
        }
        debug!(
            "pause screen {:?} for {mode}: not built {:?}, unworded {:?}",
            built.screen, built.unbuilt, built.unworded
        );
        *definition = trial;
        true
    }

    /// The pause screen's music list over the race playlist, on the song playing, where the title
    /// authors one (`docs/ui/pause-menu.md`, "Pulse").
    pub(crate) fn pause_music_list(
        &self,
        shell: &super::Shell,
    ) -> Option<oag_ui::menu::music_list::MusicList> {
        let spec = shell.title.pause_menu?.music_list_for(shell.platform)?;
        let playlist = self.audio.race_playlist(&self.music_discs)?;
        Some(oag_ui::menu::music_list::MusicList::new(
            playlist.titles,
            playlist.playing,
            spec.wraps,
        ))
    }

    /// The song the pause screen's music list was left on when the race resumes: the race music
    /// starts it from its beginning (`docs/ui/pause-menu.md`, "Pulse").
    pub(crate) fn take_pause_music_pick(&mut self) {
        let pick = match self.stack.top() {
            Stage::Menu(stage) => stage
                .menu
                .music_list()
                .and_then(oag_ui::menu::music_list::MusicList::pick),
            _ => None,
        };
        if let Some(index) = pick
            && self.audio.pick_race_song(index)
        {
            debug!("pause music list: the race resumes on playlist song {index}");
        }
    }

    /// A setting the pause screen's own lists changed (PILOT ASSIST, GHOST) reaches the parked
    /// race now rather than at the next one. Ghost visibility is set on it at once and read
    /// again every frame from the settings; Pilot Assist is the level the race flies with, and a mid-race change is
    /// an event in the recording, so a replay or ghost lap flies the laws it was recorded under.
    pub(crate) fn apply_pause_setting(&mut self, setting: &str) {
        let on_pause_page = matches!(
            self.stack.top(),
            Stage::Menu(stage) if stage.menu.page().id == oag_ui::menu::PAUSE_PAGE
        );
        if !on_pause_page {
            return;
        }
        if setting == "display.ghost_ship_visible" {
            if let (Some(shell), Some(parked)) = (&self.shell, self.stack.paused_race_mut()) {
                parked
                    .race
                    .set_ghost_visible(self.settings.display.ghost_ship_shown(shell.title));
            }
            return;
        }
        if setting != "controls.pilot_assist" {
            return;
        }
        let level = self.settings.controls.pilot_assist;
        let Some(parked) = self.stack.paused_race_mut() else {
            return;
        };
        if parked.race.core.sim.pilot_assist_level() == level {
            return;
        }
        // Applied and recorded together: the recording keeps going and the change is an
        // event between the same two ticks (`Race::change_pilot_assist`).
        parked.race.change_pilot_assist(level);
    }

    /// Hands the race on top the rows as the settings hold them now
    /// (`Race::take_live_choices`); nothing under a menu, which takes them as it resumes.
    pub(crate) fn follow_live_choices(&mut self) {
        let choices = oag_raceplay::LiveChoices {
            scheme: self.scheme,
            pilot_assist: self.settings.controls.pilot_assist,
            camera_view: self.settings.graphics.camera_view,
            chase_camera: self.settings.graphics.chase_camera,
            fov: self.settings.graphics.fov,
            in_room: self.net.is_some(),
        };
        let Some(title) = self.title_raced() else {
            return;
        };
        if let Stage::Race(stage) = self.stack.top_mut() {
            stage.race.take_live_choices(&choices, title);
        }
    }

    /// RESTART RACE: the parked race again, on the options it ran with, the way the end of a
    /// race restarts it (`MenuOption::RaceAgain`).
    pub(crate) fn restart_parked_race(&mut self) {
        if self.stack.paused_race().is_none() {
            return;
        }
        info!("restarting the race from the pause menu");
        self.keep_restarted_lap();
        self.race_again();
    }

    /// END SESSION: the parked run comes back and ends on its next tick, so it finishes like
    /// any race: records, XP, the announcer's line and the end-race pages
    /// (`docs/gameplay/race-modes.md`, "Speed lap"). A run that cannot be ended here (a
    /// network race, which only its server ends) is left like [`Self::quit_parked_race`].
    pub(crate) fn end_parked_session(&mut self) {
        let endable = self.net.is_none()
            && self.stack.paused_race().is_some_and(|parked| {
                parked.race.core.sim.world.mode() == oag_race::Mode::SpeedLap
            });
        if !endable {
            self.quit_parked_race();
            return;
        }
        self.resume_race();
        if let Stage::Race(stage) = self.stack.top_mut() {
            // Before the run ends: a replay plays inputs only, and cannot repeat the end.
            stage.write_auto_replay();
            info!("the session is ended from the pause menu");
            stage.race.ask_end_session();
        }
    }

    /// QUIT RACE: the parked race is dropped. A race off the 2048 map lands on the map, a
    /// campaign race on its cell, any other on the front end's main page
    /// (`Session::quit_campaign_race`).
    pub(crate) fn quit_parked_race(&mut self) {
        let Some(parked) = self.stack.take_paused_race() else {
            return;
        };
        let exit = super::escape::race_exit(
            parked.run.origin,
            parked.run.campaign_cell.as_ref(),
            parked.run.campaign_difficulty,
        );
        crate::app::race_build::drop_off_thread(parked);
        match exit {
            super::escape::RaceExit::CellSelection { cell, difficulty } => {
                self.quit_campaign_race(&cell, difficulty);
            }
            super::escape::RaceExit::Menus => {
                info!("leaving the race for the menus");
                self.leave_finished_race();
            }
            // 2048's QUIT redirects to its unlock cards, of which a quit queues none
            // (`docs/ghidra/functions/vita-2048-eu-v104/pause-quit.md`, "Quit").
            super::escape::RaceExit::CampaignMap => {
                info!("leaving the race for the campaign map");
                self.leave_race(Some(Origin::CampaignMap));
            }
        }
    }
}

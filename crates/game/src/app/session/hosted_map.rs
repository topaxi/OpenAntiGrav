//! The 2048 campaign map over the menus: opened from a title's own menus, and
//! returned to when an event launched off a map ends.
//!
//! Omega's `Campaign Selection` offers 2048 beside HD and Fury; choosing it
//! pushes over the menus and shows the same `oag_ui::frontend::Frontend` map Vita
//! 2048 boots into, built from Omega's own data (`crate::boot::map_seed`).
//! Back returns to the chooser with 2048 still selected, and an event
//! launched from the map starts its race through [`Session::follow_launch`],
//! as 2048's own does.
//!
//! The map an event launched from is kept ([`ParkedMap`]) while the race runs,
//! and pushed back over the menus when its run ends
//! (`docs/ui/endrace-2048.md`, "Back to the campaign map"). On 2048 it is the
//! booted front end itself, so the map's Back, its screens and its tier maps
//! are the ones the player left.

use log::{debug, warn};
use oag_physics::pilot_assist::Level;

use crate::boot;
use oag_display::display;
use oag_ui::frontend::{EarnedTier, Frontend, Launch};

use crate::app::frontend_stage::FrontendStage;
use crate::app::stage::Stage;

use super::Session;
use super::menus::combine_variant;

/// The map an event was launched from, kept while its race runs. The front end alone: a
/// renderer holds the whole sprite sheet again on the GPU (3976 by 8092 on 2048, 129 MB),
/// so one is built when the map comes back.
pub(crate) struct ParkedMap {
    frontend: Box<Frontend>,
    /// It stood over the campaign screen (Omega's chooser), which is opened under it again.
    pub(super) over_screen: bool,
    /// It was left through one of this build's own tiles, so it comes back on the mode grid
    /// the tile stood on, not on the map.
    to_grid: bool,
}

impl Session {
    /// Shows the campaign map over the menus.
    pub(crate) fn open_hosted_map(&mut self) {
        if self.stack.menus().is_none() {
            return;
        }
        let Some(shell) = self.shell.clone() else {
            return;
        };
        let Some(seed) = shell.map.as_ref() else {
            return;
        };
        let title_name = oag_records::campaign_title(shell.title, shell.platform);
        let craft = combine_variant(
            shell.title,
            &self.settings.race.team,
            &self.settings.race.variant,
        )
        .0;
        let frontend = seed.open(
            &self.records,
            &title_name,
            craft,
            (&self.settings.race.hd_team, &self.settings.race.hd_variant),
        );
        let Some(stage) = self.map_stage(frontend) else {
            return;
        };
        debug!("{}: opening the campaign map", shell.title.name);
        self.stack.push(Stage::Frontend(stage), None);
    }

    /// A stage drawing `frontend`'s map over the menus.
    fn map_stage(&self, frontend: Frontend) -> Option<Box<FrontendStage>> {
        let shell = self.shell.as_ref()?;
        let mut renderer = match crate::render::Renderer::new(
            &self.gpu.device,
            &self.gpu.queue,
            self.gpu.output.config.format,
            None,
            shell.font.clone(),
            &shell.sprites,
        ) {
            Ok(renderer) => renderer,
            Err(error) => {
                warn!("cannot show the campaign map: {error:#}");
                return None;
            }
        };
        renderer.set_space(shell.space);
        renderer.set_inset(
            shell
                .title
                .hud_art
                .safe_area_scale(self.settings.graphics.hud_safe_area),
        );
        boot::fonts::install_faces(
            &mut renderer,
            &self.gpu.device,
            &self.gpu.queue,
            shell.menu_skin,
            &shell.font,
            shell.title_font.clone(),
            shell.buttons_font.clone(),
        );
        // The tile labels' face, on a title whose front end names one.
        boot::fonts::install_boot_face(
            &mut renderer,
            &self.gpu.device,
            &self.gpu.queue,
            shell.menu_skin,
            None,
            shell.label_face.as_ref(),
        );
        Some(Box::new(FrontendStage::hosted(renderer, frontend)))
    }

    /// Keeps the front end of `gone`, a stage just taken off the screen, if it is a map an
    /// event was launched from.
    pub(crate) fn park_campaign_map(&mut self, gone: Stage, over_screen: bool) {
        let Stage::Frontend(stage) = gone else {
            return;
        };
        if !stage.frontend.is_finished() {
            return;
        }
        let to_grid = match stage.frontend.launch() {
            Some(Launch::Event(_) | Launch::Cell(_)) => false,
            Some(Launch::Page(_)) => true,
            None => return,
        };
        self.parked_map = Some(ParkedMap {
            frontend: Box::new(stage.frontend),
            over_screen,
            to_grid,
        });
    }

    /// Whether the front end the menus were opened from is kept to come back to the mode
    /// grid: this build's menu root is a page of it, not the top.
    pub(crate) fn grid_is_parked(&self) -> bool {
        self.parked_map
            .as_ref()
            .is_some_and(|parked| parked.to_grid)
    }

    /// Pushes the parked map over the menus just opened, on the event last raced and with the
    /// profile's medals and unlocks as they now stand. A no-op with no map parked, which
    /// leaves the menus.
    pub(crate) fn show_campaign_map(&mut self) {
        let Some(ParkedMap {
            mut frontend,
            over_screen,
            to_grid,
        }) = self.parked_map.take()
        else {
            warn!("no campaign map is kept - staying on the menus");
            return;
        };
        let Some((title, platform, sheet)) = self.shell.as_ref().map(|shell| {
            (
                shell.title,
                shell.platform,
                shell.sprites.entries().to_vec(),
            )
        }) else {
            return;
        };
        frontend.use_sheet(sheet);
        if over_screen {
            self.open_campaign();
        }
        if to_grid {
            frontend.return_to_mode_grid();
        } else {
            frontend.return_to_map();
        }
        self.refresh_map_progress(&mut frontend, title, platform);
        if let (Some(before), Some(reads)) = (
            self.unlock_before.take(),
            self.shell
                .as_ref()
                .and_then(|shell| shell.map_reads.as_ref()),
        ) {
            boot::reveals2048::show_cards(
                &mut frontend,
                reads,
                title,
                &before,
                &self.records,
                &oag_records::campaign_title(title, platform),
            );
        }
        // A front end that is the player's whole one (2048's) takes SCREEN SIZE and the
        // Select Team hull itself, as at boot (`Session::finish_loading`).
        let touch = title
            .front_end
            .and_then(|front_end| front_end.touch_shell());
        if touch.is_some()
            && let Some(area) = title.hud_art.safe_area
        {
            frontend.set_screen_size(area.value, self.settings.graphics.hud_safe_area);
        }
        frontend.set_music_order(self.settings.audio.music_order == oag_sound::MusicOrder::Random);
        let hull = self
            .race_options
            .as_ref()
            .zip(touch.and_then(crate::team_hull::Models::of))
            .map(|(options, models)| {
                crate::team_hull::TeamHull::new(
                    options.source.clone(),
                    options.dlc.clone(),
                    title.race,
                    models,
                )
            });
        let Some(mut stage) = self.map_stage(*frontend) else {
            return;
        };
        stage.team_hull = hull;
        stage.unlock_movie = self
            .race_options
            .as_ref()
            .filter(|_| title.campaign.craft_unlocks.is_some())
            .map(|options| {
                crate::unlock_movie::UnlockMovie::new(options.source.clone(), options.dlc.clone())
            });
        debug!("{}: back on the campaign map", title.name);
        self.stack.push(Stage::Frontend(stage), None);
    }

    /// Folds the profile into a map about to be shown: medals, the event the cursor opens on,
    /// XP reveals, downloadable tiers' locks and the craft a launch would fly.
    pub(crate) fn refresh_map_progress(
        &self,
        frontend: &mut Frontend,
        title: &'static oag_title::Title,
        platform: oag_disc::Platform,
    ) {
        let title_name = oag_records::campaign_title(title, platform);
        frontend.refresh_campaign_progress(|name| {
            self.records
                .campaign_medal(&title_name, name)
                .and_then(|row| row.best_medal)
                .map(|medal| match medal {
                    oag_records::Medal::Gold => EarnedTier::Elite,
                    oag_records::Medal::Silver | oag_records::Medal::Bronze => EarnedTier::Pass,
                })
        });
        // The map opens on the event last started, as the other campaigns reopen where they
        // were left. A name the map no longer lists leaves it on its default.
        if let Some(name) = self.records.campaign_cursor(&title_name).grid {
            frontend.select_campaign_event(&name);
        }
        if let Some(reads) = self
            .shell
            .as_ref()
            .and_then(|shell| shell.map_reads.as_ref())
        {
            boot::reveals2048::refresh(frontend, reads, title, &self.records, &title_name);
            boot::tiers2048::refresh_locks(
                frontend,
                title,
                &reads.grids,
                &self.records,
                &title_name,
            );
        }
        // What a launch off the map would fly before the player ever
        // touches `Team` this session - see `oag_ui::frontend::campaign_map`'s
        // own `CampaignMap::craft_seed` doc for why a restricted event's own
        // launch gate needs this at all. `combine_variant`'s own warning is
        // dropped rather than logged: an unrecognised `settings.race.team`
        // is the same "racing the first one it does offer" case the RACE
        // page already accepts silently at boot, and this is only ever a
        // fallback the player's own `Team` choice overrides the moment they
        // touch it.
        frontend.set_player_name(&self.settings.player.name);
        frontend.seed_craft(
            combine_variant(title, &self.settings.race.team, &self.settings.race.variant).0,
        );
        frontend.seed_hd_team(&self.settings.race.hd_team, &self.settings.race.hd_variant);
    }

    /// Takes Wipeout 2048's own Team and Options choices off its front end into the settings,
    /// "only if the player actually touched it": each is `None` until then, on every title
    /// without a touch front end too. Returns whether any was taken, which leaves menus
    /// already built showing the old values.
    pub(crate) fn apply_front_end_choices(&mut self) -> bool {
        let Stage::Frontend(stage) = self.stack.top() else {
            return false;
        };
        let mut taken = false;
        if let Some((team, variant)) = stage.frontend.team_choice() {
            self.settings.race.pick_team(team);
            self.settings.race.variant = variant.to_string();
            if let Some(shell) = self.shell.as_ref() {
                self.settings.race.note_native(shell.title.race);
            }
            taken = true;
            // The pick outlives the session: the next launch opens the screen on it and flies it.
            if let Err(e) = self.save_settings() {
                warn!("cannot save the picked craft: {e:#}");
            }
        }
        if let Some((team, variant)) = stage.frontend.hd_team_choice() {
            self.settings.race.hd_team = team.to_string();
            self.settings.race.hd_variant = variant.to_string();
            taken = true;
            if let Err(e) = self.save_settings() {
                warn!("cannot save the picked HD craft: {e:#}");
            }
        }
        if let Some(index) = stage.frontend.camera_choice() {
            self.settings.graphics.camera_view = match index {
                0 => display::CameraView::Close,
                2 => display::CameraView::Internal,
                _ => display::CameraView::Far,
            };
            taken = true;
        }
        // `OptionsPilot`'s list is `FE_OFF`, `FE_NORMAL`, `FE_SUPER`.
        if let Some(index) = stage.frontend.pilot_choice() {
            self.settings.controls.pilot_assist = match index {
                0 => Level::Off,
                1 => Level::Normal,
                _ => Level::Extreme,
            };
            taken = true;
        }
        if let Some(percent) = stage.frontend.music_choice() {
            self.settings.audio.music_volume =
                oag_sound::Volume::try_from(percent).unwrap_or_default();
            taken = true;
        }
        if let Some(percent) = stage.frontend.sfx_choice() {
            self.settings.audio.sfx_volume =
                oag_sound::Volume::try_from(percent).unwrap_or_default();
            taken = true;
        }
        taken
    }

    /// Hands the window back to the menus when the map was backed out of or
    /// launched an event (or, on a map returned to, a tile off its mode grid); a no-op while
    /// no map is open.
    pub(crate) fn poll_hosted_map(&mut self) {
        let Stage::Frontend(stage) = self.stack.top() else {
            return;
        };
        // Over the menus, or over the campaign screen that opened it.
        let over_screen = match self.stack.below(1) {
            Some(Stage::Menu(_)) => false,
            Some(Stage::Screen(_)) => true,
            _ => return,
        };
        let mut card = None;
        let launch = if stage.frontend.is_finished() {
            card = stage.frontend.launched_card();
            Some(stage.frontend.launch().cloned())
        } else if stage.frontend.left_map() {
            None
        } else {
            return;
        };
        let chose = self.apply_front_end_choices();
        if let Some(gone) = self.pop_activity() {
            self.park_campaign_map(gone, over_screen);
        }
        if let Some(launch) = launch {
            // A tile's page is of menus built before the choices: build them again.
            if chose
                && matches!(launch, Some(Launch::Page(_)))
                && let Err(e) = self.open_menus()
            {
                warn!("cannot rebuild the menus: {e:#}");
            }
            self.follow_launch(launch, card);
        }
    }
}

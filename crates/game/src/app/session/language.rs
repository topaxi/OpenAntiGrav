//! Reloading the front end after a LANGUAGE row pick, live.
//!
//! Split out of `session/menus.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py` - a move, with no behaviour change.

use super::preps::{Reload, TreeInputs};

use crate::prompts::{glyphs_exchanged, substitution};
use crate::{boot, movie};
use oag_ui::menu;

use crate::app::race_stage::endrace_touch::EndRace;
use crate::app::stage::Stage;

use super::{Session, Shell};

impl Session {
    /// Reloads every disc-derived, language-scoped piece of the front end
    /// after a LANGUAGE row pick, instead of leaving the switch to sit until
    /// the next boot - see `main::session::apply::Session::apply_setting`'s
    /// `"language"` arm. The MODS page calls it too when a texture pack is switched
    /// ([`Session::switch_selected_mod`]): the faces are built with the shell, from the
    /// packs the settings leave on.
    ///
    /// **Re-runs `boot::load_shell`, the exact call a fresh boot makes**,
    /// rather than re-deriving which fields the new language touches by
    /// hand - a hand-picked subset is how `race::hud::load_hud`'s own `None`
    /// (never the player's language) went unnoticed for as long as it did.
    /// `load_shell` is measured at 0.05 s on the EU disc (see its own doc),
    /// so paying it again from a keypress costs about what a first boot
    /// already pays before its intro even starts. The result is folded into
    /// [`Shell::from_boot`] - the same function [`crate::app::prepare::Pending::windowed`]
    /// calls - so a live switch and a fresh boot cannot read the same
    /// `boot::Shell` two different ways.
    ///
    /// **Builds the menu tree again** ([`crate::menu_tree::rebuilt`], the call a MODS
    /// page switch makes) when the run has mods to read, so every row's label, a mod's
    /// `strings/<language>.toml` and the MODS page's listing resolve against the new
    /// language. The menu model is rebuilt on that tree and reopened on the pages and rows
    /// the player stood on ([`Session::reopened_menu`]), so a player standing on LANGUAGE
    /// is still standing there afterwards. A `--menu` file has no mods: its tree is kept as
    /// built and only the supplied lists are re-`supply`d, the same mechanism
    /// [`super::menus::Session::resupply_tracks_for_mode`] uses for a MODE change.
    ///
    /// The extras' own rows follow `oag_ui::strings::project_table`, a project-owned
    /// translation layer separate from the disc's, which has English and French only.
    ///
    /// A parked race's own `hud::Assets` is not touched: it already resolved
    /// its strings and fonts when that race loaded, and reaching into a
    /// suspended `RaceStage` to swap them is out of scope here - resuming it
    /// still shows whatever language was live when it started, and a fresh
    /// LAUNCH RACE picks up the new one through `Session::launch_race`.
    ///
    /// A no-op when nothing has booted yet (`self.race_options` is `None`,
    /// which only the disc chooser reaches) or the reload itself fails -
    /// reported rather than losing the front end the player is standing in.
    pub(crate) fn resupply_language(&mut self) {
        let Some(race_options) = self.race_options.as_ref() else {
            return;
        };
        if self.shell.is_none() {
            return;
        }
        let options = boot::Options {
            source: race_options.source.clone(),
            dlc: race_options.dlc.clone(),
            // The default leg, whatever the run actually booted on: this
            // reload never touches a movie, so the only thing `leg` decides
            // for `load_shell` - which `BootStep`s `walked` names - is
            // discarded output here, exactly like `_archives` below.
            leg: oag_ui::frontend::Leg::default(),
            language: self.settings.language.clone(),
            movie: None,
            audio_cache: oag_source::cache::default_audio_cache_dir(),
            extent: movie::Extent::Whole,
            no_video: true,
            find_texture_packs: Some(crate::texture_pack::finder(&self.settings.mods)),
        };
        let style = crate::front_end_style::style_of(&self.settings).map(str::to_string);
        // The mods' own files are read with the shell, not on the frame it lands.
        let tree = self
            .shell
            .as_ref()
            .and_then(|shell| shell.rebuild)
            .map(|rebuild| TreeInputs {
                switches: self.settings.mods.clone(),
                language: self.settings.language.clone(),
                updated: rebuild.updated,
            });
        self.start_shell_reload(options, style, tree);
    }

    /// The reload [`Self::resupply_language`] asked for, once its worker is done.
    pub(crate) fn apply_shell_reload(&mut self, reload: Reload) {
        let Reload {
            shell: boot_shell,
            title,
            loading,
            rebuilt,
        } = reload;
        let Some((definition, mods, custom_campaigns, rebuild)) =
            self.shell.as_ref().map(|shell| {
                (
                    shell.definition.clone(),
                    shell.mods.clone(),
                    shell.custom_campaigns.clone(),
                    shell.rebuild,
                )
            })
        else {
            return;
        };
        oag_raceplay::loader_log::lines(&boot_shell.report);
        // A selection screen's read ahead holds textures decoded under the pack as it was.
        self.opening_reads = Default::default();
        let rebuilt_tree = rebuilt.is_some();
        let mut shell = Shell::from_boot(title, definition, &boot_shell);
        shell.mods = mods;
        shell.custom_campaigns = custom_campaigns;
        shell.rebuild = rebuild;
        if let Some(rebuilt) = rebuilt {
            self.custom_tracks.set_mod_files(&rebuilt.2.tracks);
            shell.adopt_rebuilt(rebuilt);
            // Read through the mods' entries as they were.
            self.disc_data = Default::default();
        }
        // Decoded once at boot and language-independent, so it rides across.
        shell.menu_sfx = self.shell.as_ref().and_then(|old| old.menu_sfx.clone());
        let tracks = self.track_choices(&shell);
        let reopened = if rebuilt_tree {
            self.reopened_menu(&shell)
        } else {
            None
        };
        let device = &self.gpu.device;
        let queue = &self.gpu.queue;
        if let Some(stage) = self.stack.menus_mut() {
            if let Some(mut model) = reopened {
                model.take_over(&stage.menu);
                stage.menu = model;
            }
            stage.menu.supply(menu::ValueSource::Tracks, &tracks);
            stage.menu.supply(menu::ValueSource::Teams, &shell.teams);
            stage
                .menu
                .supply(menu::ValueSource::RaceModes, &shell.modes);
            stage
                .menu
                .supply(menu::ValueSource::Languages, &shell.languages);
            stage
                .menu
                .supply(menu::ValueSource::FrontEndStyles, &shell.front_end_styles);
            // The footer chrome and the row-drawing setup - mirrors
            // `Session::open_menus`' own build of these from `shell`, since a
            // `MenuStage` keeps its own copies rather than reading `self.shell`
            // fresh every frame.
            stage.nav_legend = super::player_name::tagged(
                shell.nav_legend.clone(),
                &self.settings.player,
                shell.title,
            );
            stage.ticker = shell.ticker.clone();
            stage.frame = if stage.pause_view.is_some() || stage.pause_scrim.is_some() {
                let space = stage.skin.space();
                (shell.frame).over_parked_race(space, stage.pause_view.is_some())
            } else {
                shell.frame.clone()
            };
            stage.default_atlas = shell.font.clone();
            stage.stats_atlas = shell
                .buttons_font
                .clone()
                .filter(|_| shell.menu_skin.stats_font.is_some());
            stage.small_atlas = shell
                .title_font
                .clone()
                .filter(|_| shell.menu_skin.small_font.is_some());
            stage.pens = oag_ui_screens::shell::fonts::pens_of(shell.menu_skin);
            let rows_face = shell
                .menu_font
                .clone()
                .unwrap_or_else(|| shell.font.clone());
            let mut skin = menu::Skin::new(shell.menu_skin, shell.space, rows_face.line_height);
            skin.set_row_ink(oag_ui::pointer::RowInk::measure(&rows_face));
            skin.set_chrome(&shell.frame);
            let reserve_note = crate::app::menu_stage::reserves_note(&stage.menu);
            stage
                .menu
                .set_visible_rows(menu::visible_rows(&skin, &shell.frame, reserve_note));
            stage.menu.set_strip_layout(skin.strip().is_some());
            stage.menu.set_reveal_attached(
                shell.title.main_menu.attached == oag_title::Attached::Revealed,
            );
            stage.text_atlas = rows_face;
            stage.skin = skin;
            boot::fonts::install_faces(
                &mut stage.renderer,
                device,
                queue,
                shell.menu_skin,
                &shell.font,
                shell.title_font.clone(),
                shell.buttons_font.clone(),
            );
            // The art a texture pack draws is in the sheet: the frame and rows just rebuilt
            // sample the new one.
            stage.renderer.set_sprites(device, queue, &shell.sprites);
            // Only a changed style changes the backdrop: a language keeps the running one.
            if stage.restyle.is_some() {
                if let Some(assets) = &shell.fury_backdrop {
                    assets.install(&mut stage.renderer, device, queue);
                }
                stage.styled = (shell.fury_backdrop.as_ref()).and_then(|assets| assets.live());
            }
            if let Some(fade) = &mut stage.restyle {
                fade.landed(crate::app::menu_stage::restyle::ground(&stage.frame));
            }
            self.stalled = true;
        }
        self.shell = Some(shell);
        // Adds what the MODE row's list has on this page only.
        self.resupply_race_modes();
        oag_raceplay::loader_log::lines(&loading.notes);
        self.loading_assets = loading;
    }
}

impl Session {
    /// The buttons a front-end screen leaves and opens Help on, for a screen that authors no Help
    /// button of its own (`oag_title::Title::menu_buttons`).
    pub(super) fn roles(&self) -> oag_ui::roles::Roles {
        self.roles_with_help(oag_gameplay::input::Button::Triangle)
    }

    /// The key hint printed when the menus open, naming the keys and the pad button that go back
    /// on this title and pressing under the player's MENU BACK choice (`hints::shell_keys`).
    pub(super) fn shell_keys_hint(&self) -> String {
        let back = self.roles().back;
        let keys = self.controls.bound_keys(back);
        crate::app::hints::shell_keys(
            &oag_ui::strings::project_table(self.settings.language.as_deref()),
            back,
            &keys,
        )
    }

    /// The line under the on-screen keyboard, naming the Back button of this title and pressing.
    pub(super) fn keyboard_hint(&self) -> String {
        oag_ui_screens::prompt::hints::keyboard_hint(
            self.shell.as_ref().map(|shell| &shell.strings),
            self.roles().back,
        )
    }

    /// The line under Pulse's own `TagInput` row, naming the Back button likewise.
    pub(super) fn tag_entry_hint(&self) -> String {
        oag_ui_screens::prompt::hints::tag_entry_hint(
            self.shell.as_ref().map(|shell| &shell.strings),
            self.roles().back,
        )
    }

    /// Words an open prompt's hint line for the device in use, when that changed.
    fn follow_prompt_words(&mut self, by_keys: bool) {
        let Some((tag_entry, named_keys)) = self
            .stack
            .menus()
            .and_then(|stage| stage.prompt.as_ref())
            .map(|prompt| (prompt.is_tag_entry(), prompt.hints_name_keys()))
        else {
            return;
        };
        if named_keys == by_keys {
            return;
        }
        let strings = self.shell.as_ref().map(|shell| &shell.strings);
        let hint = match (by_keys, tag_entry) {
            (true, false) => oag_ui_screens::prompt::hints::keyboard_keys_hint(strings),
            (true, true) => oag_ui_screens::prompt::hints::tag_entry_keys_hint(strings),
            (false, false) => self.keyboard_hint(),
            (false, true) => self.tag_entry_hint(),
        };
        if let Some(prompt) = self
            .stack
            .menus_mut()
            .and_then(|stage| stage.prompt.as_mut())
        {
            prompt.set_hint(hint, by_keys);
        }
    }

    /// [`Self::roles`] for a screen whose own `Redirect` opens Help on `authored_help`.
    pub(super) fn roles_with_help(
        &self,
        authored_help: oag_gameplay::input::Button,
    ) -> oag_ui::roles::Roles {
        let Some(shell) = &self.shell else {
            return oag_ui::roles::Roles::default();
        };
        crate::prompts::roles(
            shell.title,
            shell.platform,
            self.settings.controls.menu_back_value(),
            authored_help,
        )
    }

    /// Sets this frame's prompt substitution on the stage's renderer.
    ///
    /// Every frame rather than on change: a stage built since the last frame
    /// has a fresh renderer, and the substitution is a handful of pairs.
    pub(super) fn refresh_prompts(&mut self) {
        let Some((title, platform)) = self
            .shell
            .as_ref()
            .map(|shell| (shell.title, shell.platform))
        else {
            return;
        };
        let style = self.settings.controls.prompt_style_value();
        let style = self.prompt.style_override.unwrap_or(style);
        let family = self.controls.prompt_family(style);
        if self.prompt.family_logged != Some(family) {
            self.prompt.family_logged = Some(family);
            log::debug!(
                "button prompts: {} (style {}, last used {:?})",
                family.map_or("the disc's own", |family| family.name()),
                style.name(),
                self.controls.prompt_used(),
            );
        }
        self.follow_prompt_words(family == Some(oag_title::prompts::PromptFamily::Keyboard));
        let controls = &self.controls;
        let exchange = glyphs_exchanged(title, platform, &self.settings);
        let substitution = substitution(title.prompts, family, exchange, &|button| {
            controls.bound_keys(button)
        });
        match self.stack.top_mut() {
            Stage::Frontend(stage) => stage.renderer.set_prompt_substitution(substitution),
            Stage::Menu(stage) => stage.renderer.set_prompt_substitution(substitution),
            Stage::Screen(_) => {
                if let Some(stage) = self.stack.menus_mut() {
                    stage.renderer.set_prompt_substitution(substitution);
                }
            }
            Stage::Race(stage) => {
                if let Some(EndRace::Disc(runtime)) = &mut stage.endrace {
                    runtime.set_prompt_substitution(substitution);
                }
            }
            _ => {}
        }
    }
}

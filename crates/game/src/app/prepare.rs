//! Everything a run needs that depends on *which* source it opened.
//!
//! This used to be the middle of `main`, run once as soon as
//! [`oag_source::source::resolve`] had answered. It is a module of its own now
//! because the answer can arrive later: with no source named and several images
//! on the search path, [`crate::launcher`] puts them on screen and the pick
//! comes from a window that is already open. Both routes run the same code
//! here, so a launched boot and a named one cannot drift apart.
//!
//! The split is by *dependency*, not by tidiness. [`Pending`] is what the
//! command line and the settings file decided, none of which needs a disc;
//! [`Prepared`] is what only a source can produce. `main` keeps everything
//! that is neither - the mixer, which opens against a device rather than a
//! disc, and the menu definition, which is ours and must fail before a window
//! whichever route is taken.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::{boot, loading, movie, prefetch, settings};
use oag_raceplay as race;
use oag_ui::frontend;
use oag_ui::{menu, strings};

use crate::app::args::{resolve_difficulty, resolve_scheme};
use crate::app::cli::Cli;
use crate::app::hints;
use crate::app::session::Shell;

/// What the command line settled that does not depend on a disc.
///
/// Held rather than consumed so that both routes can read it: the eager one
/// once, the launcher's once per pick - and a player who backs out of a boot
/// and picks a different image would read it again.
pub(crate) struct Pending {
    /// `--ballisticng-track` resolved to a catalogue entry, or `None` when not given.
    pub(crate) foreign_entry: Option<oag_raceplay::catalogue::Track>,
    pub(crate) cli: Cli,
    pub(crate) settings: settings::Settings,
    /// Our own menu tree, parsed in `main` so that a broken `--menu` file is a
    /// startup error on every route rather than something a player meets after
    /// the intro.
    pub(crate) definition: menu::Definition,
    /// What the tree is rebuilt from once a title is known: its own main menu
    /// plus the built-in extras and the player's mods.
    pub(crate) menu_source: MenuSource,
    pub(crate) dlc: Vec<PathBuf>,
    pub(crate) class: String,
    pub(crate) mode: oag_race::Mode,
    pub(crate) leg: frontend::Leg,
    pub(crate) pose: Option<race::PoseRequest>,
    /// `--field-from`: the opponents a captured frame had, empty for a race.
    pub(crate) field: Vec<crate::app::pose::FieldCraft>,
    /// `--hud-state`: the HUD's race state, imposed.
    pub(crate) hud_state: Option<race::CaptureHud>,
    pub(crate) camera: Option<race::CameraOverride>,
}

/// Where a run's menu tree comes from.
pub(crate) enum MenuSource {
    /// The project's tree with mods: built for the title once it is known.
    Mods(Box<crate::mods::Mods>),
    /// A `--menu` file, taken whole: no title trimming, no mods.
    Custom,
}

/// What only a source can produce.
pub(crate) struct Prepared {
    /// The cheap half of the boot - 0.05 s on the EU disc, against 4.9 s for
    /// the movies still decoding on [`Self::media`].
    pub(crate) boot_shell: boot::Shell,
    pub(crate) media: boot::worker::MediaWorker,
    pub(crate) shell: Shell,
    pub(crate) loading_assets: loading::Assets,
    pub(crate) race_options: race::Options,
    pub(crate) music_discs: oag_sound::MusicDiscs,
    /// What `--prefetch` asked for, not started. See `Session::start_prefetch`.
    pub(crate) prefetch: Option<prefetch::Options>,
}

impl Pending {
    /// The menu tree for `title`: its own main menu, then the extras and the
    /// player's mods attached to it. `updated` is whether the title's update is
    /// mounted. Logs what each mod did.
    pub(crate) fn menu_for(
        &self,
        title: &'static oag_title::Title,
        platform: oag_assets::Platform,
        updated: bool,
    ) -> Result<(
        menu::Definition,
        Vec<crate::mods::Listing>,
        crate::campaign::custom::Installed,
    )> {
        let MenuSource::Mods(mods) = &self.menu_source else {
            return Ok((self.definition.clone(), Vec::new(), Default::default()));
        };
        crate::menu_tree::mods_menu(
            mods,
            self.settings.language.as_deref(),
            title,
            platform,
            updated,
        )
    }

    /// The boot sequence's own options for one source.
    pub(crate) fn boot_options(&self, source: &str) -> boot::Options {
        boot::Options {
            source: source.to_string(),
            dlc: self.dlc.clone(),
            // The string table follows the saved language, so a player who
            // picked French once reads French from the next boot rather than
            // only having the picker skipped.
            language: self.settings.language.clone(),
            leg: self.leg,
            // `None` when `--movie` was not given: which entry that is depends
            // on the source's own title, not known here yet, so `boot::load`
            // resolves it once the source is open. See `boot::Options::movie`.
            movie: self.cli.boot.movie.clone(),
            audio_cache: oag_source::cache::default_audio_cache_dir(),
            // Every frame by default: the movie the disc plays is 1200 frames
            // long and its last one is the Wipeout Pulse logo, so a cap would
            // stop the sequence before the thing it exists to show.
            extent: self
                .cli
                .boot
                .movie_frames
                .map_or(movie::Extent::Whole, movie::Extent::Frames),
            no_video: self.cli.boot.no_video,
            // The packs on now; a MODS page switch reloads the shell with the new ones.
            find_texture_packs: Some(crate::texture_pack::finder(&self.settings.mods)),
        }
    }

    /// What a race off this source is flown on.
    ///
    /// `opponent_teams` comes from the boot shell on the windowed route and is
    /// empty everywhere else, which is the whole grid in the player's own hull -
    /// see [`race::Options::opponent_teams`].
    pub(crate) fn race_options(&self, source: &str, opponent_teams: Vec<String>) -> race::Options {
        let mut options = race::Options {
            source: source.to_string(),
            // `None` outside a two-title race - the ordinary CLI/menu route names
            // one source, and `race::load` treats that as "craft comes from
            // the same place as the track". See `race::Options::craft_source`.
            craft_source: self.cli.race_setup.craft_source.clone(),
            hud_style: self
                .cli
                .race_setup
                .hud_style
                .clone()
                .or_else(|| self.settings.display.hud_style_choice()),
            add_on_campaign: self.cli.race_setup.add_on_campaign.clone(),
            campaign: false,
            dlc: self.dlc.clone(),
            // Passed straight through, `None` included: `race::load` resolves an
            // unnamed circuit from the title it opened, which is the only place
            // the title is known. See `race::Options::track`.
            track: self.cli.race_setup.track.clone(),
            boost_zoom: self
                .settings
                .graphics
                .boost_zoom
                .then(oag_source::title::borrowed_zoom_ring),
            wingtip_contrails: crate::launcher::wingtip_contrails(
                self.settings.graphics.wingtip_contrails,
            ),
            own_shield: self.settings.graphics.own_shield,
            opponent_paint: self.settings.display.opponent_paint,
            quake_fx: self.settings.graphics.quake_fx,
            advert_cards: self.settings.graphics.advert_cards,
            // A still picture must hold the movie frame of its tick; a render benchmark is a
            // screenshot run too, and measures the worker a player's race uses.
            screen_video: Some(crate::movie::screen_opener(
                self.cli.screenshot.is_some() && !crate::race_capture::is_render_bench(),
            )),
            water: oag_display::display::Water::default(),
            shadow_resolution: oag_display::display::ShadowResolution::default(),
            scene_precision: oag_display::display::ScenePrecision::default(),
            circuit_lighting: oag_display::display::CircuitLighting::default(),
            reflection_resolution: oag_display::display::ReflectionResolution::default(),
            bloom: oag_display::display::BloomLevel::default(),
            reflection_timed: None,
            foreign_track: self
                .foreign_entry
                .as_ref()
                .and_then(|entry| entry.foreign.clone()),
            // Filled at launch (`crate::mod_extensions::attach`), from the mods on then.
            extensions: Vec::new(),
            find_extensions: None,
            mods_off: Default::default(),
            recorded_mods: None,
            find_race_mods: None,
            recorded_active_mods: None,
            // Filled at launch (`crate::texture_pack::attach`), from the packs on then.
            find_texture_packs: None,
            no_overrides: false,
            network: false,
            race_layering: None,
            // Passed straight through like `track` above, `None` included:
            // `race::load` resolves an unnamed team from the title it opened,
            // which is the only place the title is known. See
            // `race::Options::team`.
            team: self.cli.race_setup.team.clone(),
            // Passed straight through, `None` included: a team with no
            // `HullVariant` axis, or a stem it does not offer, is the same
            // "unrecognised, race the baseline and say so" shape `team`
            // and `track` already resolve at. See
            // `race::Options::hull_variant`.
            hull_variant: self.cli.race_setup.variant.clone(),
            // `race::Options::skin` - the player's own paint job, resolved
            // against what the team declares once the source is open.
            skin: self.cli.race_setup.skin.clone(),
            livery: self.cli.race_setup.livery.clone(),
            class: self.class.clone(),
            // See `race::Options::no_driver_for_class`.
            no_driver_for_class: !oag_ai::coverage::project_driver_covers(&self.class),
            server_source: false,
            mixed_room: None,
            mode: self.mode,
            // **From the settings here too, the same reason `difficulty`
            // below is** - `--race` has its own `settings::Settings`, loaded
            // the same way the menus' does, and a `None` baked in here is
            // what made `race::load` fall back to the chain's own default
            // language regardless of what the player had saved. Kept in
            // step with the *live* value at every menu-driven launch by
            // `Session::launch_race`, which overwrites this same field from
            // `self.settings.language` right before `race::load` runs - see
            // that function's own doc for why a value set once here would
            // go stale the moment the OPTIONS page's LANGUAGE row changes it.
            language: self.settings.language.clone(),
            // The saved KILLS row, for an Eliminator only; no CLI flag names
            // one. See `race::Options::eliminator_kill_target`.
            eliminator_kill_target: self.settings.race.eliminator_kill_target(self.mode),
            // The saved TARGET row, for an Eliminator only; the campaign's cell overwrites it.
            eliminator_score_target: self.settings.race.eliminator_score_target(self.mode),
            // No menu row: only a campaign event has a clock, and its load writes it.
            eliminator_time_limit: None,
            // The saved ZONE TARGET row, for a Zone Battle only; a campaign cell writes its own.
            zone_battle_target: self.settings.race.zone_battle_target(self.mode),
            // The saved RULES row, for an Eliminator only.
            eliminator_rules: self.settings.race.eliminator_rules(self.mode),
            // `None` for the same reason - the campaign is the only writer
            // of this field. See `race::Options::laps_override`.
            laps_override: None,
            // The saved WEAPONS row, for a single race only. See
            // `race::Options::weapons_override`.
            weapons_override: self.settings.race.weapons_override(self.mode),
            active_weapon_pads: None,
            speed_pads: None,
            zone_stage: self.cli.race_debug.zone_stage,
            exposure_hold: self.cli.race_debug.hold_exposure,
            opponent_teams,
            // Only `race::load_event`'s 2048-campaign resolution and a captured field
            // (`--field-from`, one team per row) set this. See `race::Options::grid_teams`.
            shuffle_grid: false,
            campaign_board: None,
            campaign_event: None,
            grid_teams: self
                .field
                .iter()
                .map(|craft| Some(craft.team.clone()))
                .collect(),
            // The join screen's Ship Selects fill this at launch; `--seat-team`
            // is the headless way.
            seat_picks: self.cli.race_setup.seat_picks(),
            // See `race::Options::zone_model`: on since `fc01_dummy`'s road was read.
            zone_model: true,
            ai_prototypes: false,
            hull_shine: !self.cli.capture_view.no_hull_shine,
            hull_wreck: !self.cli.wreck.no_hull_wreck,
            track_shine: !self.cli.capture_view.no_track_shine,
            ribbon: self.cli.race_debug.ribbon,
            no_effects: self.cli.audio.no_effects,
            collision: self.cli.race_debug.collision,
            // **From the settings here, not only in the menu path.** `--race`
            // bypasses the menus entirely, and a difficulty wired only into
            // `LaunchRace` would be silently ignored by the flag most testing
            // uses. Same shape as the scheme: an unrecognised token is reported
            // and the default is used rather than failing the boot.
            difficulty: resolve_difficulty(&self.settings),
            skill_level: None,
            opponents: self.cli.race_debug.opponents || self.cli.driver.people() > 1,
            // The load reads a title's authored split HUD for two views. Windows are not
            // views: each shows the whole-screen HUD, which is the sheet one view packs.
            views: match self.cli.driver.window_layout() {
                Ok(layout) if !layout.is_empty() => {
                    u8::try_from(crate::split_screen::views_for(&layout)).unwrap_or(u8::MAX)
                }
                _ => self.cli.driver.players,
            },
            // Every seat of every window, which `views` is not (see `Options::people`).
            people: self.cli.driver.people(),
            trail_sparks: self.cli.race_debug.trail_sparks,
            seed: self.cli.seed(),
            roster_seed: None,
            advert_seed: self.cli.capture_view.advert_seed,
            tournament_grid: Vec::new(),
            tournament_grid_places_people: false,
            pose: self.pose,
            field: self.field.iter().map(|craft| craft.pose).collect(),
            hud: self.hud_state.clone(),
            world_clock_offset: self.cli.capture_view.world_clock_offset.unwrap_or(0.0),
            gantry_seconds: self.cli.capture_view.gantry_seconds,
            flame_seconds: self.cli.capture_view.flame_clock,
            camera: self.camera,
            fov_override: self
                .cli
                .capture_view
                .camera_fov
                .filter(|_| self.camera.is_none() && self.cli.capture_view.no_camera),
            demo: false,
        };
        // A track file that borrows from another title's disc races as a two-title race
        // with that disc as the track source (ADR-0076 decision 13).
        match crate::custom_tracks::route_to_host(&mut options, oag_source::title::identify, || {
            crate::launcher::distinct_titles(&crate::launcher::survey(
                &oag_source::source::candidates(),
            ))
        }) {
            Ok(Some(line)) => log::info!("{line}"),
            Ok(None) => {}
            Err(why) => log::warn!("{why}"),
        }
        options
    }

    /// The control scheme every race this run starts is driven with.
    pub(crate) fn scheme(&self) -> oag_gameplay::ControlScheme {
        resolve_scheme(&self.cli, &self.settings)
    }

    /// Which releases this machine has, for the music source.
    ///
    /// Answering it means opening every disc image on the search path, which is
    /// not something to do while a menu is on screen - so it happens here, with
    /// the rest of the load, rather than when the AUDIO page is opened. Skipped
    /// under `--dry-run` for the same reason the music is.
    pub(crate) fn music_discs(&self, source: &str) -> oag_sound::MusicDiscs {
        if self.cli.diagnostics.dry_run {
            return oag_sound::MusicDiscs::default();
        }
        // On a worker: a title picked in the launcher loads inside one frame,
        // and a PSP survey opens every image on the search path (359 ms on
        // the Steam Deck). Every music start waits for it on its own worker.
        let discs = oag_sound::MusicDiscs::survey_in_background(source, &crate::sound::GameLibrary);
        // The other discs and the folders in settings are read on workers of their own, so a
        // hung mount never delays the booted disc's music.
        let reader: std::sync::Arc<dyn oag_sound::folders::Reader> = std::sync::Arc::new(
            oag_sound::folders::Disk::cached_in(oag_source::cache::default_audio_cache_dir()),
        );
        // With no soundtrack nothing plays from the pool, so its scan of every other disc and
        // folder has nothing to serve.
        if !self.cli.audio.no_soundtrack {
            discs.start_pool(
                &self.settings.music_switches(),
                &self.settings.audio.music_folders,
                &reader,
            );
        }
        discs
    }

    /// The whole windowed load for one source.
    ///
    /// **The cheap half of the boot, and the only part a window waits on.**
    /// Measured on the EU disc: 0.05 s here against 4.9 s for the movies, which
    /// `MediaWorker` runs on a thread of its own while winit opens the window
    /// and the loading screen goes up over it. Before this split the whole 5
    /// seconds ran before winit had been asked for a window at all, so there
    /// was nothing on screen to say the game had started.
    ///
    /// # Errors
    ///
    /// Propagates [`boot::load_shell`].
    pub(crate) fn windowed(&self, source: &str) -> Result<Prepared> {
        let music_discs = self.music_discs(source);
        let options = self.boot_options(source);

        let (mut boot_shell, mut archives, title) =
            boot::load_shell_in(&options, crate::front_end_style::style_of(&self.settings))?;
        log::info!("{}: {source}", title.name);
        // Drained rather than iterated: `boot::assemble` appends its own lines
        // to this same list, and the hand-off prints what it finds there.
        // Leaving these in would print the whole first half twice, seconds
        // apart, which reads as the disc having been opened again.
        oag_raceplay::loader_log::lines(boot_shell.report.drain(..));
        // Read while the archives are still in hand: the media worker takes
        // them next. A few kilobytes, and silence on a title with no bank.
        let menu_sfx = crate::sound::load_menu_sfx(
            &mut archives,
            title,
            // The style the served front end is in. See `boot::sprites::fury_style`.
            boot_shell
                .frame
                .blocks
                .as_ref()
                .is_some_and(|blocks| blocks.fury),
        );
        oag_raceplay::loader_log::lines(menu_sfx.report());
        // Read before the media worker takes the archives: 2048's main menu
        // grows two tiles when its update is mounted.
        let updated = !archives.patch.is_empty();
        // `--replay-png` goes straight to its file: no boot movie is read, and the session
        // opens the menus on its first frame (`Session::frame`).
        if self.cli.shot.replay_png.is_some() {
            boot_shell.movie_name = None;
            boot_shell.second_movie_name = None;
        }
        let media = boot::worker::MediaWorker::spawn(archives, &boot_shell, &options);

        // Every team the player's own source declares, in the definition's file
        // order, DLC packs included. `livery::teams_for_slots` decides which
        // slot flies which, with Pulse's own roster draw off the race seed.
        let race_options = self.race_options(
            source,
            boot_shell
                .teams
                .iter()
                // A team offered only through its numbered craft (Omega's 2048-era
                // five) is not drawn as an opponent: nothing chose which craft.
                .filter(|team| !title.race.names_no_craft(&team.id))
                // Guests join the list of a race whose player picked one, and no other.
                .filter(|team| !title.race.is_pack_guest(&team.id))
                .map(|team| team.id.clone())
                .collect(),
        );

        // The three lists that come off the disc rather than out of the
        // definition: what is raceable, who can be raced for, and what
        // languages exist. All carry a label the player reads and a value the
        // settings file stores, and on a circuit or a team those are different
        // strings - `16_Track` and `Mantis` against their localised names,
        // which are shipped content and only ever live in memory.
        let (mut definition, mods, custom_campaigns) =
            self.menu_for(title, boot_shell.platform, updated)?;
        crate::menu_tree::finish_definition(
            &mut definition,
            title,
            boot_shell.platform,
            &boot_shell.strings,
            &crate::menu_tree::disc_probe(),
        );
        // Built through `Shell::from_boot` rather than a literal here, so
        // this boot and a live LANGUAGE-row switch
        // (`Session::resupply_language`) read the same `boot::Shell` the
        // same way - see that function's own doc.
        let mut shell = Shell::from_boot(title, definition, &boot_shell);
        shell.mods = mods;
        shell.custom_campaigns = std::sync::Arc::new(custom_campaigns);
        shell.menu_sfx = Some(menu_sfx);
        // What the MODS page's switches rebuild the tree from, live: a `--menu` file has
        // no mods to switch.
        shell.rebuild = matches!(self.menu_source, MenuSource::Mods(_))
            .then_some(crate::app::session::MenuRebuild { updated });

        println!("\n{}", hints::menu_keys(&boot_shell.strings));

        // Unconditional, where it used to be `--prefetch` only. Its two extra
        // archive reads used to buy nothing on a boot that went straight to the
        // front end; every windowed boot now shows the loading screen while the
        // movies decode, so every windowed boot needs the tips and the glow
        // strip.
        let loading_assets = {
            let assets = loading::Assets::load_for(
                source,
                &boot_shell.strings,
                boot_shell.entries.as_deref(),
                crate::front_end_style::style_of(&self.settings),
                self.settings.language.as_deref(),
            );
            oag_raceplay::loader_log::lines(&assets.notes);
            assets
        };

        Ok(Prepared {
            boot_shell,
            media,
            shell,
            loading_assets,
            race_options,
            music_discs,
            // Asked for, not started: see `Session::start_prefetch`.
            prefetch: self.cli.boot.prefetch.then(|| prefetch::Options {
                source: source.to_string(),
                audio: oag_source::cache::default_audio_cache_dir(),
            }),
        })
    }
}

/// Parses our own menu tree, or the one `--menu` names, and keeps what is
/// needed to rebuild it for a title.
///
/// Here rather than in `main`'s body only because it is the last thing between
/// the command line and a source; it reads no disc and depends on nothing this
/// module produces. `language` resolves a row's `string_id`, when it names
/// one - see `oag_ui::strings::project_table` for why this, and not the
/// disc's own `StringTable`, is what a caller this early can ever have. The tree
/// returned is the title-less one (every row the extras place); the title's own
/// trimming happens in [`Pending::menu_for`].
///
/// # Errors
///
/// A `--menu` file that will not read, or a definition that will not parse.
pub(crate) fn definition(
    cli: &Cli,
    language: Option<&str>,
    switches: &crate::settings::Mods,
) -> Result<(menu::Definition, MenuSource)> {
    match cli.menu_args.menu.as_deref() {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("reading {}", path.display()))?;
            let strings = strings::project_table(language);
            let tree = menu::Definition::parse(&text, &strings)
                .with_context(|| format!("parsing {}", path.display()))?;
            Ok((tree, MenuSource::Custom))
        }
        None => {
            let mods = crate::mods::Mods::load(switches)?;
            let built = mods
                .build(menu::BUILT_IN, language, None)
                .context("building the menu definition")?;
            Ok((built.definition, MenuSource::Mods(Box::new(mods))))
        }
    }
}

//! What is on screen, as one enum over the four things it can be.
//!
//! [`Stage`] itself is only the switch; each variant is a module of its own
//! beside this one - [`crate::app::menu_stage`], [`crate::app::loading_stage`],
//! [`crate::app::frontend_stage`] and [`crate::app::race_stage`] - because a stage owns
//! its own assets and its own update. They are siblings rather than children
//! named `stage::menu` and the rest: the library already owns `menu`,
//! `loading`, `frontend` and `race`, and a child module of any of those names
//! shadows the import the body right here needs.

use anyhow::{Context, Result};

use crate::render::{Renderer, VideoFormat};
use crate::{boot, loading, movie, settings};
use oag_gameplay::ControlScheme;
use oag_mesh_render::mesh_render::Anisotropy;
use oag_raceplay as race;

use crate::app::frontend_stage::{FrontendStage, PendingMovie};
use crate::app::gpu::{Gpu, GpuContext};
use crate::app::launcher_stage::LauncherStage;
use crate::app::loading_stage::LoadingStage;
use crate::app::menu_stage::MenuStage;
use crate::app::race_stage::RaceStage;
use crate::app::screen_stage::Screen;

/// What the window is showing.
///
/// Both variants are boxed: a race carries the whole `World`, eight ship slots
/// wide, and an enum is as large as its largest variant wherever it is stored.
pub(crate) enum Stage {
    /// Which disc image to boot, when the run named none and found several.
    Launcher(Box<LauncherStage>),
    /// The wave and the counts, while `--prefetch` converts the disc.
    Loading(Box<LoadingStage>),
    /// The boot sequence: the intro reel, then the language picker.
    Frontend(Box<FrontendStage>),
    /// Our own menus, between the boot sequence and a race.
    Menu(Box<MenuStage>),
    /// A full-screen flow over the menus: always above a `Menu` entry, or above another screen
    /// that is (ADR-0104).
    Screen(Box<Screen>),
    /// A ship on a track.
    Race(Box<RaceStage>),
}

/// Which [`Stage`] variant an activity is, for [`crate::app::activity_stack::ActivityStack::unwind_to`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageKind {
    Launcher,
    Loading,
    Frontend,
    Menu,
    Screen,
    Race,
}

impl crate::app::activity_stack::Activity for Stage {
    type Kind = StageKind;
    fn kind(&self) -> StageKind {
        match self {
            Self::Launcher(_) => StageKind::Launcher,
            Self::Loading(_) => StageKind::Loading,
            Self::Frontend(_) => StageKind::Frontend,
            Self::Menu(_) => StageKind::Menu,
            Self::Screen(_) => StageKind::Screen,
            Self::Race(_) => StageKind::Race,
        }
    }
}

/// What [`Stage::race`] and [`Stage::build_race_stage`] build a race from beyond the GPU and
/// the loaded race.
pub(crate) struct RaceStageArgs<'a> {
    pub(crate) size: (u32, u32),
    pub(crate) anisotropy: Anisotropy,
    /// The whole settings block rather than the three values a race reads out
    /// of it. Three separate parameters is what this used to be, and each new
    /// display preference added a fourth: the values travel together, they all
    /// come from one place, and none of them is ever overridden per race. The
    /// exception is `anisotropy`, which stays its own parameter precisely
    /// because `--anisotropy` *can* override it.
    pub(crate) settings: &'a settings::Settings,
    /// The one relocated `[render_profiles.<title>]` field this scene build
    /// reads (`anti_aliasing`). Its own parameter rather than folded into
    /// `settings` above: which title's entry applies is not this
    /// function's question to answer - a caller with a `Session` resolves
    /// it from `self.shell`'s title, one with none (the `--race` direct
    /// launch, which never opens a `Shell`) falls back to
    /// [`settings::RenderProfile::default`].
    pub(crate) render_profile: &'a settings::RenderProfile,
    pub(crate) scheme: ControlScheme,
    /// `--autopilot`, its own parameter for the same reason `anisotropy` is:
    /// it is a run flag rather than a stored preference, and nothing in the
    /// settings file has any business turning it on.
    pub(crate) autopilot: bool,
    /// `--autopilot-pilot`, already resolved to a `Pilot` by
    /// `crate::app::args::autopilot_pilot` - roster lookup needs a filesystem
    /// read this function has no business making, and an unknown name is
    /// an error `main` reports before a window ever opens.
    pub(crate) autopilot_pilot: Option<oag_ai::Pilot>,
    /// `--autopilot-skill`. `clap` has already validated the token against
    /// `oag_ai::Difficulty`'s `FromStr`, so this is never a string to
    /// reject, only a choice to apply or not.
    pub(crate) autopilot_skill: Option<oag_ai::Difficulty>,
    /// The circuit `loaded` was actually requested with - `None` on the
    /// one path `race::Options::track` itself can be `None` on. Read here
    /// rather than re-derived from `loaded`: `race::Loaded` carries no
    /// `.vex` entry name of its own, only the geometry it resolved to, and
    /// `oag_records::Key` wants the disc's own path. See
    /// `oag_records::Key::track`'s own doc.
    pub(crate) track_entry: Option<&'a str>,
}

/// What [`Stage::race_loading`] draws the loading screen from, beyond the GPU and the
/// circuit's worker.
pub(crate) struct RaceLoadingArgs<'a> {
    pub(crate) music: Option<oag_sound::MusicFetchWorker>,
    pub(crate) font: &'a oag_ui::font::Atlas,
    pub(crate) sprites: &'a oag_hud::sprite::Sheet,
    pub(crate) assets: &'a loading::Assets,
    pub(crate) draw: u64,
    /// The seed the title's tip is drawn with.
    pub(crate) tip_draw: u64,
    /// The source executable's mode id for the race being loaded, which picks the loading
    /// screen's feature deck. See `loading::Screen::for_mode`.
    pub(crate) mode: Option<u32>,
    pub(crate) trace: bool,
    /// See `Stage::loading`'s own parameter of the same name.
    pub(crate) language: Option<&'a str>,
    /// The title's `Title`-role face, which a layout's caption is drawn in. See `Stage::loading`.
    pub(crate) title_font: Option<&'a oag_ui::font::Atlas>,
    /// The title's Safe Area for the player's `hud_safe_area`. See `Stage::loading`.
    pub(crate) safe_area: f32,
    /// What the track being raced supplies of its own loading screen, when it is a track file
    /// with a `[loading]` table.
    pub(crate) track: Option<&'a loading::TrackLoading>,
    /// The launched event's card or the attract demo's still, on a title that draws one.
    pub(crate) backdrop: loading::LoadBackdrop,
    /// What the race is, for the title's tip rules.
    pub(crate) tip: Option<oag_ui_screens::loading::tip_card::TipRace>,
    /// [`LoadingStage::from_event`].
    pub(crate) from_event: bool,
}

impl Stage {
    /// The disc chooser, which is the one stage with no source behind it.
    ///
    /// **The engine's own 5x7 glyphs, not a disc font**, for the same reason
    /// `App::open` builds the performance overlay from them: this runs before
    /// any archive is open, so there is no disc font to have. It is also the
    /// reason there is no `set_space` call - a space belongs to a source's own
    /// front-end XML, and the renderer's default is the PSP's 480x272, which is
    /// the grid this screen is authored in.
    ///
    /// # Errors
    ///
    /// Propagates the renderer's own pipeline build.
    pub(crate) fn launcher(gpu: &Gpu, launcher: crate::launcher::Launcher) -> Result<Self> {
        let renderer = Renderer::new(
            &gpu.device,
            &gpu.queue,
            gpu.output.config.format,
            None,
            oag_ui::font::Atlas::build(),
            &oag_hud::sprite::Sheet::default(),
        )
        .context("building the disc chooser")?;
        Ok(Self::Launcher(Box::new(LauncherStage::new(
            renderer, launcher,
        ))))
    }

    /// The loading screen, holding the half-boot it will hand the window to.
    ///
    /// **The boot sequence is carried as data rather than built and paused.**
    /// [`Stage::frontend`] spawns the intro's decode thread, and starting that
    /// ten minutes before anything reads a frame would leave a worker filling a
    /// ring nobody drains. So the front end is built at the hand-off, in
    /// [`Session::finish_loading`], and until then this owns the two halves.
    ///
    /// `media` is the worker still decoding the movies, `None` only if it was
    /// already taken - which cannot happen today, the window opening once.
    pub(crate) fn loading(
        gpu: &Gpu,
        shell: boot::Shell,
        media: Option<boot::worker::MediaWorker>,
        assets: &loading::Assets,
        trace: bool,
        // The player's chosen language, so this screen's own invented prose
        // can be overridden the same way the disc's own strings already are
        // elsewhere - see `loading::Screen::new`. Both callers have a
        // `Settings` open already; this screen goes up before any disc's own
        // language plugin does, so `Settings::language` is the only source
        // there is.
        language: Option<&str>,
        // `[graphics] hud_safe_area`: the screen is drawn inside the title's `Safe Area
        // Setting`, as the original draws it.
        hud_safe_area: Option<u8>,
    ) -> Result<Self> {
        // The **disc's** font, not the built-in 5x7 set: the tips are the
        // disc's own prose in the player's own language, and `push_text` skips
        // a glyph the atlas has no cell for - so accented text would silently
        // lose characters rather than fail. No video pipeline, this screen
        // having no movie; there is no loading movie in either build.
        let mut renderer = Renderer::new(
            &gpu.device,
            &gpu.queue,
            gpu.output.config.format,
            None,
            shell.font.clone(),
            // **The feature illustration's own sheet where this title ships
            // one**, not the front end's: `Draw::Sprite` addresses whichever
            // sheet the renderer was built with, and the loading screen draws
            // exactly one image. The front end's sheet is the right answer for a
            // title with no features and is what this drew before either way.
            assets.art.as_ref().map_or(&shell.sprites, |art| &art.sheet),
        )?;
        // The face's own line height, taken before the shell is moved into the
        // stage below: it is what the screen's own text scale is normalised
        // against, so HD's much larger face draws at the size this layout was
        // written for. See `loading::Screen::new`.
        let line_height = shell.font.line_height;
        renderer.set_face_atlas(
            &gpu.device,
            &gpu.queue,
            shell.title_font.clone(),
            shell.title_font.as_ref().map(|_| "Title"),
        );
        let safe_area = shell.title.hud_art.safe_area_scale(hud_safe_area);
        let mut screen = loading::Screen::new(assets, line_height, 0, language);
        screen.set_safe_area(safe_area);
        renderer.set_space(screen.space());
        // Sample count 1, matching `upscale::Framebuffer`'s target, which is
        // what this draws into.
        let wave = oag_render::loading::Pipeline::new(
            &gpu.device,
            &gpu.queue,
            gpu.output.config.format,
            &assets.strip,
            1,
        );
        Ok(Self::Loading(Box::new(LoadingStage {
            eye: None,
            atlas: shell.font.clone(),
            renderer,
            wave,
            // Seed 0 on the boot screen: it goes up once per run, and the
            // title that has features does not draw this one anyway.
            screen,
            shell: Some(shell),
            media,
            race: None,
            from_event: false,
            build: None,
            built_race: None,
            music: None,
            trace,
            notice: Vec::new(),
            icon: None,
        })))
    }

    /// The same screen again, over a circuit being read rather than the boot's
    /// movies.
    ///
    /// **The screen the original also has**, which the two waits above are not:
    /// the boot's movies and a prefetch are this build's own, and a race load is the
    /// one every release covers with something. So this is where a title's own
    /// loading presentation is drawn - Wipeout HD's full-screen still and its
    /// `FE_LOADINGDOT` caption, Pulse's wave and one of its tips.
    ///
    /// Takes the font and sheet rather than a `boot::Shell`, because by this
    /// point there is no boot shell left: the running session has the menus'
    /// own copies and the boot's was consumed when the front end was built.
    pub(crate) fn race_loading(
        gpu: &Gpu,
        worker: race::LoadWorker,
        args: RaceLoadingArgs<'_>,
    ) -> Result<Self> {
        let RaceLoadingArgs {
            music,
            font,
            sprites,
            assets,
            draw,
            tip_draw,
            mode,
            trace,
            language,
            title_font,
            safe_area,
            track,
            backdrop,
            tip,
            from_event,
        } = args;
        // The mode icon's clip, where the title maps one for this mode: the
        // renderer's planes are sized from its header, and the clip itself is
        // opened on a thread of its own (`crate::clip::Player`).
        // A campaign event's mode is not the launch options' (`from_event`).
        let mode = mode.filter(|_| !from_event);
        let clip = loading::icon::clip(assets, mode);
        // The track's own picture goes under the title's sheet when it supplies one.
        let own_sheet = track.and_then(|track| track.sheet(assets));
        let mut screen = loading::Screen::for_mode(assets, font.line_height, draw, language, mode);
        // A track file's own loading screen wins over the title's tip.
        let tip_sheet = match (&tip, track) {
            (Some(tip), None) => {
                screen.show_tip(assets, tip, tip_draw, font, title_font.unwrap_or(font))
            }
            _ => None,
        };
        // The illustration's own sheet where the title ships one; see `Stage::loading`, which
        // chooses the same way and for the same reason.
        let sheet = own_sheet
            .as_ref()
            .map(|(sheet, _)| sheet)
            .or(tip_sheet.as_ref())
            .or(assets.art.as_ref().map(|art| &art.sheet))
            .unwrap_or(sprites);
        let mut renderer = Renderer::new(
            &gpu.device,
            &gpu.queue,
            gpu.output.config.format,
            clip.and_then(loading::icon::format),
            font.clone(),
            sheet,
        )?;
        renderer.set_face_atlas(
            &gpu.device,
            &gpu.queue,
            title_font.cloned(),
            title_font.map(|_| "Title"),
        );
        screen.cover_race_load();
        if from_event {
            screen.unname_mode();
        }
        screen.set_safe_area(safe_area);
        screen.set_backdrop(backdrop, assets, sheet, draw);
        if let Some(track) = track {
            for note in &track.notes {
                log::warn!("{note}");
            }
            screen.apply_track(track, own_sheet.as_ref().map(|(_, rect)| *rect));
        }
        renderer.set_space(screen.space());
        let wave = oag_render::loading::Pipeline::new(
            &gpu.device,
            &gpu.queue,
            gpu.output.config.format,
            &assets.strip,
            1,
        );
        Ok(Self::Loading(Box::new(LoadingStage {
            eye: None,
            atlas: font.clone(),
            renderer,
            wave,
            screen,
            shell: None,
            media: None,
            race: Some(worker),
            from_event,
            build: None,
            built_race: None,
            music,
            trace,
            notice: Vec::new(),
            icon: clip
                .filter(|clip| loading::icon::format(clip).is_some())
                .map(|clip| {
                    let clip = clip.clone();
                    // Looped: the original's panel plays the clip over and over for
                    // as long as the load takes (two RPCS3 grabs 2 s apart are on
                    // different beats of it).
                    crate::clip::Player::spawn("loading screen mode icon", move || {
                        loading::icon::open(&clip)
                    })
                }),
        })))
    }

    /// `audio` is taken because this is the moment the intro's sound starts,
    /// and there are two ways here - straight off the boot, or out of the
    /// loading screen when its fade runs out. Passing the mixer in makes
    /// starting it part of *becoming* the front end rather than something each
    /// of those two has to remember, which is the difference between a missed
    /// call being a compile error and being a silent movie on one path only.
    pub(crate) fn frontend(
        gpu: &Gpu,
        mut loaded: boot::Boot,
        video_format: Option<VideoFormat>,
        trace: bool,
        audio: &mut oag_sound::Audio,
    ) -> Result<Self> {
        // Before the renderer is built rather than after, so the sound and the
        // first frame of picture start on the same tick: `Session::frame` draws
        // before it ticks, and a movie whose voice started a frame late would
        // be a frame late for the whole reel.
        let mut renderer = frontend_renderer(
            &gpu.device,
            &gpu.queue,
            gpu.output.config.format,
            video_format,
            &FrontendFaces {
                font: &loaded.font,
                sprites: &loaded.sprites,
                skin: loaded.menu_skin,
                menu_font: loaded.menu_font.as_ref(),
                label_face: loaded.label_face.as_ref(),
                title_font: loaded.title_font.as_ref(),
                buttons_font: loaded.buttons_font.as_ref(),
            },
        )?;
        // The sequence's rects are in its source's grid, and the renderer maps
        // rects onto the viewport - so it has to be told which grid, or a PS2
        // screen's widgets are drawn a third again too big. See
        // `oag_display::space::Space`.
        renderer.set_space(loaded.frontend.space());
        // And the face that renderer draws `Draw::Text` with is the one whose
        // ink the language picker's pointer bands are centred on - measured
        // here, beside the renderer, so the two cannot name different faces.
        loaded
            .frontend
            .set_row_ink(oag_ui::pointer::RowInk::measure(&loaded.font));
        // The store moves onto its own thread and the `Movie` around it is done
        // with: everything else it carried - the frame count, the rate, the
        // aspect - was read into the sequence and the renderer before this.
        // `repeat: false`, because the intro ends rather than starting again.
        let spawn = |movie: Option<movie::Movie>| {
            movie.and_then(|movie| {
                let (width, height) = (movie.width, movie.height);
                movie
                    .frames
                    .map(|frames| movie::Feed::spawn(frames, false, width, height))
            })
        };
        // **Every movie is keyed to the screen that plays it**, and installed on
        // the tick that screen is entered - including the first, whose screen is
        // the boot step on Pulse but *not* on Pure, where the reel plays two steps
        // in. Starting it at load would sound the reel under Pure's language
        // picker, which `--pick-language` makes plainly audible.
        //
        // Spawned now rather than lazily, because the `Movie` and the frames
        // inside it only exist here, on `loaded`.
        let states = loaded.frontend.movie_states();
        let mut pending: Vec<PendingMovie> = Vec::new();
        for (at, sound, film) in [
            (0usize, loaded.movie_sound.take(), loaded.movie),
            (
                1,
                loaded.after_language_movie_sound.take(),
                loaded.after_language_movie,
            ),
        ] {
            if let Some(state) = states.get(at).copied() {
                pending.push(PendingMovie {
                    state,
                    feed: spawn(film),
                    sound,
                });
            }
        }
        loaded
            .frontend
            .set_option_defaults(crate::settings::option_defaults());
        let mut stage = FrontendStage {
            renderer,
            frontend: loaded.frontend,
            unlock_movie: None,
            feed: None,
            pending,
            shown: false,
            backdrop_shown: false,
            held_backdrop: None,
            backdrop_in_planes: false,
            trace,
            team_hull: None,
            eye: None,
            backdrop_depth: None,
        };
        // The boot screen gets no `Enter` event - it is where the machine starts -
        // so its own movie, if it has one, is installed here.
        if let Some(state) = stage.frontend.machine().current().map(str::to_string) {
            stage.install_movie(&state, audio);
        }
        Ok(Self::Frontend(Box::new(stage)))
    }

    /// `size` is the **framebuffer's**, not the window's: the scene's depth
    /// attachment has to match the colour one it will be drawn with, and that is
    /// the offscreen target rather than the surface. Getting it from the window
    /// is right only at a render scale of 100 % on an unshaped aspect, which is
    /// exactly the case that would let it ship looking correct.
    ///
    /// Never inlined: the `RaceStage` it builds (about 350 KiB) and its
    /// temporaries sit on the stack before they are boxed, and inlined they
    /// would sit in `App::open_with`'s frame on every leg, the browser's front
    /// end included, which never takes this one (`docs/tools/web.md`, "The
    /// page's stack").
    #[inline(never)]
    pub(crate) fn race(
        gpu: &Gpu,
        loaded: Box<race::Loaded>,
        args: RaceStageArgs<'_>,
    ) -> Result<Self> {
        // The scene's shaders are compiled below this call, and `naga`'s parser recurses deeply
        // enough that the 2 MiB `android_main` thread overflowed under the frames already
        // above it (`docs/tools/android.md`, "The stack"). Every `--race` builds on a stack
        // sized for that, so no platform runs a path another one does not.
        let handles = gpu.handles();
        // Boxed all the way from `App::race`, so neither this frame, the closure nor the
        // copies of it the thread's start makes carry the 62 KB it points at.
        let build = || Self::build_race_stage(&handles, *loaded, args);
        #[cfg(not(target_arch = "wasm32"))]
        let built = oag_thread::on_big_stack("race-stage", build)
            .context("starting the race stage's thread")??;
        #[cfg(target_arch = "wasm32")]
        let built = build()?;
        Ok(Self::Race(built))
    }

    /// The scene-building half of [`Self::race`], split out so it can be run
    /// eagerly rather than only at the loading screen's hand-off.
    ///
    /// **This is the part that used to hide behind the fade.** Uploading
    /// meshes and building pipelines is itself a stall, and running it only
    /// once `LoadingStage::screen` had already reached zero opacity is what put
    /// a second, silent wait behind a screen that had already gone black. See
    /// [`Session::advance_race_build`], which calls this as soon as the
    /// circuit's own load lands, and [`LoadingStage::built_race`], which is
    /// where the result waits until the fade actually runs out.
    ///
    /// Returns the boxed [`RaceStage`] rather than a whole [`Stage`]: what is
    /// built ahead of time is the scene, not "being on screen", and
    /// [`LoadingStage::built_race`] holds exactly that distinction.
    pub(crate) fn build_race_stage(
        gpu: &impl GpuContext,
        loaded: race::Loaded,
        args: RaceStageArgs<'_>,
    ) -> Result<Box<RaceStage>> {
        let RaceStageArgs {
            size,
            anisotropy,
            settings,
            render_profile,
            scheme,
            autopilot,
            autopilot_pilot,
            autopilot_skill,
            track_entry,
        } = args;

        let race::Loaded {
            setup,
            view,
            modules,
            title,
            hud,
            track_panel,
            demo_overlay,
            track_model,
            behind_glass,
            liveries,
            collision_model,
            sky_model,
            pad_model,
            weapon_pad_model,
            billboards,
            rocket_model,
            mine_model,
            bomb_model,
            cannon_model,
            plasma_blast_models,
            bomb_blast_models,
            leach_ball_model,
            shield_cockpit,
            start_art,
            medal_models,
            fog_volumes,
            light,
            circuit_lighting,
            probes,
            authored_fog,
            hd_bloom,
            omega_tonemap,
            wo_composite,
            zone_grade,
            visibility,
            flare,
            leach_beam_texture,
            ribbon_textures,
            noise,
            trail_blend,
            trail_shape,
            cannon_quad_textures,
            clouds,
            shadows,
            campaign_2048_event,
            watched_event,
            track_stats,
            ghost_static,
            ripples,
            started,
            circuit,
            early_pipelines,
            ..
        } = loaded;
        // Read before `setup` moves into `race::Race::start` below - `mode`
        // is `Copy` and would survive that move, but `class` would not.
        //
        // A run that named no circuit files under the one `race::load` resolved
        // (`Loaded::circuit`): the title's default, or the first circuit the
        // source ships when the default is not in it. A foreign track is its own
        // circuit: filed under the disc's default it would take that circuit's
        // best lap and ghost.
        let foreign_key = setup.foreign.as_ref().map(|id| format!("foreign:{id}"));
        oag_assets::load_trace::phase("records and targets");
        let result_key = oag_records::Key::raced(
            title.name,
            foreign_key.as_deref().or(track_entry),
            &circuit,
            setup.mode.name(),
            &setup.class,
        );
        // What the HUD's `RECORD` readout chases, read once here so the
        // standing best cannot move mid-race: the row this race will save to,
        // as it stood when the race started.
        let store = crate::records::load();
        let standing = store.get(&result_key);
        let mut record_target = oag_hud::RecordTarget::new(
            setup.mode,
            &setup.class,
            track_stats.as_ref(),
            standing.and_then(|record| record.best_total_ticks),
            standing.and_then(|record| record.best_lap_ticks),
        );
        crate::hud_views::dress_record_target(
            &mut record_target,
            &settings.player,
            hud.art.total_counts_up,
        );
        crate::hud_views::arm_event_target(
            &mut record_target,
            setup.mode,
            campaign_2048_event.as_ref(),
            campaign_2048_event
                .as_ref()
                .and_then(|event| store.campaign_medal(title.name, &event.name)),
        );
        oag_assets::load_trace::phase("scene arguments");
        let mut scene = Box::new(race::Scene::new(
            gpu.device(),
            gpu.queue(),
            oag_raceplay::SceneBuild {
                track_model,
                liveries: &liveries,
                collision_model,
                sky_model,
                pad_model,
                weapon_pad_model,
                billboards,
                weapons_on: setup.weapons_on(),
                rocket_model,
                mine_model,
                bomb_model,
                cannon_model,
                plasma_blast_models,
                bomb_blast_models,
                leach_ball_model,
                shield_cockpit,
                flare,
                leach_beam_texture,
                ribbon_textures,
                noise,
                trail_blend,
                trail_shape,
                cannon: cannon_quad_textures,
                cloud_layer: clouds,
                format: gpu.format(),
                size,
                anisotropy,
                visibility,
                msaa: render_profile.msaa,
                scenery_sort: render_profile.scenery_sort,
                fog_volumes,
                light,
                circuit_lighting,
                probes,
                authored_fog,
                hd_bloom,
                omega_tonemap,
                wo_composite,
                zone_grade,
                shadows,
                behind_glass,
                disc_lod_bias: title.looks.every_texture_lod_levels(),
                spot_lamps: title.looks.spot_lamps.applies_everywhere(),
                early: early_pipelines,
            },
        )?);
        oag_assets::load_trace::phase("scene attachments");
        scene.attach_ripples(ripples);
        scene.attach_mist(
            gpu.device(),
            gpu.queue(),
            gpu.format(),
            view.scenery_fx
                .weather
                .as_ref()
                .and_then(|weather| weather.mist_texture.as_ref()),
        );
        scene.attach_bloom_order(view.scenery_fx.bloom_under_hud);
        scene.attach_lens_flare(
            gpu.device(),
            gpu.queue(),
            gpu.format(),
            view.scenery_fx.lens_flare.as_deref(),
            view.scenery_fx.sun_flare.as_deref(),
        );
        scene.attach_big_screen(
            gpu.device(),
            gpu.queue(),
            view.scenery_fx.big_screen.as_deref(),
        );
        let wakes = view.wakes.contains(&true);
        let build = oag_raceplay::Build {
            device: gpu.device(),
            queue: gpu.queue(),
            format: gpu.format(),
        };
        scene.attach_falls(build, view.scenery_fx.falls.as_deref());
        scene.attach_wakes(build, wakes);
        let bursts = !view.scenery_fx.bursts.effects.is_empty();
        scene.attach_bursts(build, bursts);
        scene.attach_mod_shaders(
            gpu.device(),
            gpu.queue(),
            view.handles.shaders().list(),
            view.handles.shaders().surfaces(),
        );
        // Time Trial and Speed Lap race a ghost - see `crate::ghosts`.
        scene.prepare_ghost(
            gpu.device(),
            gpu.queue(),
            gpu.format(),
            setup.mode,
            &liveries,
            ghost_static.as_ref(),
        );
        // Each overlay is built in a function of its own, so the copies a `?`, a
        // `.context()` and a `.map()` make of it in a debug build live in a frame
        // that is gone before the next one is built, and this one holds a pointer.
        let overlay = hud_overlay(gpu, &hud, settings)?;
        let scoreboard = scoreboard_overlay(gpu, &hud)?;
        let countdown = countdown_overlay(gpu, start_art, hud.art.start_countdown)?;
        let medals = (!medal_models.is_empty()).then(|| {
            Box::new(crate::hud_medal::Medals::new(
                gpu.device(),
                gpu.queue(),
                gpu.format(),
                medal_models,
            ))
        });
        let track_panel = track_panel_overlay(gpu, track_panel)?;
        let demo_overlay = demo_screen_overlay(gpu, demo_overlay)?;
        oag_assets::load_trace::phase("race start (simulation)");
        // Read before `Race::start` takes `setup` - `--autopilot-skill`'s
        // fallback when the flag was not given.
        let difficulty = setup.difficulty;
        let (mode, seed) = (setup.mode, setup.seed);
        // Photo mode's rewind starts a second race from this when it is first used.
        let keeper_setup =
            crate::photo::WRITES.then(|| (setup.clone(), view.clone(), modules.clone()));
        let spare = (!crate::photo::WRITES)
            .then(|| Box::new((setup.clone(), view.clone(), modules.clone())));
        // Started on the web's load worker already, from a copy of the same
        // setup (`race::Loaded::started`).
        let mut race = match started {
            Some(race) => race,
            None => Box::new(race::Race::start(setup, view, modules)),
        };
        race.watch_laps(&hud, standing.and_then(|record| record.best_lap_ticks));
        // The race knows which of a title's two kinds of ring it raises.
        scene.attach_shockwaves(gpu.device(), race.raises_shockwaves());
        let team = liveries.first().map_or("", |l| l.team.as_str());
        oag_assets::load_trace::phase("replay arming");
        let replay_header = crate::app::race_stage::drawn_half::arm(
            &mut race,
            &crate::app::race_stage::drawn_half::Arm {
                settings,
                title,
                scheme,
                difficulty,
                autopilot,
                autopilot_pilot,
                autopilot_skill,
                campaign_2048_event: campaign_2048_event.as_ref(),
                result_key: &result_key,
                mode,
                seed,
                team,
            },
        );
        let laps = race::LapArt::of(&hud);
        let team = team.to_string();
        let keeper = keeper_setup.map(|(setup, view, modules)| {
            Box::new(race::timeline::Keeper::new(setup, view, modules, &race))
        });
        let kept = Box::new(crate::app::race_stage::drawn_half::KeptLoad {
            laps,
            track_stats,
            team,
            spare,
        });
        crate::texture_cache::report_load();
        Ok(Box::new(RaceStage {
            stereo: Default::default(),
            scene: Some(scene),
            race,
            keeper,
            hud: overlay,
            scoreboard: Some(scoreboard),
            countdown,
            medals,
            resume_art: None,
            count_go: String::new(),
            count_shown: None,
            track_panel,
            demo_overlay,
            circuit: circuit.clone(),
            result_key,
            record_target,
            personal_best: None,
            score_record: None,
            result_saved: false,
            // Moved in by the caller once this stage is handed off (`Session::run`); this
            // function has no `Session` to read it from.
            run: crate::app::run_context::RunContext::default(),
            title,
            // Not known until the leg itself finishes - see
            // `RaceStage::tournament_final_rank`'s own doc.
            tournament_final_rank: None,
            shared_frame_work: false,
            // Known here, unlike `run` above: `load_event` already
            // resolved it onto `Loaded` itself, since it has the parsed
            // `SP.xml` `Document` in hand at exactly that point - see
            // `race::Loaded::campaign_2048_event`'s own doc.
            campaign_2048_event,
            watched_event,
            xp_banked: None,
            // Built lazily once the race finishes - see
            // `crate::app::session::endrace` and `RaceStage::endrace`'s own
            // doc. Never known here for the same reason `run`
            // isn't: this function has no `Session` to read a `Shell` from.
            endrace: None,
            // Nothing has been tried yet, so nothing has failed yet - see
            // `RaceStage::endrace_unavailable`.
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
            kept: Some(kept),
            rewatched: false,
            second_screen: Default::default(),
        }))
    }
}

fn hud_overlay(
    gpu: &impl GpuContext,
    hud: &oag_hud::Assets,
    settings: &settings::Settings,
) -> Result<Option<Box<crate::hud_overlay::Overlay>>> {
    // Against the **surface** format, like every other renderer here, because
    // the HUD is composited into the offscreen target which shares it.
    Ok(crate::hud_overlay::Overlay::new(
        gpu.device(),
        gpu.queue(),
        gpu.format(),
        hud,
        settings.graphics.hud_scale,
    )
    .context("building the HUD overlay")?
    .map(|mut overlay| {
        overlay.set_dynamic_hud(
            settings.display.dynamic_hud,
            settings.graphics.camera_view == oag_display::display::CameraView::Internal,
        );
        Box::new(overlay.with_rows(settings.graphics.hud_rows()))
    }))
}

/// The results table, built from the same assets and drawn into the same
/// target - see `crate::scoreboard`. Built with the race rather than when it
/// ends: a load is the one moment a stage may stall, and doing it at the finish
/// would drop frames on the lap the player is most likely to be watching.
fn scoreboard_overlay(
    gpu: &impl GpuContext,
    hud: &oag_hud::Assets,
) -> Result<Box<crate::scoreboard::Overlay>> {
    Ok(Box::new(
        crate::scoreboard::Overlay::new(gpu.device(), gpu.queue(), gpu.format(), hud)
            .context("building the scoreboard overlay")?,
    ))
}

/// The start countdown's models, when the title shows one - see
/// `crate::hud_countdown`.
fn countdown_overlay(
    gpu: &impl GpuContext,
    art: race::StartArt,
    countdown: Option<oag_title::hud::StartCountdown>,
) -> Result<Option<Box<crate::hud_countdown::StartModels>>> {
    let Some(countdown) = countdown else {
        return Ok(None);
    };
    let pass = countdown.pass();
    crate::hud_countdown::StartModels::new((gpu.device(), gpu.queue(), gpu.format()), art, pass)
        .map(|models| Some(Box::new(models)))
        .context("building the countdown overlay")
}

/// The track-description panel the original lays over the flyby.
fn track_panel_overlay(
    gpu: &impl GpuContext,
    assets: Option<race::track_panel::Assets>,
) -> Result<Option<Box<crate::track_panel::Overlay>>> {
    assets
        .map(|assets| {
            crate::track_panel::Overlay::new(gpu.device(), gpu.queue(), gpu.format(), assets)
                .map(Box::new)
        })
        .transpose()
        .context("building the track-description panel")
}

/// The attract demo's screen.
fn demo_screen_overlay(
    gpu: &impl GpuContext,
    assets: Option<race::demo_overlay::Assets>,
) -> Result<Option<Box<crate::demo_overlay::Overlay>>> {
    assets
        .map(|assets| {
            crate::demo_overlay::Overlay::new(gpu.device(), gpu.queue(), gpu.format(), &assets)
                .map(Box::new)
        })
        .transpose()
        .context("building the demo screen")
}

/// What the boot sequence's renderer is built from: [`boot::Boot`]'s font, sprites, menu skin and
/// the two optional faces.
pub(crate) struct FrontendFaces<'a> {
    pub(crate) font: &'a oag_ui::font::Atlas,
    pub(crate) sprites: &'a oag_hud::sprite::Sheet,
    pub(crate) skin: &'static oag_title::MenuSkin,
    pub(crate) menu_font: Option<&'a oag_ui::font::Atlas>,
    pub(crate) label_face: Option<&'a oag_ui_screens::shell::fonts::LabelFace>,
    pub(crate) title_font: Option<&'a oag_ui::font::Atlas>,
    pub(crate) buttons_font: Option<&'a oag_ui::font::Atlas>,
}

/// The renderer of the boot sequence, with both glyph slots the title's front end draws with
/// (`boot::fonts::install_faces`, the call `--screen`, the menus and a language switch make too),
/// so the live title screen draws the faces and pens a capture of it does.
pub(crate) fn frontend_renderer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    video_format: Option<VideoFormat>,
    faces: &FrontendFaces<'_>,
) -> Result<Renderer> {
    let mut renderer = Renderer::new(
        device,
        queue,
        format,
        video_format,
        faces.font.clone(),
        faces.sprites,
    )?;
    boot::fonts::install_faces(
        &mut renderer,
        device,
        queue,
        faces.skin,
        faces.font,
        faces.title_font.cloned(),
        faces.buttons_font.cloned(),
    );
    boot::fonts::install_boot_face(
        &mut renderer,
        device,
        queue,
        faces.skin,
        faces.menu_font,
        faces.label_face,
    );
    Ok(renderer)
}

mod held;
#[cfg(test)]
mod tests;

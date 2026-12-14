//! Runs the boot sequence headless and writes one frame to a PNG.
//!
//! It works over SSH and in CI and goes through **the same** renderer the window does, so what it
//! captures is what the window draws. A separate capture path would prove nothing.

use anyhow::{Context, Result};
use log::debug;
use oag_mesh::mesh_render::Anisotropy;

use crate::boot::Boot;
use crate::input::Input;
use crate::render::{Renderer, VideoFormat};
use oag_raceplay as race;
use oag_ui_screens::campaign::footer::Prompts;
mod campaign_page;
mod card;
mod disc_screen_page;
mod endrace_page;
mod endrace_touch_page;
mod join_page;
mod loading;
mod menu_page;
mod offscreen;
mod presented;
mod preview_pass;
mod pure_chain_page;
mod pure_unlocks_page;
mod seat_assign_page;
mod video;
mod window_layout_page;
use campaign_page::{campaign_kind, campaign_page};
use endrace_page::endrace_kind;
pub use loading::{LoadingOptions, draw_wave, loading};
use menu_page::{is_split_ship, menu_page, picker_kind, picker_page, picker_stills};
use offscreen::{offscreen, touch_preview};
pub use offscreen::{read_back, write_png, write_png_with};
use preview_pass::{PreviewRequest, SceneCraft, draw_preview, open_for_previews};

/// What to capture.
#[derive(Debug, Clone)]
pub struct Options {
    /// Where to write the PNG.
    pub path: std::path::PathBuf,
    /// Capture the frame the way a window presents it: scale, upscaler, grade, bars.
    ///
    /// On the race hand-off, the whole path. On the front end there is no 3D
    /// scene, so no render scale and no upscaler - since
    /// [ADR-0038](../../../docs/architecture/adr/0038-a-stage-with-no-scene-draws-at-presentation-resolution.md)
    /// that is correct rather than a gap - and what this puts in the way is
    /// what a windowed front-end frame gets from `Framebuffer::composite`:
    /// the grade and the screen filter. See `capture::presented`.
    pub presented: bool,
    /// Run until this state is current, then capture.
    pub until: Option<String>,
    /// Run at least this many ticks first.
    ///
    /// A run that reaches `Launch Game` with a race to hand off to spends what is
    /// left of them on the race instead.
    pub ticks: u32,
    /// Pins the animation clock, in seconds, instead of deriving it from the
    /// tick. `None` derives it. See `Cli::anim_seconds`.
    pub anim_seconds: Option<f32>,
    /// Plays this static path of the Fury menu backdrop instead of the
    /// picker's roll, with [`Self::anim_seconds`] as the time into it - the
    /// pair that lines a `--menu-page` capture up with an RPCS3 frame whose
    /// path and clock were read. See `FuryArgs::fury_path`.
    pub fury_path: Option<usize>,
    /// The Fury menu backdrop's screen tint, stated for all three channels
    /// instead of read off the skin's row. See `FuryArgs::fury_tint`.
    pub fury_tint: Option<f32>,
    /// The adapted luma the Fury front end is exposed at, stated instead of the
    /// craft's constant and the chain's own average. See `FuryArgs::fury_adapted_luma`.
    pub fury_adapted_luma: Option<f32>,
    /// Offset the camera by a sub-pixel each frame, on the race this hands off
    /// to. `--camera-jitter`; see `crate::race_capture::CaptureOptions::camera_jitter`.
    ///
    /// Carried rather than dropped because `--screenshot` reaching a race
    /// through `Launch Game` is one of the two ways a capture gets a race at
    /// all, and a flag honoured on one route and silently ignored on the other
    /// is how a comparison ends up differing by something nobody named. It
    /// reaches nothing on the front end itself: no stage there draws a 3D
    /// scene, per ADR-0038.
    pub camera_jitter: bool,
    /// Buttons held on every tick.
    pub held: u32,
    /// Buttons pressed and released on alternating ticks.
    ///
    /// A held button only produces one rising edge, so reaching a state that
    /// needs two presses - skip the intro, then pick a language - needs the
    /// button to be let go of in between.
    pub pressed: u32,
    /// `--press-until-reached`: `pressed` stops once the `--until` state is current.
    pub press_until_reached: bool,
    /// `--map-presses`: one entry per press, as a button mask.
    pub map_presses: Vec<u32>,
    /// Which control scheme the race this hands off to is driven with.
    pub scheme: oag_gameplay::ControlScheme,
    /// Print exits as well as entries.
    pub trace: bool,
    /// The race `Launch Game` hands off to, if this capture should follow it there.
    ///
    /// `None` captures the front end and nothing else, which is what a run that
    /// never reaches `Launch Game` does anyway.
    pub race: Option<race::Options>,
    /// `--event`: the 2048 campaign event a `--menu-page endrace-summary` races for its result.
    pub event: Option<String>,
    /// With that handoff, print a telemetry line every this many ticks.
    pub log_every: u32,
    /// `--give`: keep the player's pickup slot topped up. See
    /// `crate::race_capture::CaptureOptions::give`.
    pub give: Option<oag_tables::weapons::Weapon>,
    /// `--autopilot`: fly the race this hands off to with an opponent's
    /// driver. See `crate::race_capture::CaptureOptions::autopilot`.
    pub autopilot: bool,
    /// `--pilot-assist on`. See `crate::race_capture::CaptureOptions::pilot_assist`.
    pub pilot_assist: oag_physics::pilot_assist::Level,
    /// `--autopilot-pilot`. See `crate::race_capture::CaptureOptions::autopilot_pilot`.
    pub autopilot_pilot: Option<oag_ai::Pilot>,
    /// `--autopilot-skill`. See `crate::race_capture::CaptureOptions::autopilot_skill`.
    pub autopilot_skill: Option<oag_ai::Difficulty>,
    /// `--ai`. See [`crate::ai_choice`].
    pub ai_choice: crate::ai_choice::AiChoice,
    /// Image size.
    pub size: (u32, u32),
    /// Render one named screen straight out of the XML and stop.
    ///
    /// A debugging view, not a step of the sequence: it does not run the state
    /// machine, take input or advance the movie. It exists so a screen the boot
    /// order does not reach yet - most of them - can still be looked at. See
    /// [`oag_ui::frontend::Frontend::draw_screen`].
    pub screen: Option<String>,
    /// With [`Options::screen`], seconds since it appeared - `None` draws it
    /// settled. `Title Screen`'s own `<Animation><Key>` wipe and `Show
    /// Logo`'s `pulse="true"` throb both need a clock to show anything but
    /// their own settled end state; see
    /// [`oag_ui::frontend::Frontend::draw_screen_at`].
    pub screen_seconds: Option<f32>,
    /// Anisotropic filtering level, only relevant if the handoff to
    /// [`Options::race`] happens.
    pub anisotropy: Anisotropy,
    /// Draw one page of **our own** menus instead of the sequence.
    ///
    /// The same kind of debugging view [`Options::screen`] is, for the other
    /// tree: a page id from `assets/ui/menu.toml`. It exists so a menu can be
    /// looked at without launching the game and walking to it, which is what
    /// iterating on a layout otherwise costs. Takes no input and runs no state
    /// machine.
    pub menu_page: Option<String>,
    /// How far into arriving that page is, `0..=1`. `None` draws it settled.
    ///
    /// See the CLI flag's own docs for why a still needs this at all.
    pub menu_anim_phase: Option<f32>,
    /// With `--menu-page track-select`/`ship-select`, seconds since the
    /// screen opened - `None` draws it settled. See the CLI flag's own docs;
    /// `--menu-anim-phase`'s equivalent for the race box's own two screens,
    /// which are not `assets/ui/menu.toml` pages and so do not reach it.
    pub menu_picker_seconds: Option<f32>,
    /// With `--menu-page ship-select`, `track-select` or `cell-select`, seconds since a selection
    /// step - see the CLI flag's own docs. `None` draws no step.
    pub menu_picker_step_seconds: Option<f32>,
    /// With `--menu-page` on HD/Fury or Omega's selection and campaign screens, seconds since the
    /// page became current, which its `vwipe` images count their `delay` from - see the CLI flag's
    /// own docs. `None` draws every wipe finished.
    pub menu_entry_seconds: Option<f32>,
    /// With `--menu-page track-select`/`ship-select`, the previewed model's
    /// own animation time; with `grid-select`/`cell-select`, the flyer card's -
    /// see the CLI flag's own docs. `None` takes `menu_picker_seconds` on the
    /// former and [`crate::flyer::SETTLED_SECONDS`] on the latter.
    pub menu_model_seconds: Option<f32>,
    /// With `--menu-page`, the frame of the page's movie to draw, wrapped to the
    /// movie's length: the menu backdrop's, or on HD's Track Select the selected
    /// circuit's fly-by clip - see the CLI flag's own docs. `None` draws frame zero.
    pub menu_movie_frame: Option<usize>,
    /// With `--menu-page`, the one footer-ticker message to draw, `ITEM@X` - see the CLI flag's
    /// own docs.
    pub menu_ticker: Option<String>,
    /// With `--menu-page grid-select`/`cell-select`/`track-select`, the seconds the card title or the name panel's glow ladder has run -
    /// see the CLI flag's own docs. `None` follows `menu_picker_seconds`.
    pub menu_title_seconds: Option<f32>,
    /// With `--menu-page ship-select`/`track-select`, where the hex ring's pulse stands - see the
    /// CLI flag's own docs. `None` follows `menu_picker_seconds`.
    pub menu_ring_seconds: Option<f32>,
    /// With `--menu-page`, where the focused row's colour pulse stands - see the CLI flag's own docs.
    pub menu_focus_level: Option<f32>,
    /// Which modal prompt to draw over that page: `rename`, `rename-note`,
    /// `delete` or `delete-built-in`.
    ///
    /// The same argument [`Self::menu_anim_phase`] makes, one step stronger. A
    /// prompt exists because a row was *activated*, and this path runs no
    /// state machine and calls no `Menu::update` - so the on-screen keyboard
    /// can never appear here on its own, and without this its layout is
    /// reviewable only by playing the game on a machine with a display.
    pub menu_prompt: Option<String>,
    /// The persisted settings, so `--menu-page` draws the rows a player would
    /// see rather than each list's first entry.
    pub settings: crate::settings::Settings,
    /// Which Pulse releases this machine has, so the MUSIC SOURCE row draws
    /// the same way it would in a live menu: with three values on a machine
    /// that has both discs, and empty on one that does not.
    pub music_discs: oag_sound::MusicDiscs,
}

/// How many ticks the runner will take before giving up on `until`.
///
/// The boot movie is forty seconds, and the `--reel` leg is eight plus three
/// two-second holds, so a minute of simulated time covers either and is still
/// bounded. **That arithmetic only holds under the tick clock.** On a machine
/// with a real audio device, an `--until` capture with nothing skipping the
/// movie is audio-clocked per ADR-0019 (see
/// `oag_sound::Audio::movie_playhead`): the headless loop runs far faster
/// than real time, so the movie's real-time position barely advances inside
/// this many ticks and the run never leaves `LogoFMV`. Confirmed directly -
/// the same capture that fails here reaches `Language Selection` in 2,403
/// ticks with `--no-audio`, matching this arithmetic. Pass `--no-audio` (or
/// run somewhere with no device, which is what CI does) for a capture whose
/// `--until` target is only reached by letting a movie play out; one that
/// also holds or presses a skip button reaches its target long before the
/// movie's own clock matters. Raising this ceiling would not fix an
/// audio-clocked run - it would only make every capture slower.
const MAX_TICKS: u32 = 60 * 60;

/// Runs the sequence and writes one frame.
///
/// `audio` is stepped once per simulation tick, in the same loop the front end
/// is stepped in. It is threaded through rather than made here because the
/// handoff to [`crate::race_capture::capture`] continues into the *same* buffer: a
/// `--dump-audio` run that reaches `Launch Game` would otherwise lose whichever
/// leg made its own. The caller writes the file once, after both.
pub fn run(
    loaded: Boot,
    video_format: Option<VideoFormat>,
    options: &Options,
    audio: &mut oag_sound::Audio,
) -> Result<()> {
    let Boot {
        title,
        platform,
        languages,
        strings,
        tracks,
        teams,
        race_setup,
        mut frontend,
        movie,
        movie_sound,
        after_language_movie,
        after_language_movie_sound,
        backdrop,
        font,
        // `mut`: the track-select still extends it with the circuit's own
        // cards before the renderer is built from it, below.
        mut sprites,
        menu_skin,
        // Renamed on the way in: `frame` is taken in this function by the
        // *movie* frame a backdrop is showing, and two things called `frame` in
        // one scope is how the wrong one gets passed.
        frame: menu_frame,
        nav_legend,
        mut ticker,
        fury_backdrop,
        track_select,
        ship_select,
        ship_select_split,
        circuit_names,
        menu_font,
        title_font,
        buttons_font,
        face_scales,
        label_face,
        ..
    } = loaded;
    let pinned_ticker = options
        .menu_ticker
        .as_deref()
        .map(parse_ticker_pin)
        .transpose()?;
    if let (Some(pin), Some(ticker)) = (&pinned_ticker, ticker.as_mut()) {
        ticker.pin = Some(pin.clone());
    }
    let nav_legend = nav_legend
        .map(|legend| legend.with_tag(options.settings.player.footer_tag(&loaded.title.profile)));

    // Checked before anything is printed or stepped: a name that matches
    // nothing would otherwise draw the backdrop and nothing else, which looks
    // exactly like a screen that is empty. The list of what does exist is short
    // enough to just print.
    if let Some(name) = &options.screen
        && !frontend
            .screens()
            .screens
            .iter()
            .any(|s| s.name == *name || s.path == *name)
    {
        anyhow::bail!(
            "no screen named {name:?}; this XML has {}",
            frontend
                .screens()
                .screens
                .iter()
                .map(|s| format!("{:?}", s.path))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    let dt = 1.0 / 60.0;
    let mut input = Input::new();
    let mut ticks = 0u32;

    // Each movie's sound keyed to the screen that plays it, the same way
    // `App::tick` installs them - kept in step with that loop deliberately, since
    // a movie sounding on one path and not the other is the divergence
    // `movie_playhead`'s own doc comment warns about.
    //
    // The boot screen gets no `Enter` event, being where the machine starts, so
    // its own movie's sound (if it has one) starts here. On Pulse that is the
    // intro; on Pure the boot screen is the picker and plays nothing.
    let movie_states = frontend.movie_states();
    let mut pending_sound: Vec<(&'static str, Option<oag_music::at3::Pcm>)> = Vec::new();
    for (at, sound) in [(0usize, movie_sound), (1, after_language_movie_sound)] {
        if let Some(state) = movie_states.get(at).copied() {
            pending_sound.push((state, sound));
        }
    }
    if let Some(current) = frontend.machine().current().map(str::to_string)
        && let Some(at) = pending_sound
            .iter()
            .position(|(state, _)| *state == current)
    {
        let (state, sound) = pending_sound.remove(at);
        audio.start_boot_movie(state, sound);
    }

    // Those two draw one thing and step nothing, so no movie ever ends to hand
    // the music its cue the way the loop below does. A `--dump-audio` run of
    // either would otherwise be silence.
    if options.screen.is_some() || options.menu_page.is_some() {
        audio.start_music(
            &options.music_discs,
            options.settings.music_source(Some(title)),
            &oag_source::cache::default_audio_cache_dir(),
        );
    }

    // `--screen` and `--menu-page` both draw one thing and nothing else, so the
    // sequence is not run at all: stepping it would only move the state machine
    // somewhere the capture then ignores.
    let mut card = card::CardTarget::parse(options.until.as_deref(), &options.map_presses);
    while options.screen.is_none() && options.menu_page.is_none() {
        // `Launch Game` ends the front end's leg whatever `until` and `ticks` say,
        // so the ticks they asked for are spent on the race rather than on a state
        // that draws only the held backdrop.
        if options.race.is_some() && frontend.is_finished() {
            break;
        }

        let reached = match &card {
            Some(card) => card.reached(&frontend),
            None => options
                .until
                .as_deref()
                .is_some_and(|name| frontend.machine().is(name)),
        };
        if reached && ticks >= options.ticks {
            break;
        }
        if options.until.is_none() && ticks >= options.ticks {
            break;
        }
        if ticks >= MAX_TICKS {
            if let Some(name) = &options.until {
                anyhow::bail!(
                    "never reached {name:?} in {MAX_TICKS} ticks; got as far as {:?}",
                    frontend.machine().current().unwrap_or("nothing")
                );
            }
            break;
        }

        let pressed = match card.as_mut() {
            Some(card) => card.step(&mut frontend, options.pressed)?,
            None if options.press_until_reached && reached => 0,
            None => options.pressed,
        };
        let pulse = if ticks.is_multiple_of(2) { pressed } else { 0 };
        input.begin_frame(options.held | pulse);
        // The playhead is read **before** the mixer is advanced, so it is where
        // the sound had got to at the end of the previous tick - the last
        // moment it is a measurement rather than a prediction. See
        // `movie::Player::follow`.
        frontend.set_music_levels(audio.music_levels());
        let events = frontend.update(dt, &mut input, audio.movie_playhead());
        // Every entered screen offered its own movie's track, the same handover
        // `App::tick` does.
        for event in &events {
            if let oag_ui::state_machine::Event::Enter(name) = event
                && let Some(at) = pending_sound.iter().position(|(state, _)| state == name)
            {
                let (state, sound) = pending_sound.remove(at);
                audio.start_boot_movie(state, sound);
            }
        }
        // In the tick loop, next to the state machine it belongs to. See
        // [`oag_sound`] for why nothing here is per frame.
        audio.tick();
        // The movie's sound outlives neither leg: see
        // `Frontend::is_playing_movie` for why the state is what is asked
        // rather than the player.
        if !frontend.is_playing_movie() {
            audio.stop_movie();
        }
        // The menu music's cue is **no movies left**, kept in step with
        // `App::tick`'s own: "not in a movie" is true before a picker-first
        // title's reel has played at all, and starting the loop there puts it
        // under the reel.
        if !frontend.is_playing_movie() && pending_sound.is_empty() {
            audio.start_music(
                &options.music_discs,
                options.settings.music_source(Some(title)),
                &oag_source::cache::default_audio_cache_dir(),
            );
        }
        crate::report(&events, options.trace);
        oag_raceplay::loader_log::lines(frontend.take_notes());
        ticks += 1;
    }

    match &options.screen {
        Some(name) => println!("drawing screen {name:?} from the XML, sequence not run"),
        None => println!(
            "after {ticks} tick(s), state {:?}",
            frontend.machine().current().unwrap_or("nothing")
        ),
    }

    let (width, height) = options.size;

    // The handoff, and the only place a capture leaves the front end. What it
    // writes is a race frame drawn through the same scene the window draws, for
    // the same reason the rest of this file goes through the front end's own
    // renderer.
    if frontend.is_finished()
        && let Some(race_options) = &options.race
    {
        // Wipeout 2048's own front end says where it was going - a campaign
        // event, or one of this build's two menu pages, which a capture has
        // no menus to open and so reports and races on the options given.
        // See `oag_ui::frontend::Launch`.
        let loaded = match frontend.launch() {
            Some(oag_ui::frontend::Launch::Event(name)) => {
                debug!("Launch 2048: campaign event {name:?}");
                race::load_event(race_options, name)?
            }
            Some(other) => {
                debug!(
                    "Launch 2048 asked for {other:?}, which is a menu page; a capture has no \
                     menus, so this races the options given"
                );
                race::load(race_options)?
            }
            None => race::load(race_options)?,
        };
        oag_raceplay::loader_log::lines(&loaded.report);
        // The same handoff `App::launch_race` makes: the menu voice this loop
        // started above stops, and the race playlist takes over - one music
        // rule for every way a race is reached, screenshot captures included.
        crate::sound::hold_race_song(audio, loaded.title);
        audio.start_race_music(
            &options.music_discs,
            options.settings.music_source(Some(loaded.title)),
            &oag_source::cache::default_audio_cache_dir(),
        );
        // The song lands on the tick the worker finishes, which a loop running faster than the
        // disc reads would otherwise spend on the whole capture: wait for it, as a dump already
        // does, so the music (and the now-playing marquee that follows it) is a function of the
        // tick count on every backend, `--no-audio` included.
        audio.settle_music();
        // The five render-profile settings, resolved against this title -
        // see `crate::settings::RenderProfile`. Read once rather than inline
        // below, since `anti_aliasing` is needed twice: once for the scene
        // pipeline and once for `Presentation`'s own resolve pass.
        let render_profile = options
            .settings
            .render_profiles
            .get(&crate::settings::profile_key(title, platform))
            .cloned()
            .unwrap_or_default();
        // Read-only, off whatever `<config dir>/oag/records.toml` already holds - see
        // `crate::race_capture::CaptureOptions::previous_best`'s own doc for why.
        let previous_best = crate::records::load()
            .get(&crate::records::Key::raced(
                loaded.title.name,
                race_options.track.as_deref(),
                &loaded.circuit,
                loaded.setup.mode.name(),
                &loaded.setup.class,
            ))
            .cloned();
        return crate::race_capture::capture(
            loaded,
            &crate::race_capture::CaptureOptions {
                shot: crate::shot_meta::Context::default(),
                gpu: None,
                aspect: options.settings.display.aspect,
                path: options.path.clone(),
                ticks: options.ticks.saturating_sub(ticks),
                held: options.held,
                pressed: options.pressed,
                input_script: None,
                autopilot: options.autopilot,
                demo: false,
                wallpaper: false,
                pilot_assist: options.pilot_assist,
                autopilot_pilot: options.autopilot_pilot,
                autopilot_skill: options.autopilot_skill,
                ai_choice: options.ai_choice,
                players: 1,
                window_layout: Vec::new(),
                cut: oag_render::viewport::Cut::Horizontal,
                force_shake: None,
                force_boost_kick: None,
                intro_ticks: 0,
                music_discs: options.music_discs.clone(),
                force_wreck: None,
                force_hit: None,
                force_detonator_score: None,
                force_wall_slide: None,
                force_leach_lock: None,
                leach_path: None,
                force_shot_at: None,
                force_bomb_trip: None,
                force_missile_hit: None,
                force_rocket_hit: None,
                force_rocket_hit_velocity: None,
                force_rocket_hit_at: Vec::new(),
                force_quake: None,
                remote_correction: None,
                net: None,
                no_weapon_lights: false,
                stage_seed: None,
                force_shield: Vec::new(),
                medals: Default::default(),
                scheme: options.scheme,
                size: (width, height),
                log_every: options.log_every,
                give: options.give,
                give_once: false,
                anisotropy: options.anisotropy,
                renderer: options.settings.graphics.renderer.clone(),
                fov: options.settings.graphics.fov,
                frustum_culling: options.settings.graphics.frustum_culling,
                pvs_culling: options.settings.graphics.pvs_culling,
                anim_seconds: options.anim_seconds,
                camera_jitter: options.camera_jitter,
                // The tick exactly, as every capture draws it.
                draw_alpha: 1.0,
                boost_fov_kick: options.settings.graphics.boost_fov_kick,
                camera_view: options.settings.graphics.camera_view,
                look_back: false,
                msaa: render_profile.msaa,
                motion_blur: render_profile.motion_blur,
                motion_blur_resolution: render_profile.motion_blur_resolution,
                bloom: render_profile.bloom,
                glow_offset: render_profile.glow_offset,
                hud_scale: options.settings.graphics.hud_scale,
                hud_safe_area: options.settings.graphics.hud_safe_area,
                dynamic_hud: options.settings.display.dynamic_hud,
                // The front-end capture path races nothing.
                ghost_visible: true,
                player_tags: false,
                player: crate::settings::Player::default(),
                shadows: render_profile.shadows,
                model_detail: render_profile.model_detail,
                texture_detail: render_profile.texture_detail,
                trail_order: render_profile.trail_order,
                scenery_sort: render_profile.scenery_sort,
                trail_length: render_profile.trail_length,
                weather: render_profile.weather,
                hull_shake: true,
                hud_text_rows_down: 0,
                // The front-end capture path never poses a ship: nothing to age a forced boost state against.
                pose_boost: None,
                pose_intensity: None,
                pose_speed: None,
                pose_hold: crate::race_capture::pose_hold::Hold::Off,
                pose_launch: None,
                pose_lean: None,
                pose_flaps: None,
                stow_grid_flaps: false,
                field_lean: Vec::new(),
                field_warmup: None,
                detonator_mines: None,
                detonator_mine_envelopes: None,
                detonator_mine_ages: None,
                detonator_mine_volumes: None,
                detonator_emp_charge: None,
                detonator_gauge_speed: None,
                pose_sparks: Vec::new(),
                presented: options.presented.then_some(crate::race_capture::Presented {
                    render_scale: render_profile.render_scale,
                    presentation: oag_present::upscale::Presentation {
                        reconstruction: render_profile.reconstruction,
                        sharpness: render_profile.upscale_sharpness.stops(),
                        brightness: options.settings.display.brightness,
                        gamma: options.settings.display.gamma,
                    },
                }),
                // No CLI flag on this path for either: see `app/headless.rs`.
                zone_feed: crate::race_capture::spectrum::ZoneFeed::Live,
                touch_demo: None,
                net_overlay: false,
                previous_best,
                // No flag for it on this path; see `app/headless.rs`.
                ghost: race::GhostCapture::default(),
                screen_filter:
                    crate::screen::Catalogue::load(crate::screen::Catalogue::directory())
                        .get(&render_profile.screen_filter)
                        .cloned(),
                screen_filter_strength: render_profile.screen_filter_strength,
            },
            audio,
        );
    }

    // **`--menu-page`'s picture comes off a different movie than the sequence's
    // does.** A menu page's `Draw::Video` is the disc's looping menu backdrop,
    // not the intro reel, so the movie the frame is read from and the plane
    // geometry the pipeline is built for both have to be the backdrop's. Getting
    // that wrong is not a compile error and not a crash: it reads a frame of the
    // intro into planes sized for the backdrop, and the flag quietly stops
    // showing what a player would see - which is exactly what this module exists
    // not to do.
    //
    // One frame and not a moving one, `--menu-movie-frame`'s or else the first: a
    // capture is one picture, and there is nothing here for a playhead to be
    // advanced by.
    // The grid the chosen list's rects are in - the source's, on all three
    // paths. `--menu-page` used to pin `Space::PSP` here on the grounds that
    // this project's menu layout is authored at 480x272; that is still where the
    // layout is *written*, but `menu::Skin` now scales it into the source's grid
    // so that the disc's own `FEGlobals` and its own faces are drawn at the
    // numbers the disc states. A capture that got this wrong would disagree with
    // the window, which is the divergence this module exists to prevent - so
    // this reads the same value `Session::open_menus` hands its renderer.
    let space = frontend.space();
    // The selection screens' preview mesh, owed after the draw list - see
    // `draw_preview`. `None` on every other page.
    let mut preview_request: Option<PreviewRequest> = None;
    let mut flyer_shot: Option<campaign_page::FlyerShot> = None;
    // HD's Track Select fly-by: the one frame the still shows, with its planes' shape.
    let mut fly_by_still: Option<(VideoFormat, crate::movie::VideoFrame)> = None;
    // The footer ticker's own clip, `(index in `list`, left, right)` in
    // screen space - set only by the ordinary `--menu-page` arm below
    // (`menu_page`'s own return), since it is the only page kind that reads
    // a ticker at all. `None` everywhere else, which `renderer.render`'s own
    // `clip` parameter already treats as "nothing to clip".
    let mut ticker_clip: Option<(usize, f32, f32)> = None;
    // The rows' skin, once for every screen this arm draws: the pitch comes off the
    // menu face's line height, the one thing a still must not guess.
    let mut skin = oag_ui::menu::Skin::new(
        menu_skin,
        space,
        menu_font.as_ref().unwrap_or(&font).line_height,
    );
    if let Some(level) = options.menu_focus_level {
        skin.pin_pulse_level(level);
    }
    let drawn_into =
        oag_display::display::viewport((width, height), options.settings.display.aspect);
    skin.set_reach(oag_ui::bands::Reach::new(space, drawn_into, &menu_frame));
    let mut still = None;
    let (mut movie, video_format, mut list, space) = match (&options.menu_page, &options.screen) {
        (Some(page), _) => {
            let showing = backdrop.as_ref().filter(|movie| movie.frames.is_some());
            let frame = showing.map(|movie| oag_ui::menu::Backdrop {
                rect: oag_display::space::pillarbox_in(space, movie.display_aspect),
                frame: movie.frames.as_ref().map_or(0, |frames| {
                    video::still_frame(options.menu_movie_frame, frames.len)
                }),
                // Position zero whatever the frame, there being no playhead here
                // to have got anywhere: a capture reads the frame straight out
                // of the `FrameStore` rather than off a `Feed`.
                position: 0,
            });
            let format = showing.and_then(VideoFormat::of);
            // The movie where there is one, else the style's backdrop for this
            // page - see `MenuBackdrop::still`.
            let frame = frame.map(oag_ui::menu::Picture::from).or_else(|| {
                fury_backdrop.as_deref()?.still(
                    page,
                    oag_display::display::viewport(
                        (width, height),
                        options.settings.display.aspect,
                    ),
                    options.anim_seconds,
                    options.fury_path,
                    options.fury_tint,
                )
            });
            // The race box's two selection screens are not pages of our
            // menu tree - they are the disc's own screens, opened over it -
            // so they are drawn by their own builder, off the same boot.
            if let Some(kind) = picker_kind(page) {
                // The team the live screen opens on and writes into `race.team`
                // (`Session::open_ship_picker_for`): a fresh profile's row on a title
                // that authors one.
                let mut settings = options.settings.clone();
                settings.race.team = settings.race.opening_team(title).to_string();
                // A stored mode the title does not offer previews the default mode, as the live
                // screen does (`Session::pending_race`).
                let offered = race_setup.modes(title);
                settings.race.mode =
                    crate::pending_race::PendingRace::stored_mode(&settings.race, |mode| {
                        offered.contains(&mode)
                    })
                    .name()
                    .to_string();
                let layout = match kind {
                    oag_ui_screens::picker::Kind::Track => track_select.as_ref(),
                    oag_ui_screens::picker::Kind::Ship => ship_select.as_ref(),
                }
                .with_context(|| format!("{} authors no {kind:?} selection screen", title.name))?;
                // The selected circuit's lap, off the disc - the number the
                // live screen's worker measures. One read; a capture with
                // no source to open keeps the dash.
                let mut archives = match options.race.as_ref().map(open_for_previews) {
                    Some(Ok(archives)) => Some(archives),
                    Some(Err(error)) => {
                        log::warn!("{error:#} - no distance measured, no slideshow");
                        None
                    }
                    None => None,
                };
                // The live screen's list: locked circuits are absent.
                let class =
                    crate::unlock::open_class(title, &crate::records::load(), &settings.race.class);
                let raced = crate::unlock::Raced {
                    mode: oag_race::Mode::from_name(&settings.race.mode).unwrap_or_default(),
                    class: &class,
                };
                let tracks = crate::unlock::offered_on(
                    kind,
                    archives.as_mut(),
                    title,
                    platform,
                    &tracks,
                    raced,
                );
                // Pure's gated teams are absent from Team Selection too.
                let teams = crate::unlock::teams_offered_on(
                    kind,
                    archives.as_mut(),
                    title,
                    &crate::records::load(),
                    &teams,
                );
                // The shared two-person page opens both halves on the first row, as a fresh
                // session's does (`picker::seat`), not on the settings' team.
                let split = ship_select_split.as_ref().filter(|_| is_split_ship(page));
                if split.is_some()
                    && let Some(first) = teams.first()
                {
                    settings.race.team.clone_from(&first.id);
                }
                // The live Track Select lands on its first entry when the stored circuit is not
                // listed, and writes it into the setting (`Session::open_track_picker`).
                if kind == oag_ui_screens::picker::Kind::Track
                    && !tracks.iter().any(|track| track.id == settings.race.track)
                    && let Some(first) = tracks.first()
                {
                    settings.race.track.clone_from(&first.id);
                }
                let selected = tracks.iter().find(|track| track.id == settings.race.track);
                let distance = match (kind, archives.as_mut(), selected) {
                    (oag_ui_screens::picker::Kind::Track, Some(archives), Some(track)) => {
                        let entry = track.entry_name();
                        // The same rule as the live screen's worker: the authored length
                        // where the title prints it, the measured lap otherwise.
                        title
                            .front_end
                            .is_some_and(|front_end| front_end.track_distance_authored)
                            .then(|| {
                                let source = options.race.as_ref()?.source.as_str();
                                oag_raceplay::authored_length(source, archives, title, &entry)
                            })
                            .flatten()
                            .or_else(|| {
                                archives
                                    .read_name(&entry)
                                    .ok()
                                    .and_then(|blob| race::circuit_length(&blob).ok())
                            })
                    }
                    _ => None,
                };
                // The live screen's model gate, off the same source (`unlock::ModelGate`).
                let model_gate = archives
                    .as_mut()
                    .map_or_else(crate::unlock::ModelGate::none, |archives| {
                        crate::unlock::ModelGate::read(title, archives)
                    });
                let (stills, mode3d_model) = picker_stills(
                    kind,
                    split.map_or(layout, |halves| &halves[0]),
                    &settings,
                    selected,
                    &tracks,
                    &teams,
                    archives.as_mut(),
                    frontend.screens(),
                    &strings,
                    &mut sprites,
                    options.menu_picker_seconds,
                );
                let measure = crate::boot::fonts::text_ink(
                    menu_font.as_ref().unwrap_or(&font),
                    crate::boot::fonts::pens_of(menu_skin),
                );
                let picker = |layout: &oag_ui_screens::picker::Layout,
                              backdrop: Option<oag_ui::menu::Picture>,
                              over: bool| {
                    picker_page(menu_page::PickerPageArgs {
                        kind,
                        circuit_names: &circuit_names,
                        layout,
                        settings: &settings,
                        title,
                        tracks: &tracks,
                        teams: &teams,
                        model_gate: &model_gate,
                        strings: &strings,
                        backdrop,
                        skin: &skin,
                        frame: &menu_frame,
                        sprites: &sprites,
                        measure: &measure,
                        distance,
                        seconds: options.menu_picker_seconds,
                        step_seconds: options.menu_picker_step_seconds,
                        entry_seconds: options.menu_entry_seconds,
                        text_seconds: options.menu_title_seconds,
                        ring_seconds: options.menu_ring_seconds,
                        over,
                    })
                };
                let (mut list, request) = picker(layout, frame, false);
                // The shared two-person page, the first half's craft the one 3D pass this
                // still carries.
                if let Some(halves) = split {
                    let (first_list, _) = picker(&halves[0], None, true);
                    let (mut second_list, _) = picker(&halves[1], None, false);
                    // The second half is the base (it brings the screen's own backdrop and
                    // bar), the first goes over it so that its title is the one on the bar.
                    second_list.extend(first_list);
                    list = second_list;
                }
                list.extend(stills);
                if kind == oag_ui_screens::picker::Kind::Track
                    && layout
                        .hd_track
                        .as_ref()
                        .is_some_and(|screen| screen.fly_by.is_some())
                    && let Some(clip) = title
                        .front_end
                        .and_then(|front_end| front_end.circuit_fly_by)
                    && let (Some(archives), Some(track)) =
                        (archives.as_mut(), selected.or(tracks.first()))
                {
                    fly_by_still = video::fly_by_still(
                        archives,
                        &track.location,
                        clip,
                        options.menu_movie_frame,
                    );
                }
                // HD's ship screen's footer legend, as the live one draws it
                // (`main::menu_stage::footer::hd_nav`).
                if let Some(legend) = nav_legend.as_ref().filter(|_| layout.is_hd()) {
                    let faces = oag_ui_screens::picker::FaceScales::default();
                    list.extend(skin.reach().placed(legend.draw_gated(&faces, true)));
                }
                if !layout.is_hd() {
                    let (legend, ticker) = (nav_legend.as_ref(), ticker.as_ref());
                    let page = split.map_or(layout, |halves| &halves[0]);
                    let shown = Prompts::of(page.screen.navigation_buttons, Prompts::BOTH);
                    ticker_clip = menu_page::picker_footer(
                        &mut list, legend, shown, ticker, &strings, &font, &skin,
                    );
                    // The selected entry's description, typed along the footer as the live
                    // screen types it (`MenuStage`'s picker pass).
                    let selected = match kind {
                        oag_ui_screens::picker::Kind::Ship => settings.race.team.as_str(),
                        oag_ui_screens::picker::Kind::Track => settings.race.track.as_str(),
                    };
                    let team = teams.iter().find(|team| team.id == selected);
                    let description = team
                        .map_or_else(|| vec![selected], |team| team.string_ids().collect())
                        .into_iter()
                        .filter_map(|id| oag_ui_screens::picker::description_key(layout, id))
                        .find_map(|key| strings.get(&key));
                    if let (Some(ticker), Some(text)) = (ticker, description) {
                        list.extend(
                            skin.reach().placed(
                                oag_ui_screens::campaign::footer::description_draws(
                                    ticker,
                                    text,
                                    options.menu_picker_seconds,
                                    &crate::boot::fonts::description_ink(
                                        &font,
                                        buttons_font
                                            .as_ref()
                                            .filter(|_| menu_skin.stats_font.is_some()),
                                        crate::boot::fonts::pens_of(menu_skin),
                                    ),
                                ),
                            ),
                        );
                    }
                }
                // Same disc read `picker_stills` already made for the
                // hexagonal window's cards - reused here rather than read
                // twice, since the two share one `screen.xml`.
                let request = request.map(|r| PreviewRequest {
                    mode3d: mode3d_model
                        .map(|model| crate::preview::placed_mode3d(&model, kind, space)),
                    seconds: options.menu_model_seconds.unwrap_or(r.seconds),
                    adapted_luma: options.fury_adapted_luma,
                    ..r
                });
                // A title that previews with stills alone has no mesh to
                // ask for, and asking would log a miss for a file that is
                // not supposed to be there - see
                // `oag_title::FrontEnd::preview_meshes`.
                preview_request = request.filter(|r| crate::preview::draws_mesh(title, r.kind));
                (backdrop, format, list, space)
            } else if let Some(kind) = campaign_kind(page) {
                // The Race Campaign's own two screens - the disc's, opened
                // over the menus the same way the race box's are, not pages
                // of our own tree. See `oag_game::campaign` and
                // `crate::app::session::campaign` for the live flow this is
                // a still of.
                let mut archives = match options.race.as_ref() {
                    Some(race) => open_for_previews(race)?,
                    None => anyhow::bail!(
                        "--menu-page grid-select/cell-select needs --race options open"
                    ),
                };
                let faces = oag_ui_screens::picker::FaceScales {
                    default: menu_font.as_ref().map_or(
                        oag_ui_screens::picker::FaceScales::default().default,
                        |menu| font.line_height / menu.line_height,
                    ),
                    small_role: menu_skin.small_font,
                    ..oag_ui_screens::picker::FaceScales::default()
                };
                let globals: Vec<(&str, &str)> = frontend
                    .screens()
                    .globals
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
                    .collect();
                // `Campaign Selection`'s own four idstrings, the same
                // `DATA06`-only overlay `crate::app::session::campaign::open_campaign`
                // applies for a live session - without it this still shows
                // `FE_RC_SELECT`/`FE_CAMPSEL_MODES`/`FE_RC_FURY`/`FE_RC_HD` as
                // raw ids, since `strings` above resolves through the general
                // precedence, which (see `oag_game::campaign::hd_selection_string_overlay`'s
                // own doc) none of `DATA00`/`DATA01`/`DATA02`/`DATA03`/`DATA05`
                // carry any of the four in.
                let entries_path = oag_ui::language::load::chosen_language(
                    &languages,
                    options.settings.language.as_deref(),
                )
                .and_then(|language| language.entries.clone());
                // Read-only, the same `crate::records::load()` call the
                // `records` `--menu-page` arm above already makes - see
                // `campaign_page`'s own `records` parameter doc.
                let records = crate::records::load();
                let footer = campaign_page::Footer {
                    tag: options.settings.player.footer_tag(&loaded.title.profile),
                    pin: pinned_ticker.clone(),
                    font: &font,
                    pens: crate::boot::fonts::pens_of(menu_skin),
                };
                let (list, shot, clip) = campaign_page(
                    kind,
                    &mut archives,
                    campaign_page::CampaignPageArgs {
                        strings: &strings,
                        circuit_names: &circuit_names,
                        entries_path: entries_path.as_deref(),
                        faces,
                        grid: [space.size.0, space.size.1],
                        backdrop: frame,
                        skin: &skin,
                        frame: &menu_frame,
                        sprites: &mut sprites,
                        fallback_globals: &globals,
                        title,
                        platform,
                        tracks: &tracks,
                        records: &records,
                        pulse_seconds: options.menu_picker_seconds,
                        card_seconds: options.menu_model_seconds,
                        entry_step: (options.menu_entry_seconds, options.menu_picker_step_seconds),
                        title_seconds: options.menu_title_seconds,
                        legend_ink: &crate::boot::fonts::legend_ink(&font, buttons_font.as_ref()),
                        footer,
                    },
                )?;
                flyer_shot = shot;
                ticker_clip = clip;
                (backdrop, video_format, list, space)
            } else if let Some(seated) = join_page::seats(page) {
                // The split-screen join screen - see `crate::app::session::join`
                // for the live flow.
                let footer = (nav_legend.as_ref(), ticker.as_ref(), &font);
                let (list, clip) =
                    join_page::capture(seated, &strings, frame, &skin, &menu_frame, footer);
                ticker_clip = clip;
                (backdrop, video_format, list, space)
            } else if let Some((lobby, people, focus)) = join_page::lan(page) {
                // LAN's lobby and host list - see `crate::app::session::lan` for the live flow.
                let footer = (nav_legend.as_ref(), ticker.as_ref(), &font);
                let (list, clip) = join_page::capture_lan(
                    lobby,
                    people,
                    focus,
                    title.name,
                    &strings,
                    frame,
                    &skin,
                    &menu_frame,
                    footer,
                );
                ticker_clip = clip;
                (backdrop, video_format, list, space)
            } else if let Some((still, people, focus)) = join_page::online(page) {
                // The online lobby's room and room list - see `crate::app::session::online`.
                let footer = (nav_legend.as_ref(), ticker.as_ref(), &font);
                let (list, clip) = join_page::capture_online(
                    still,
                    people,
                    focus,
                    title.name,
                    &strings,
                    frame,
                    &skin,
                    &menu_frame,
                    footer,
                );
                ticker_clip = clip;
                (backdrop, video_format, list, space)
            } else if let Some(request) = window_layout_page::request(page) {
                // The window layout screen, after the join screen - see
                // `crate::app::session::window_layout` for the live flow.
                let footer = (nav_legend.as_ref(), ticker.as_ref(), &font);
                let (list, clip) = window_layout_page::capture(
                    &request,
                    &strings,
                    frame,
                    &skin,
                    &menu_frame,
                    footer,
                );
                ticker_clip = clip;
                (backdrop, video_format, list, space)
            } else if let Some(request) = seat_assign_page::request(page) {
                // The seat assignment screen, after the window layout - see
                // `crate::app::session::seat_assign` for the live flow.
                let footer = (nav_legend.as_ref(), ticker.as_ref(), &font);
                let (list, clip) = seat_assign_page::capture(
                    &request,
                    &strings,
                    frame,
                    &skin,
                    &menu_frame,
                    footer,
                );
                ticker_clip = clip;
                (backdrop, video_format, list, space)
            } else if let Some(number) = pure_unlocks_page::request(page) {
                // Wipeout Pure's `Show Unlocks` reveal - see
                // `crate::app::session::endrace::pure` for the live flow.
                let list = pure_unlocks_page::capture(
                    number,
                    (options.race.as_ref(), title, &strings),
                    (&font, menu_font.as_ref(), menu_skin),
                    (space, &frontend.screens().globals),
                    &sprites,
                )?;
                (backdrop, video_format, list, space)
            } else if let Some(request) = pure_chain_page::request(page) {
                // Wipeout Pure's SINGLE PLAYER screens and its `Main Menu` - see
                // `crate::app::session::pure_chain` for the live flow.
                let footer = (
                    nav_legend.as_ref(),
                    ticker.as_ref(),
                    &font,
                    buttons_font
                        .as_ref()
                        .filter(|_| menu_skin.stats_font.is_some()),
                    crate::boot::fonts::pens_of(menu_skin),
                );
                let globals: Vec<(&str, &str)> = frontend
                    .screens()
                    .globals
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_str()))
                    .collect();
                let (list, clip) = pure_chain_page::capture(
                    request,
                    &globals,
                    &mut sprites,
                    options.race.as_ref(),
                    title,
                    &strings,
                    frame,
                    &skin,
                    &menu_frame,
                    options.menu_picker_seconds,
                    footer,
                )?;
                ticker_clip = clip;
                (backdrop, video_format, list, space)
            } else if let Some(kind) = endrace_kind(page) {
                // The EndRace screens, opened off the disc's own source - see
                // `endrace_page::capture`.
                let (list, trophy) = endrace_page::capture(
                    kind,
                    options.race.as_ref(),
                    menu_font.as_ref(),
                    &font,
                    menu_skin,
                    space,
                    &frontend.screens().globals,
                    &strings,
                    frame,
                    &menu_frame,
                    &mut sprites,
                    title,
                    crate::front_end_style::style_of(&options.settings),
                    (&face_scales, options.event.as_deref()),
                    drawn_into,
                )?;
                preview_request = trophy;
                (backdrop, video_format, list, space)
            } else {
                // Read-only, off whatever `<config dir>/oag/records.toml`
                // already holds - the same "read, never write" rule
                // `crate::race_capture::CaptureOptions::previous_best` follows a few lines
                // above this arm's own sibling, and for the same reason:
                // this still shows a player their own stored times, never a
                // seeded or invented one. A capture with no file, or one
                // this machine has never raced under, draws every class's
                // `-` placeholder rather than a shorter table.
                let records = crate::records::load();
                // The same rotation the Race Campaign's own footer reads -
                // see `crate::records::ticker_tips`'s own doc for why one
                // function answers for both, and for the live session's own
                // ordinary menu pages besides.
                let ticker_tips = crate::records::ticker_tips(
                    ticker.as_ref(),
                    &strings,
                    &records,
                    crate::records::TICKER_CAPTURE_SEED,
                );
                let (list, clip, page_still) = menu_page(menu_page::MenuPageArgs {
                    settings: &options.settings,
                    anisotropy: options.anisotropy,
                    title,
                    platform,
                    page,
                    tracks: &tracks,
                    circuit_names: &circuit_names,
                    teams: &teams,
                    race_setup: &race_setup,
                    languages: &languages,
                    strings: &strings,
                    music_discs: &options.music_discs,
                    records: &records,
                    backdrop: frame,
                    // The face the rows are drawn in, not the front end's
                    // default: the pitch comes off its line height, so reading
                    // the wrong one spaces the rows for a font nothing draws.
                    skin: &skin,
                    measure: &crate::boot::fonts::text_ink(
                        menu_font.as_ref().unwrap_or(&font),
                        crate::boot::fonts::pens_of(menu_skin),
                    ),
                    frame: &menu_frame,
                    phase: options.menu_anim_phase,
                    prompt: options.menu_prompt.as_deref(),
                    source: options.race.as_ref().map(|r| r.source.as_str()),
                    nav_legend: nav_legend.as_ref(),
                    default_measure: &crate::boot::fonts::text_ink(
                        &font,
                        crate::boot::fonts::pens_of(menu_skin),
                    ),
                    prompt_ink: &crate::boot::fonts::prompt_ink(
                        &font,
                        buttons_font
                            .as_ref()
                            .filter(|_| menu_skin.stats_font.is_some()),
                        title_font
                            .as_ref()
                            .filter(|_| menu_skin.small_font.is_some()),
                        crate::boot::fonts::pens_of(menu_skin),
                    ),
                    ticker: ticker.as_ref(),
                    ticker_tips: &ticker_tips,
                })?;
                (ticker_clip, still) = (clip, page_still);
                (backdrop, format, list, space)
            }
        }
        (None, Some(name)) => {
            let list = match options.screen_seconds {
                Some(seconds) => frontend.draw_screen_at(name, f64::from(seconds)),
                None => frontend.draw_screen(name),
            };
            (movie, video_format, list, frontend.space())
        }
        (None, None) => {
            let list = frontend.draw_list();
            // **The sequence itself now has the same split.** Its last screen,
            // `Show Logo`, sits on the looping backdrop rather than on the
            // intro - so a capture that stops there has to read its frame from
            // the backdrop and build its planes for the backdrop, exactly as
            // `--menu-page` does. The draw says which movie it means, so this
            // follows the list rather than guessing from the state.
            match video::video_source(&list) {
                Some(oag_ui::frontend::Video::Backdrop) => {
                    let showing = backdrop.as_ref().filter(|movie| movie.frames.is_some());
                    let format = showing.and_then(VideoFormat::of);
                    (backdrop, format, list, frontend.space())
                }
                // **`Video::Intro` names two different movies over a boot.** The
                // first one, and - on a title whose chain has two - the second.
                // The draw cannot say which, the variant being reused rather
                // than a third added, so the state picks, exactly as
                // `App::tick`'s own feed swap does. Without this the capture
                // reads the *first* movie's frame at the *second* movie's
                // playhead: the wrong picture, silently, which is the class of
                // mistake this module's own docs above exist to rule out.
                //
                // **Asked as "is this the chain's second movie screen?"**, which
                // is the same question `boot::assemble` answers when it hands
                // each step its plan, and so cannot disagree with it.
                //
                // It used to ask whether the state was the one the picker
                // confirms into, and that was **never the same question** -
                // `language_confirm_target` is the step *after* the picker,
                // which on Pure is `Developer Publisher Screen`, the screen that
                // plays movie **zero**. So the old form selected the second
                // movie for the first movie's screen. Verified against the disc
                // rather than reasoned about: a capture of Pure's dev/pub screen
                // is byte-for-byte identical either way, both cuts being 480x272
                // and that screen's parent fills covering the frame at the tick
                // this stops on - which is exactly why it survived.
                //
                // On Wipeout HD it does not survive. Its chain has one movie and
                // its `Studio Logo` *is* the after-language screen, so the old
                // form handed this path `after_language_movie`, which is `None`
                // there: the renderer was built with no video pipeline and every
                // capture of the logo reel came out black with the frame counter
                // drawn over it.
                Some(oag_ui::frontend::Video::Intro)
                    if frontend
                        .machine()
                        .current()
                        .is_some_and(|state| frontend.movie_states().get(1) == Some(&state)) =>
                {
                    let showing = after_language_movie
                        .as_ref()
                        .filter(|movie| movie.frames.is_some());
                    let format = showing.and_then(VideoFormat::of);
                    (after_language_movie, format, list, frontend.space())
                }
                _ => (movie, video_format, list, frontend.space()),
            }
        }
    };

    // The same adapter the window would have drawn with, so a screenshot is a
    // picture of what a player sees rather than of whatever wgpu picked here.
    // No surface to be compatible with, which is the only difference.
    let instance = crate::adapter::instance();
    let adapter =
        crate::adapter::choose(&instance, None, &options.settings.graphics.renderer)?.adapter;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &oag_mesh::mesh_render::device_descriptor("oag-game offscreen", &adapter),
    ))
    .context("requesting the device")?;
    let _pipeline_cache = crate::pipeline_cache::install(&device, &adapter, false);

    // Rgba8Unorm rather than the surface's sRGB format: the readback is written
    // straight into a PNG, so a second gamma encode would double-correct.
    let format = wgpu::TextureFormat::Rgba8Unorm;
    // Menu pages draw in the title's own menu face; every other capture in
    // this path - a boot screen, the picker - draws in the default one. The
    // face has to match the one whose line height set the row pitch above,
    // or the rows are spaced for a font nothing draws them in.
    let face = if options.menu_page.is_some() {
        menu_font.clone().unwrap_or_else(|| font.clone())
    } else {
        font.clone()
    };
    let mut renderer = Renderer::new(&device, &queue, format, video_format, face, &sprites)?;
    renderer.set_space(space);
    renderer.set_glow_offset(
        options
            .settings
            .render_profiles
            .get(&crate::settings::profile_key(title, platform))
            .map_or_else(Default::default, |profile| profile.glow_offset),
    );
    // A menu page is drawn inside the title's `Safe Area Setting`, as the live menus are
    // (`main::session::menus`); a boot screen is not.
    if options.menu_page.is_some() {
        renderer.set_inset(
            title
                .hud_art
                .safe_area_scale(options.settings.graphics.hud_safe_area),
        );
    }
    let mut scene_craft = None;
    if let Some(assets) = &fury_backdrop {
        assets.install(&mut renderer, &device, &queue);
        let on = (&renderer, &list[..], space);
        scene_craft = SceneCraft::take(&mut preview_request, on, (&device, &queue), title, options);
        if let Some(page) = &options.menu_page {
            // A campaign page's card and Ship Select's craft are in the scene the chain adapts to.
            let inset = renderer.inset();
            let mut layer: Option<preview_pass::BoxedLayer<'_>> =
                match (&flyer_shot, &mut scene_craft) {
                    (Some(shot), _) => Some(Box::new(shot.scene_layer(space, inset))),
                    (None, Some(craft)) => Some(Box::new(craft.layer())),
                    (None, None) => None,
                };
            assets.settle(
                &mut renderer,
                (&device, &queue),
                page,
                drawn_into,
                (
                    options.anim_seconds,
                    options.fury_path,
                    options.fury_tint,
                    options.fury_adapted_luma,
                ),
                layer
                    .as_mut()
                    .map(|layer| &mut **layer as crate::render::DrawSceneLayer<'_>),
            );
        }
    }
    // Both glyph slots, as the live window loads them (`boot::fonts::install_faces`),
    // whether or not this run's draw list ever reaches a menu: a menu-page
    // capture and the window must build the same picture.
    crate::boot::fonts::install_faces(
        &mut renderer,
        &device,
        &queue,
        menu_skin,
        &font,
        title_font.clone(),
        buttons_font,
    );
    if options.menu_page.is_none() {
        crate::boot::fonts::install_boot_face(
            &mut renderer,
            &device,
            &queue,
            menu_skin,
            menu_font.as_ref(),
            label_face.as_ref(),
        );
    }
    crate::prompts::install(&mut renderer, title, platform, &options.settings);

    if let Some((format, picture)) = &fly_by_still {
        renderer.set_fly_by(&device, *format)?;
        renderer.upload_fly_by_frame(&queue, picture)?;
    }
    if let (Some(frames), Some(wanted)) = (
        movie.as_mut().and_then(|movie| movie.frames.as_mut()),
        video::video_frame(&list),
    ) {
        let mut picture = crate::movie::VideoFrame::default();
        frames.read_frame(wanted.min(frames.len - 1), &mut picture)?;
        renderer.upload_frame(&queue, &picture)?;
    }

    let target = offscreen(&device, format, width, height);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    // Under `--presented`, the stage draws into a presentation target and the
    // grade and the screen filter put it on `view` at the end - see
    // `presented`. Otherwise it draws straight into `view`.
    let presented = presented::Presented::new(
        &device,
        format,
        (width, height),
        &options.settings,
        title,
        platform,
        space,
        options.presented,
    )?;
    let drawn = presented
        .as_ref()
        .map_or(&view, |presented| presented.view());

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("capture"),
    });
    if let Some(craft) = &mut scene_craft {
        craft.prepare(
            &mut renderer,
            (&device, &queue, &mut encoder),
            &list,
            drawn_into,
        );
    }
    // Shaped the same way a window is, for the same reason the race capture is:
    // a screenshot should frame what a player would have seen at that size. At
    // the default `--size`, which is the PSP's own shape, every aspect fills the
    // frame and nothing changes.
    // `--menu-picker-seconds` is how long the focused row has been held; zero is at rest.
    if let Some(still) = still {
        let ink = menu_font.as_ref().unwrap_or(&font);
        let plain = crate::boot::fonts::text_ink(ink, crate::boot::fonts::pens_of(menu_skin));
        let secs = options.menu_picker_seconds.unwrap_or(0.0);
        still.marquee(&mut list, &mut renderer, &skin, &menu_frame, &plain, secs);
    }
    campaign_page::render_frame(
        flyer_shot.as_ref(),
        &mut renderer,
        (&device, &queue, format),
        &mut encoder,
        drawn,
        &list,
        drawn_into,
        ((width, height), space),
        ticker_clip,
    );
    if let (Some(request), Some(race)) = (preview_request, &options.race) {
        draw_preview(
            &device,
            &queue,
            &mut encoder,
            drawn,
            drawn_into,
            (width, height),
            space,
            title,
            race,
            &request,
            options.anisotropy,
            renderer.inset(),
        );
    }
    if let (Some(race), Some(craft), Some(origin)) = (
        &options.race,
        frontend.team_hull(),
        title
            .front_end
            .and_then(|front_end| front_end.touch)
            .and_then(|touch| touch.team_model_origin),
    ) {
        let target = crate::team_hull::Target {
            device: &device,
            queue: &queue,
            format,
        };
        let mut hull = crate::team_hull::TeamHull::new(
            race.source.clone(),
            race.dlc.clone(),
            title.race.ship_dir,
            origin,
        );
        hull.warm(target, craft);
        hull.wait();
        hull.draw(
            target,
            &mut encoder,
            drawn,
            drawn_into,
            (width, height),
            space,
            craft,
        );
    }
    if let Some(presented) = presented {
        presented.composite(&device, &queue, &mut encoder, &view);
    }
    touch_preview(options, &device, &queue, &mut encoder, &target)?;
    let pixels = read_back(&device, &queue, encoder, &target, width, height)?;
    preview_pass::report_adapted(&renderer, &device, &queue);
    write_png(
        &options.path,
        width,
        height,
        &pixels,
        oag_texture::png::Level::Fast,
    )
}

/// `--menu-ticker`'s `ITEM@X`.
fn parse_ticker_pin(text: &str) -> Result<oag_ui_screens::campaign::footer::TickerPin> {
    let (item, head_x) = text
        .split_once('@')
        .and_then(|(item, x)| Some((item, x.trim().parse::<f32>().ok()?)))
        .filter(|(item, _)| !item.trim().is_empty())
        .with_context(|| format!("--menu-ticker takes ITEM@X (TKR_FAVMUS@131), not {text:?}"))?;
    Ok(oag_ui_screens::campaign::footer::TickerPin {
        item: item.trim().to_string(),
        head_x,
    })
}

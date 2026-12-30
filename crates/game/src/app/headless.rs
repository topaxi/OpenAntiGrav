//! The three runs that open no window.
//!
//! `--screenshot` without a display, `--trace-out`, and `--race` captured
//! headless. Each takes the whole boot in one blocking call rather than
//! deferring the movies onto a worker, because a capture must not race a
//! worker for the frames it is about to draw.

use anyhow::{Context, Result};
use log::{debug, warn};

use crate::{boot, capture, loading, prefetch, records, settings};
use oag_gameplay::ControlScheme;
use oag_mesh_render::mesh_render::Anisotropy;
use oag_raceplay as race;
use oag_ui::frontend::EarnedTier;
use oag_ui::strings;

use crate::app::args::{
    autopilot_pilot, button_mask, give_weapon, parse_progress, parse_size, parse_step,
    resolve_scheme,
};
use crate::app::cli::Cli;
use crate::app::handler::App;
use crate::app::hints;
use crate::app::session::menus::combine_variant;

/// Every leg that never opens a window: `--dry-run` and the three captures.
///
/// **Split off from `main` because the boot is loaded differently here.** A
/// window defers the movies onto a worker and covers the wait with the loading
/// screen (`boot::worker::MediaWorker`); none of these legs has anywhere to show that,
/// and a capture must not race a worker for the frames it is about to draw, so
/// every one of them takes the whole boot in one blocking `boot::load` exactly
/// as the game always did. The body below is that former part of `main`,
/// unchanged.
pub(crate) fn run_windowless(
    cli: &Cli,
    options: &boot::Options,
    settings: &settings::Settings,
    race_options: race::Options,
    anisotropy: Anisotropy,
    mut audio: oag_sound::Audio,
    music_discs: oag_sound::MusicDiscs,
) -> Result<()> {
    let mut loaded = boot::load_in(options, crate::front_end_style::style_of(settings))?;
    log::info!("{}: {}", loaded.title.name, options.source);
    // Nobody answers a capture, so the save notice is left out unless asked for.
    if !cli.diagnostics.boot_notice {
        loaded.frontend.skip_save_notice();
    }
    if cli.overlay {
        loaded.frontend.set_overlay(true);
    }
    if cli.original_menu {
        loaded.frontend.set_extra_tiles(Vec::new());
        loaded.frontend.use_original_controls();
    }
    // A language chosen on an earlier run skips the picker. Reported either
    // way: silently not asking is indistinguishable from a broken picker, and
    // silently asking again is indistinguishable from a setting that did not
    // save.
    match (cli.diagnostics.pick_language, settings.language.as_deref()) {
        (false, Some(name)) if loaded.frontend.preselect_language(name) => {
            debug!("language {name} from settings, skipping the picker");
        }
        (false, Some(name)) => {
            warn!("this source does not offer {name:?}, so the picker is shown");
        }
        // A fresh run with no settings language yet: on HD alone, this screen
        // never presents to a player, so it must not be the one this build
        // waits on - see `Frontend::skip_never_shown_picker`.
        (false, None) if loaded.frontend.skip_never_shown_picker(loaded.title) => {
            debug!("HD's own language picker never presents to a player; defaulting to English");
        }
        _ => {}
    }
    oag_raceplay::loader_log::lines(&loaded.report);

    // Wipeout 2048's own career, read the same way `Session::finish_loading`
    // does - see that function's own comment. **Read-only**, the same
    // exception `crate::race_capture::CaptureOptions::previous_best` a few lines down
    // already makes for this exact file: a capture never calls
    // `records::save`, so reading `records::load()` here cannot write a
    // player's own `records.toml`, only reflect what is already in it. A
    // no-op on every title but 2048, whose `campaign_events()` is the only
    // one ever non-empty.
    let title_name = oag_records::campaign_title(loaded.title, loaded.platform);
    let saved = records::load();
    loaded.frontend.refresh_campaign_progress(|name| {
        saved
            .campaign_medal(&title_name, name)
            .and_then(|row| row.best_medal)
            .map(|medal| match medal {
                oag_records::Medal::Gold => EarnedTier::Elite,
                oag_records::Medal::Silver | oag_records::Medal::Bronze => EarnedTier::Pass,
            })
    });
    if let Some(reads) = (!loaded.frontend.campaign_events().is_empty())
        .then(|| boot::reveals2048::MapReads::of_source(&options.source))
        .flatten()
    {
        boot::reveals2048::refresh(
            &mut loaded.frontend,
            &reads,
            loaded.title,
            &saved,
            &title_name,
        );
        boot::tiers2048::refresh_locks(
            &mut loaded.frontend,
            loaded.title,
            &reads.grids,
            &saved,
            &title_name,
        );
    }
    // `race_options.team` when the CLI named one (`--team`/`--variant`,
    // already combined by the time it reaches here) - the same value
    // `race::load_event` below actually races, so a `--press` capture's own
    // craft-restriction gate checks against what will really load rather
    // than a `settings.race` default the CLI is about to override. Falls
    // back to that default when the CLI left `--team` unset, same as the
    // windowed boot.
    loaded
        .frontend
        .seed_craft(race_options.team.clone().unwrap_or_else(|| {
            combine_variant(loaded.title, &settings.race.team, &settings.race.variant).0
        }));
    loaded.frontend.set_player_name(&settings.player.name);
    loaded
        .frontend
        .seed_hd_team(&settings.race.hd_team, &settings.race.hd_variant);

    // `--dry-run --prefetch` is the headless "convert everything and exit" run
    // that fills a cache to copy to a device; a bare
    // `--dry-run` still leaves before anything is converted.
    if cli.diagnostics.dry_run && !cli.boot.prefetch {
        return Ok(());
    }

    // After `boot::load`, so the boot's own sounds are cached and the worker's
    // planning pass skips them.
    let mut prefetch = cli.boot.prefetch.then(|| {
        prefetch::Prefetch::spawn(prefetch::Options {
            source: options.source.clone(),
            audio: oag_source::cache::default_audio_cache_dir(),
        })
    });

    if cli.diagnostics.dry_run {
        if let Some(prefetch) = &mut prefetch {
            prefetch.join();
        }
        return Ok(());
    }

    let scheme = resolve_scheme(cli, settings);

    // A source with no movie at all - which is every PS2 source, whose intro is
    // an MPEG-2 program stream outside the archives - has no video format
    // either, and the front end draws without one. A source with *some* movie
    // gets a pipeline sized for it even when the first boot leg is not the one
    // that plays it; see `Boot::video_format`.
    let video_format = loaded.video_format();

    // Before the sequence's own capture, because it is a different picture
    // rather than a variation on that one: it runs no state machine, opens no
    // movie and reaches the GPU through `capture::loading`.
    if let (Some(path), Some(spec)) = (&cli.screenshot, &cli.loading.loading_screen) {
        let mut progress = parse_progress(spec)?;
        let phase = parse_step(cli.loading.loading_step.as_deref())?;
        // A race load counts nothing and names the circuit, which is a shape
        // `--loading-screen DONE/TOTAL` cannot express - see
        // `loading::Phase::Race`. So the counts are dropped and the line the
        // other phases put an entry name on takes `--track`'s, which is a real
        // name off the command line rather than one invented here. Without
        // `--track` the line is simply absent, as it is on a run whose caller
        // had no name to give.
        if phase == loading::Phase::Race {
            progress.total = 0;
            progress.done = 0;
            // The circuit's own name where `--track` names one the source
            // offers, which is what the window's race load puts on this line
            // (see `Session::launch_race`); a path the catalogue does not know
            // is shown as given.
            progress.current = cli.race_setup.track.as_ref().map(|entry| {
                loaded
                    .tracks
                    .iter()
                    .find(|track| track.entry_name() == *entry)
                    .map_or_else(
                        || entry.clone(),
                        |track| {
                            oag_raceplay::catalogue::label(
                                track,
                                &loaded.circuit_names,
                                &loaded.strings,
                                &loaded.tracks,
                            )
                        },
                    )
            });
        }
        progress.load_stage = cli.loading.loading_stage;
        let card = cli.loading.loading_card.as_deref().and_then(|spec| {
            let (name, page) = match spec.rsplit_once(':') {
                Some((name, page)) if page.parse::<usize>().is_ok() => {
                    (name, page.parse().unwrap_or(0))
                }
                _ => (spec, 0),
            };
            // A capture has no save: the events the map gates open as if the first were passed.
            loaded.frontend.refresh_campaign_progress(|earned| {
                (earned == "2048 - Event 1").then_some(oag_ui::frontend::EarnedTier::Pass)
            });
            let card = loaded.frontend.launch_event_card(name, page);
            if card.is_none() {
                log::warn!("--loading-card: no launchable event {name:?}; drawing no card");
            }
            card
        });
        let assets = loading::Assets::load_for(
            &options.source,
            &loaded.strings,
            loaded.entries.as_deref(),
            crate::front_end_style::style_of(settings),
            options.language.as_deref(),
        );
        oag_raceplay::loader_log::lines(&assets.notes);
        capture::loading(
            &assets,
            loaded.font.clone(),
            &loaded.sprites,
            &capture::LoadingOptions {
                path: path.clone(),
                size: parse_size(&cli.capture.size)?,
                ticks: cli.capture.ticks,
                progress,
                phase,
                live: (cli.loading.loading_live && phase == loading::Phase::Race)
                    .then(|| race_options.clone()),
                mode: (phase == loading::Phase::Race)
                    .then(|| loading::executable_mode(race_options.mode))
                    .flatten(),
                draw: cli.loading.loading_draw,
                track: race_options
                    .foreign_track
                    .as_deref()
                    .filter(|path| oag_raceplay::foreign::is_track_file(path))
                    .and_then(|path| {
                        let loading = oag_trackfile::read_loading(path)
                            .map_err(|why| log::warn!("{}: [loading]: {why}", path.display()))
                            .ok()??;
                        Some(loading::TrackLoading::read(
                            path.parent().unwrap_or_else(|| std::path::Path::new("")),
                            &loading,
                        ))
                    }),
                safe_area: loaded
                    .title
                    .hud_art
                    .safe_area_scale(settings.graphics.hud_safe_area),
                title_font: loaded.title_font.clone(),
                backdrop: loading::LoadBackdrop::of(cli.loading.loading_demo, card),
                renderer: settings.graphics.renderer.clone(),
                aspect: settings.display.aspect,
                tip: (phase == loading::Phase::Race).then(|| {
                    oag_ui_screens::loading::tip_card::TipRace::of(
                        race_options.mode,
                        loading::game_kind(None, false),
                        &race_options.class,
                    )
                }),
            },
        )?;
        if let Some(prefetch) = &mut prefetch {
            prefetch.join();
        }
        return Ok(());
    }

    if let Some(path) = cli.screenshot.clone() {
        // No `start_music` here: this leg runs the boot sequence, so the music
        // waits behind the intro exactly as the window's does, and `capture::run`
        // starts it from its own tick loop. See `Audio::start_music`.
        capture::run(
            loaded,
            video_format,
            &capture::Options {
                give: give_weapon(cli.give())?,
                autopilot: cli.driver.autopilot,
                pilot_assist: cli.driver.pilot_assist.unwrap_or_default(),
                autopilot_pilot: autopilot_pilot(cli.driver.autopilot_pilot.as_deref())?,
                autopilot_skill: cli.driver.autopilot_skill,
                ai_choice: cli.driver.ai.unwrap_or_default(),
                path,
                until: cli.capture.until.clone(),
                ticks: cli.capture.ticks,
                anim_seconds: cli.anim_seconds,
                fury_path: cli.fury.fury_path,
                fury_tint: cli.fury.fury_tint,
                fury_adapted_luma: cli.fury.fury_adapted_luma,
                camera_jitter: cli.render.camera_jitter,
                held: button_mask(cli.capture.hold.as_deref()),
                pressed: button_mask(cli.capture.press.as_deref()),
                press_until_reached: cli.capture.press_until_reached,
                map_presses: cli
                    .capture
                    .map_presses
                    .as_deref()
                    .map(|list| {
                        list.split(',')
                            .map(|name| button_mask(Some(name)))
                            .collect()
                    })
                    .unwrap_or_default(),
                scheme,
                trace: cli.diagnostics.trace,
                race: Some(race_options),
                event: cli.race_setup.event.clone(),
                log_every: cli.race_run.log_every,
                size: parse_size(&cli.capture.size)?,
                screen: cli.capture.screen.clone(),
                screen_seconds: cli.capture.screen_seconds,
                menu_page: cli.menu_args.menu_page.clone(),
                menu_anim_phase: cli.menu_args.menu_anim_phase,
                menu_picker_seconds: cli.menu_args.menu_picker_seconds,
                menu_picker_step_seconds: cli.menu_args.menu_picker_step_seconds,
                menu_entry_seconds: cli.menu_args.menu_entry_seconds,
                menu_model_seconds: cli.menu_args.menu_model_seconds,
                menu_movie_frame: cli.menu_args.menu_movie_frame,
                menu_ticker: cli.menu_args.menu_ticker.clone(),
                menu_title_seconds: cli.menu_args.menu_title_seconds,
                menu_ring_seconds: cli.menu_args.menu_ring_seconds,
                menu_focus_level: cli.menu_args.menu_focus_level,
                menu_prompt: cli.menu_args.menu_prompt.clone(),
                presented: cli.capture.presented,
                // The clone is overridden rather than `settings` itself, so
                // `--camera-view` reaches the race this capture may hand over to
                // (`capture::run` builds its `CaptureOptions` from this block)
                // without ever being written back to the settings file. The same
                // one flag then covers both screenshot paths - this one and
                // `--race --screenshot` - and neither persists it.
                settings: settings::Settings {
                    graphics: settings::Graphics {
                        camera_view: cli.camera_view.unwrap_or(settings.graphics.camera_view),
                        chase_camera: cli.chase_camera.unwrap_or(settings.graphics.chase_camera),
                        pvs_culling: cli.render.pvs.unwrap_or(settings.graphics.pvs_culling),
                        ..settings.graphics.clone()
                    },
                    controls: settings::Controls {
                        prompt_style: crate::app::args::resolve_prompt_style(cli, settings)
                            .name()
                            .to_string(),
                        ..settings.controls.clone()
                    },
                    ..settings.clone()
                },
                music_discs: music_discs.clone(),
                anisotropy,
            },
            &mut audio,
        )?;
        // After both legs, and only here: the capture above may have handed off
        // to a race that went on filling the same buffer, so writing inside
        // either one would truncate the WAV to whichever leg wrote it.
        audio.finish()?;
        // A capture is over in seconds and the conversion is not, so this is
        // where `--prefetch` actually waits. Joined rather than dropped,
        // because a headless run is how the whole cache gets filled in the
        // first place.
        if let Some(prefetch) = &mut prefetch {
            prefetch.join();
        }
        return Ok(());
    }
    unreachable!("every branch above returns")
}

/// The race `--trace-out` drives: started, with the opponents' AI chosen
/// (`--ai`, the original driver by default; `crate::ai_choice`), the scheme
/// and the pilot assist applied.
fn started_race(loaded: race::Loaded, cli: &Cli, scheme: ControlScheme) -> race::Race {
    let difficulty = loaded.setup.difficulty;
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    crate::ai_choice::apply(
        &mut race,
        cli.driver.ai.unwrap_or_default(),
        crate::ai_choice::Source::Free(difficulty),
    );
    race.core.sim.set_control_scheme(scheme);
    race.core
        .sim
        .set_pilot_assist(cli.driver.pilot_assist.unwrap_or_default());
    race
}

/// Our per-tick state, in the capture's own columns, written to `path`.
///
/// # Driving the run
///
/// `--input-script` supersedes `--hold`/`--press` from tick 0, the same way
/// `crate::race_capture::CaptureOptions::input_script` documents its own field: with a
/// script, the two masks are read only for the ticks past its end.
///
/// **This loop used to read `cli.capture.hold`/`cli.capture.press` unconditionally and never
/// look at `cli.input_script` at all**, so a scripted `--trace-out` run
/// silently wrote a CSV of a craft sitting still - no error, right row count,
/// right columns, `throttle`/`steer` zero throughout.
/// `race::HeldButtons::advance` is the one place both this loop and
/// `crate::race_capture::capture`'s tick loop make the script-or-mask choice now.
///
/// **Only the script's button mask reaches the ship** - `stick_x`, `stick_y`
/// and the two `airbrake_*` analog fields a script can author are dropped
/// here the same way `crate::race_capture::capture`'s tick loop already dropped them; see
/// `HeldButtons::advance`'s own doc for why and what reads them instead.
///
/// # Which of our values stands for which recovered field
///
/// This mapping is a **claim**, not a convenience: differencing two columns that
/// do not mean the same thing produces a number that looks like a measurement
/// and is not. Each row is one field of the original's flare object, at the
/// offset `scripts/psp_trace_fields.py`'s `FLARE_FIELDS` reads it from.
///
/// | Column | Flare offset | Ours |
/// | --- | --- | --- |
/// | `boost_timer` | `+0xb8` | [`Exhaust::boost_timer`] |
/// | `plume_timer` | `+0x88` | [`Exhaust::plume_timer`] |
/// | `intensity` | `+0xbc` | [`Exhaust::intensity`] |
/// | `half_size` | `+0xc4` | [`Exhaust::half_size`] |
/// | `engine_on` | `+0x94` | [`Exhaust::engine_on`] |
/// | `flare_speed_kmh` | `+0x8c` | [`Exhaust::speed_kmh`] |
/// | `speed_ramp` | `+0x90` | [`Exhaust::speed_ramp`] |
/// | `boost_accum` | `+0x60` | [`Exhaust::boost_accumulator`] |
///
/// Two of them are worth stating outright, because the obvious accessor is the
/// wrong one:
///
/// - **`plume_timer` is the reveal timer, not the boost timer.** It is *not*
///   [`Exhaust::plume_visible`], which is the bit the reveal sets; the column is
///   the seconds-since-reveal that decides when that bit clears again.
/// - **`engine_on` is written as `0` or `1` here, and the capture's column is
///   neither.** The original's `+0x94` is an integer that `psp-trace.py` reads
///   through `struct.unpack("<f", ..)`, so a set value arrives as the denormal
///   `3.601337e-43`. `oag_trace::Flare::engine_on_is_set` is what both sides are
///   compared through, so writing a plain `1.0` is correct and comparable - see
///   `oag_trace::trace::FLARE_COLUMNS`.
///
/// # Row alignment
///
/// One row per tick, then one final row, mirroring `crate::race_capture::capture`: a row is
/// emitted **before** the tick it labels, which is `scripts/psp-trace.py`'s own
/// alignment ("the craft as this frame's update found it"), and the last row is
/// the state a `--screenshot` of the same command line would draw - after
/// `--pose-boost` has been applied, which `capture` also does after its loop.
/// So `--ticks 0` writes exactly one row: the posed state, drawing nothing.
pub(crate) fn write_trace(
    loaded: race::Loaded,
    cli: &Cli,
    scheme: ControlScheme,
    path: &std::path::Path,
) -> Result<()> {
    use oag_trace::trace::AngularReading;
    use oag_trace::{Flare, Frame, Trace};

    let mut race = started_race(loaded, cli, scheme);
    let start_pose = cli
        .pose_draw
        .pose_hold
        .then(|| crate::race_capture::pose_hold::StartPose::of(&race));
    // The same warm-up `race_capture::capture` runs, so this row's flare columns are the frame's.
    let warmed_boost = field_warmup_velocities(cli)?
        .and(cli.pose_draw.pose_boost)
        .filter(|_| cli.capture.ticks == 0);
    if let Some(velocities) = field_warmup_velocities(cli)? {
        race.warm_up_field(
            &velocities,
            race.core.sim.field_warm_up_ticks(),
            warmed_boost,
        );
    }

    // Built from the world rather than from `Telemetry`, which carries a summary
    // for the console and not the columns a comparison needs.
    let frame_of = |race: &race::Race, dt: f32| {
        let ship = &race.core.sim.world.ships[0].physics;
        let body = &ship.body;
        let exhaust = race.exhaust();
        Frame {
            tick: race.core.sim.world.tick,
            dt,
            grounded: ship.grounded,
            throttle: ship.thrust,
            brake: ship.brake,
            steer: ship.steer,
            airbrake_left: ship.airbrake_left,
            airbrake_right: ship.airbrake_right,
            speed_cached: body.linear_velocity.length(),
            row0: body.right(),
            up: body.up(),
            forward: body.forward(),
            position: body.position,
            velocity: body.linear_velocity,
            speed: body.linear_velocity.length(),
            // Both angular columns in the capture's own convention (negated body-local,
            // `AngularReading`'s default), so a yaw-rate comparison against a capture
            // reads one column on both sides. `body+0x160`'s is the momentum `I * omega`.
            angular_velocity: Some(AngularReading::NegatedLocal.to_recorded(
                body.orientation
                    * ((body.orientation.inverse() * body.angular_velocity) * body.inertia),
                (body.right(), body.up(), body.forward()),
            )),
            angular_rate: Some(AngularReading::NegatedLocal.to_recorded(
                body.angular_velocity,
                (body.right(), body.up(), body.forward()),
            )),
            // The energy pool, so a comparison can put a number on the recovered
            // contact-damage law instead of watching the bar. `oag-trace
            // replay` writes it too; the capture side is
            // `scripts/psp_trace_fields.py`'s `shield` at `entity+0x88`.
            shield: Some(ship.shield),
            // The drawn lean and the barrel roll's phase, so `--pose-lean` can be checked on ours' own row
            // against the original's.
            steer_lean: Some(ship.steer_lean),
            roll_phase: Some(ship.roll_phase),
            flare: Some(Flare {
                boost_timer: exhaust.boost_timer(),
                plume_timer: exhaust.plume_timer(),
                intensity: exhaust.intensity(),
                half_size: exhaust.half_size(),
                engine_on: f32::from(u8::from(exhaust.engine_on())),
                speed_kmh: exhaust.speed_kmh(),
                speed_ramp: exhaust.speed_ramp(),
                boost_accumulator: exhaust.boost_accumulator(),
            }),
            ..Frame::default()
        }
    };

    let dt = oag_core::tick::TickRate::DEFAULT.dt();
    let mut trace = Trace::default();
    let mut held = race::HeldButtons::new(button_mask(cli.capture.hold.as_deref()));
    let script = crate::app::args::input_script(cli.input_script.as_deref())?;
    for tick in 0..cli.capture.ticks {
        trace.frames.push(frame_of(&race, dt));
        held.advance(
            script.as_ref(),
            button_mask(cli.capture.press.as_deref()),
            button_mask(cli.capture.hold.as_deref()),
            tick,
        );
        // One scripted pilot, in whichever slot the world says a person
        // flies - slot 0 for every headless run there is. A script with a
        // second pilot in it would fill a second entry here and nothing
        // downstream would change.
        let mut inputs = oag_gameplay::PlayerInputs::none();
        inputs.set(race.core.sim.world.primary_slot(), held.snapshot());
        race.tick(&inputs);
    }
    if let (Some(age), None) = (cli.pose_draw.pose_boost, warmed_boost) {
        race.force_boost_state(age, cli.pose_draw.pose_intensity, cli.pose_draw.pose_speed);
    }
    if let Some(pose) = start_pose {
        pose.restore(&mut race);
    }
    if let Some(lean) = pose_lean(cli)? {
        lean.apply(&mut race);
    }
    trace.frames.push(frame_of(&race, dt));

    let csv = trace.to_csv();
    std::fs::write(path, &csv)
        .with_context(|| format!("writing {} for --trace-out", path.display()))?;
    println!(
        "trace: {} row(s), {} column(s) -> {}",
        trace.len(),
        trace.columns().len(),
        path.display()
    );
    Ok(())
}

/// `--field-warmup`: each craft's captured velocity out of `--field-from`, when both are given.
fn field_warmup_velocities(cli: &Cli) -> Result<Option<Vec<oag_core::math::Vec3>>> {
    match (
        cli.placement.field_warmup,
        cli.placement.field_from.as_deref(),
    ) {
        (true, Some(path)) => Ok(Some(super::pose::field_from_csv(path)?.velocities()?)),
        _ => Ok(None),
    }
}

/// `--field-from`'s recorded lean and roll phase per opponent, empty without the flag.
fn field_lean(cli: &Cli) -> Result<Vec<Option<crate::race_capture::pose_lean::PoseLean>>> {
    match cli.placement.field_from.as_deref() {
        Some(path) => Ok(super::pose::field_from_csv(path)?.leans()),
        None => Ok(Vec::new()),
    }
}

/// `--pose-spark`: the contact sparks a posed capture throws before its frame.
fn pose_sparks(cli: &Cli) -> Result<Vec<oag_raceplay::ContactSeed>> {
    cli.placement
        .pose_spark
        .iter()
        .map(|text| {
            let parts: Vec<&str> = text.split(':').collect();
            anyhow::ensure!(
                (3..=5).contains(&parts.len()),
                "--pose-spark {text:?} is not SLOT:NODE:AGE[:SEVERITY[:nodamage]]"
            );
            Ok(oag_raceplay::ContactSeed {
                slot: parts[0].parse()?,
                node: parts[1].parse()?,
                age: parts[2].parse()?,
                severity: match parts.get(3) {
                    Some(severity) => severity.parse()?,
                    None => oag_raceplay::HIT_SPARK_SEVERITY,
                },
                trigger: match parts.get(4) {
                    Some(&"nodamage") => oag_title::Trigger::CollisionSparkNoDamage,
                    Some(other) => {
                        anyhow::bail!("--pose-spark {text:?}: {other:?} is not `nodamage`")
                    }
                    None => oag_title::Trigger::HitSpark,
                },
            })
        })
        .collect()
}

/// `--pose-lean`: the lean and roll phase of the row `--pose-from` poses from.
fn pose_lean(cli: &Cli) -> Result<Option<crate::race_capture::pose_lean::PoseLean>> {
    match (cli.pose_draw.pose_lean, &cli.placement.pose_from) {
        (true, Some(path)) => Ok(Some(crate::race_capture::pose_lean::PoseLean::from_trace(
            path,
            cli.capture_view.pose_tick,
        )?)),
        _ => Ok(None),
    }
}

/// `--pose-flaps`: the two air brake levels of the row `--pose-from` poses from.
fn pose_flaps(cli: &Cli) -> Result<Option<crate::race_capture::pose_flaps::PoseFlaps>> {
    match (cli.pose_draw.pose_flaps, &cli.placement.pose_from) {
        (true, Some(path)) => Ok(Some(
            crate::race_capture::pose_flaps::PoseFlaps::from_trace(
                path,
                cli.capture_view.pose_tick,
            )?,
        )),
        _ => Ok(None),
    }
}

/// How a `--race` run was reached beyond its options: a server's race, or a shot to remake.
#[derive(Default)]
pub(crate) struct RaceRoute {
    pub(crate) net: Option<Box<crate::net_play::NetPlay>>,
    pub(crate) restage: Option<std::sync::Arc<oag_replay::ShotRecord>>,
    /// With `restage`: the motion blur the shot was averaged from.
    pub(crate) blurred: Option<crate::shot_meta::Blurred>,
}

/// Loads a track and a ship and either captures one frame or opens a window.
///
/// **The settings apply here too**, even though this route never opens a menu
/// to change them with. It used to take only the aspect, which left a window
/// opened with `--race` ignoring the window size, the render scale and the
/// performance overlay that the same file was setting for every other route -
/// and the overlay is most wanted exactly here, where a track is on screen.
/// Nothing on this path writes the file back.
///
/// **Returns the window's app rather than running it**, so the frame this function needs for the
/// load, a capture's options and the app itself (about 530 KB) is gone before the event loop starts
/// (`crate::app::Launch`; `docs/tools/android.md`, "The stack").
/// What a capture's scene is built with, read before the load so it can ask for the scene's
/// pipelines: the source's render profile under the command line's overrides, as the capture
/// resolves it after the load, and the capture's own target format.
fn capture_scene_target(
    cli: &Cli,
    settings: &settings::Settings,
    options: &race::Options,
    anisotropy: Anisotropy,
) -> race::SceneTarget {
    let mut profile = crate::water_setting::profile_for_source(settings, &options.source)
        .cloned()
        .unwrap_or_default();
    cli.apply_render_overrides(&mut profile, None);
    race::SceneTarget {
        format: crate::race_capture::gpu::CAPTURE_FORMAT,
        msaa: profile.msaa,
        anisotropy,
        scenery_sort: profile.scenery_sort,
        kept: None,
    }
}

#[inline(never)]
pub(crate) fn race_launch(
    cli: &Cli,
    mut options: race::Options,
    settings: &settings::Settings,
    anisotropy: Anisotropy,
    mut audio: oag_sound::Audio,
    music_discs: oag_sound::MusicDiscs,
    route: RaceRoute,
) -> Result<crate::app::Launch> {
    let RaceRoute {
        net,
        restage,
        blurred,
    } = route;
    options.water = crate::water_setting::for_source(settings, &options.source);
    // Opening the source to find its profile costs a disc read: only when a row has no flag.
    let needs_profile = cli.render.shadow_resolution.is_none()
        || cli.render.circuit_lighting.is_none()
        || cli.render.reflection_resolution.is_none()
        || cli.render.bloom.is_none()
        || cli.render.scene_precision.is_none();
    let source_profile = needs_profile
        .then(|| crate::water_setting::profile_for_source(settings, &options.source))
        .flatten();
    options.shadow_resolution = cli.render.shadow_resolution.unwrap_or_else(|| {
        source_profile.map_or_else(Default::default, |profile| profile.shadow_resolution)
    });
    options.circuit_lighting = cli.render.circuit_lighting.unwrap_or_else(|| {
        source_profile.map_or_else(Default::default, |profile| profile.circuit_lighting)
    });
    options.reflection_resolution = cli.render.reflection_resolution.unwrap_or_else(|| {
        source_profile.map_or_else(Default::default, |profile| profile.reflection_resolution)
    });
    options.bloom = cli
        .render
        .bloom
        .unwrap_or_else(|| source_profile.map_or_else(Default::default, |profile| profile.bloom));
    options.scene_precision = cli.render.scene_precision.unwrap_or_else(|| {
        source_profile.map_or_else(Default::default, |profile| profile.scene_precision)
    });
    // `--event` resolves a Wipeout 2048 campaign event onto `options` before
    // loading - see `race::load_event`'s own doc comment for what it
    // overrides and why this is a second entry point rather than a new
    // `race::Options` field.
    //
    // **A screenshot opens its device first**, so the load can upload each
    // texture as it decodes it instead of holding every one for the scene -
    // `race::TextureSink`. The trace and `--dry-run` routes build no scene,
    // and the window's own device does not exist yet on the windowed route.
    let gpu = (cli.screenshot.is_some() && cli.trace_out.is_none() && !cli.diagnostics.dry_run)
        .then(|| crate::race_capture::gpu::CaptureGpu::request(&settings.graphics.renderer))
        .transpose()?;
    oag_assets::load_trace::begin("race load (headless)");
    let _trace = oag_assets::load_trace::join();
    let loaded = {
        let sink = gpu.as_ref().map(|gpu| {
            gpu.texture_sink(Some(capture_scene_target(
                cli, settings, &options, anisotropy,
            )))
        });
        let _scope = race::TextureSink::open_if(sink.as_ref());
        match &cli.race_setup.event {
            Some(name) => race::load_event(&options, name)?,
            None => race::load(&options)?,
        }
    };
    oag_raceplay::loader_log::lines(&loaded.report);
    oag_assets::load_trace::end_phase();
    if gpu.is_none() {
        oag_assets::load_trace::finish();
    }

    if cli.diagnostics.dry_run {
        return Ok(crate::app::Launch::Done);
    }

    let scheme = resolve_scheme(cli, settings);

    if let Some(path) = cli.trace_out.clone() {
        write_trace(loaded, cli, scheme, &path)?;
        return audio.finish().map(|()| crate::app::Launch::Done);
    }

    if let Some(path) = cli.screenshot.clone() {
        // Same reasoning as the front end's own capture branch: no window to
        // stay in step with, but the music has to be running before
        // `crate::race_capture::capture`'s first tick. The race playlist rather than
        // `start_music`, so `--race` plays the same music a race launched from
        // the menus does - there is no menu voice here to switch away from,
        // so this simply starts the list at its first (or resumed) track.
        oag_assets::load_trace::phase("race music");
        crate::sound::hold_race_song(&mut audio, loaded.title);
        audio.start_race_music(
            &music_discs,
            settings.music_source(Some(loaded.title)),
            &oag_source::cache::default_audio_cache_dir(),
        );
        // The song lands on the tick the worker finishes, which a loop running faster than the
        // disc reads would otherwise spend on the whole capture: wait for it, as a dump already
        // does, so the music (and the now-playing marquee that follows it) is a function of the
        // tick count on every backend, `--no-audio` included.
        audio.settle_music();
        // **The title's own profile**, which this leg used to have no way to
        // reach: `race::load` resolves the title to pick a default track and
        // team, and since it carries that out in `Loaded::title` there is
        // something to key `settings.render_profiles` on. Falls back to the
        // default for a title with no table entry, exactly as
        // `Session::render_profile` does.
        //
        // **The four CLI overrides are re-applied on top**, and forgetting them
        // is a bug this carried: `app.rs` applies them by walking
        // `settings.render_profiles`, which this profile was not in - so every
        // one of them was silently discarded on a headless capture, and `just
        // compare-upscalers` produced three byte-identical images while
        // reporting nothing wrong. See `Cli::apply_render_overrides`.
        let mut render_profile = settings
            .render_profiles
            .get(&settings::profile_key(loaded.title, loaded.platform))
            .cloned()
            .unwrap_or_default();
        let render_scale = match cli.render.render_scale {
            Some(percent) => Some(
                oag_display::display::Scale::try_from(percent)
                    .map_err(|why| anyhow::anyhow!("--render-scale {percent}: {why}"))?,
            ),
            None => None,
        };
        cli.apply_render_overrides(&mut render_profile, render_scale);
        // The same key `crate::app::stage::build_race_stage` resolves for a real
        // session - see `oag_records::Key::track`'s own doc for why the
        // fallback order matters - read here only to look a row up, never to
        // write one back. See `crate::race_capture::CaptureOptions::previous_best`'s own doc
        // for why this capture never calls `crate::records::save`.
        let (key, previous_best, previous_event) =
            crate::race_capture::stored_rows(&loaded, options.track.as_deref());
        let ghost = race::GhostCapture {
            race: cli.ghost.ghost.clone(),
            record: cli.ghost.record_ghost.clone().map(|path| {
                let team = loaded.liveries.first().map_or("", |l| l.team.as_str());
                let mut header = crate::ghosts::header(&key, team, loaded.setup.seed);
                header.options = race::Launch {
                    scheme,
                    difficulty: loaded.setup.difficulty,
                    autopilot: cli.driver.autopilot,
                    pilot_assist: cli.driver.pilot_assist.unwrap_or_default(),
                    original_ai: None,
                    zone_target: None,
                    campaign_skill: None,
                    skill_level: None,
                }
                .to_table();
                (path, header)
            }),
        };
        let title = loaded.title;
        let hud_art = title
            .hud_ps2
            .filter(|_| cli.render.hud_50hz && loaded.platform == oag_title::Platform::Ps2)
            .map(|hud| hud.art_50hz);
        crate::race_capture::capture(
            loaded,
            &crate::race_capture::CaptureOptions {
                shot: crate::shot_meta::Context {
                    restage,
                    render: crate::shot_meta::render_table(&render_profile),
                    picture: cli
                        .capture_view
                        .picture
                        .as_deref()
                        .map(crate::shot_meta::Picture::from_flag)
                        .transpose()
                        .map_err(|why| anyhow::anyhow!("--picture: {why}"))?,
                    blurred,
                    no_hud: cli.capture_view.no_hud,
                },
                gpu,
                give: give_weapon(cli.give())?,
                give_once: cli.give_once(),
                autopilot: cli.driver.autopilot,
                demo: cli.demo.mode().is_some(),
                wallpaper: cli.demo.mode() == Some(true),
                pilot_assist: cli.driver.pilot_assist.unwrap_or_default(),
                autopilot_pilot: autopilot_pilot(cli.driver.autopilot_pilot.as_deref())?,
                autopilot_skill: cli.driver.autopilot_skill,
                ai_choice: cli.driver.ai.unwrap_or_default(),
                players: cli.driver.people(),
                window_layout: cli.driver.window_layout()?,
                cut: cli.driver.cut(),
                force_shake: crate::app::args::force_shake(cli.race_run.force_shake.as_deref())?,
                force_boost_kick: crate::app::args::force_boost_kick(
                    cli.race_run.force_boost_kick.as_deref(),
                )?,
                intro_ticks: cli.intro.intro_ticks,
                music_discs: music_discs.clone(),
                force_wreck: crate::app::args::force_at_slot(
                    cli.wreck.force_wreck.as_deref(),
                    "wreck",
                )?,
                force_hit: crate::app::args::force_at_slot(cli.wreck.force_hit.as_deref(), "hit")?,
                force_absorb: crate::app::args::force_at_slot(
                    cli.wreck.force_absorb.as_deref(),
                    "absorb",
                )?,
                force_detonator_score: crate::app::args::force_at_slot(
                    cli.wreck.force_detonator_score.as_deref(),
                    "Detonator score",
                )?
                .map(|(tick, score)| (tick, i32::try_from(score).unwrap_or(i32::MAX))),
                force_wall_slide: crate::app::args::force_at_slot(
                    cli.wreck.force_wall_slide.as_deref(),
                    "wall slide",
                )?,
                force_leach_lock: crate::app::args::force_at_slot(
                    cli.wreck.force_leach_lock.as_deref(),
                    "LeachBeam lock",
                )?,
                leach_path: crate::app::args::leach_path(cli.wreck.leach_path.as_deref())?,
                force_shot_at: crate::app::args::shot_at(cli.force_shot_at())?,
                force_bomb_trip: crate::app::args::force_at_slot(
                    cli.wreck.force_bomb_trip.as_deref(),
                    "Bomb trip",
                )?,
                force_missile_hit: crate::app::args::force_at_slot(
                    cli.wreck.force_missile_hit.as_deref(),
                    "Missile hit",
                )?,
                force_rocket_hit: crate::app::args::force_at_slot(
                    cli.wreck.force_rocket_hit.as_deref(),
                    "Rocket hit",
                )?,
                force_rocket_hit_velocity: crate::app::args::velocity(
                    cli.force_rocket_hit_velocity(),
                )?,
                force_rocket_hit_at: crate::app::args::rocket_hits_at(cli.force_rocket_hit_at())?,
                force_quake: crate::app::args::force_at_slot(
                    cli.wreck.force_quake.as_deref(),
                    "Quake",
                )?,
                net: net.map(std::rc::Rc::from),
                net_overlay: cli.overlay
                    || settings.graphics.perf_overlay == oag_present::perf::Overlay::Dev,
                remote_correction: crate::app::args::remote_correction(
                    cli.wreck.force_remote_correction.as_deref(),
                    !cli.wreck.no_correction_smoothing,
                )?,
                no_weapon_lights: cli.wreck.no_weapon_lights,
                stage_seed: cli.wreck.stage_seed,
                force_shield: crate::app::args::force_shield(&cli.wreck.force_shield)?,
                medals: crate::race_capture::tick::Medals {
                    forced: crate::app::args::force_medal(&cli.wreck.force_medal)?,
                    cell: crate::app::args::campaign_cell(
                        &options,
                        title,
                        cli.wreck.campaign_cell.as_deref(),
                    )?,
                    counting_modes: title.campaign.counting_modes,
                    ..Default::default()
                },
                path,
                ticks: cli.capture.ticks,
                held: button_mask(cli.capture.hold.as_deref()),
                pressed: button_mask(cli.capture.press.as_deref()),
                input_script: crate::app::args::input_script(cli.input_script.as_deref())?,
                scheme,
                size: parse_size(&cli.capture.size)?,
                log_every: cli.race_run.log_every,
                aspect: settings.display.aspect,
                anisotropy,
                renderer: settings.graphics.renderer.clone(),
                fov: settings.graphics.fov,
                frustum_culling: settings.graphics.frustum_culling,
                mod_shaders: settings.graphics.mod_shaders,
                pvs_culling: cli.render.pvs.unwrap_or(settings.graphics.pvs_culling),
                anim_seconds: cli.anim_seconds,
                boost_fov_kick: settings.graphics.boost_fov_kick,
                camera_view: cli.camera_view.unwrap_or(settings.graphics.camera_view),
                chase_camera: cli.chase_camera.unwrap_or(settings.graphics.chase_camera),
                look_back: cli.look_back,
                msaa: render_profile.msaa,
                motion_blur: render_profile.motion_blur,
                motion_blur_resolution: render_profile.motion_blur_resolution,
                bloom: render_profile.bloom,
                glow_offset: render_profile.glow_offset,
                hud_scale: settings.graphics.hud_scale,
                hud_rows: settings.graphics.hud_rows(),
                dynamic_hud: settings.display.dynamic_hud,
                ghost_visible: settings.display.ghost_ship_shown(title),
                tags: settings.display.tag_settings(title),
                player: settings.player.clone(),
                shadows: render_profile.shadows,
                model_detail: render_profile.model_detail,
                texture_detail: render_profile.texture_detail,
                trail_order: render_profile.trail_order,
                scenery_sort: render_profile.scenery_sort,
                trail_length: render_profile.trail_length,
                weather: render_profile.weather,
                hull_shake: !cli.render.no_hull_shake,
                hud_text_rows_down: cli.render.hud_text_rows_down,
                hud_art,
                camera_jitter: cli.render.camera_jitter,
                draw_alpha: cli.render.draw_alpha,
                pose_boost: cli.pose_draw.pose_boost,
                pose_intensity: cli.pose_draw.pose_intensity,
                pose_speed: cli.pose_draw.pose_speed,
                pose_hold: crate::race_capture::pose_hold::Hold::from_flags(
                    cli.pose_draw.pose_hold,
                    cli.pose_draw.pose_hold_ticks,
                ),
                pose_launch: crate::app::args::pose_launch(cli.pose_hold_launch())?,
                pose_lean: pose_lean(cli)?,
                pose_flaps: pose_flaps(cli)?,
                weather_pin: cli.weather.pin()?,
                stow_grid_flaps: cli.pose_draw.no_grid_flaps
                    || cli.placement.pose_from.is_some()
                    || cli.placement.field_from.is_some()
                    || cli.placement.pose.is_some(),
                light_engine_glows: cli.capture.ticks == 0
                    && (cli.placement.pose_from.is_some()
                        || cli.placement.field_from.is_some()
                        || cli.placement.pose.is_some()),
                field_lean: field_lean(cli)?,
                field_warmup: field_warmup_velocities(cli)?,
                detonator_mines: cli.detonator.mines.as_ref().map(|m| m.0.clone()),
                detonator_mine_envelopes: cli
                    .detonator
                    .mine_envelopes
                    .as_ref()
                    .map(|m| m.0.clone()),
                detonator_mine_ages: cli.detonator.mine_ages.as_ref().map(|m| m.0.clone()),
                detonator_mine_volumes: cli.detonator.mine_volumes.as_ref().map(|m| m.0.clone()),
                detonator_bomb: cli.detonator.bomb,
                detonator_emp_charge: cli.detonator.emp_charge,
                detonator_gauge_speed: cli.detonator.gauge_speed,
                pose_sparks: pose_sparks(cli)?,
                // A photo is drawn through the presentation chain, at the output's size and
                // before the grade, as the session reads it back: no brightness, gamma or
                // screen filter of the machine it is drawn on.
                presented: (cli.capture.presented || cli.capture_view.photo_profile).then_some(
                    crate::race_capture::Presented {
                        render_scale: render_profile.render_scale,
                        presentation: oag_present::upscale::Presentation {
                            reconstruction: render_profile.reconstruction,
                            sharpness: render_profile.upscale_sharpness.stops(),
                            brightness: if cli.capture_view.photo_profile {
                                Default::default()
                            } else {
                                settings.display.brightness
                            },
                            gamma: if cli.capture_view.photo_profile {
                                Default::default()
                            } else {
                                settings.display.gamma
                            },
                        },
                    },
                ),
                zone_feed: crate::race_capture::spectrum::ZoneFeed::from_flags(
                    cli.race_debug.zone_spectrum_test,
                    cli.race_debug.zone_bands,
                    cli.race_debug.zone_bands_raw,
                ),
                touch_demo: cli
                    .intro
                    .touch_overlay
                    .as_deref()
                    .map(crate::touch_controls::Demo::parse)
                    .transpose()
                    .map_err(anyhow::Error::msg)?,
                previous_best,
                previous_event,
                ghost,
                // Resolved here rather than in `crate::race_capture::capture`, which has no
                // config directory in hand: the same catalogue the window
                // reads, so a `--presented` capture shows the same preset.
                screen_filter: if cli.capture_view.photo_profile {
                    None
                } else {
                    crate::screen::Catalogue::load(crate::screen::Catalogue::directory())
                        .get(&render_profile.screen_filter)
                        .cloned()
                },
                screen_filter_strength: render_profile.screen_filter_strength,
            },
            &mut audio,
        )?;
        return audio.finish().map(|()| crate::app::Launch::Done);
    }

    let hint_strings = strings::project_table(settings.language.as_deref());
    println!(
        "\n{}{}",
        hints::race_keys(&hint_strings),
        hints::esc_quits(&hint_strings)
    );

    let give = give_weapon(cli.give())?;

    // Read before `loaded` is moved into the app below.
    let race_title = loaded.title;
    let race_platform = loaded.platform;
    let app = App {
        pvs_culling: cli.render.pvs,
        camera_jitter: cli.render.camera_jitter,
        boot_shell: None,
        media: None,
        boot_overlay: false,
        pick_language: false,
        boot_notice: false,
        // `--race` never shows the loading screen, so there is no
        // transition to time.
        measure_race_load: None,
        demo: None,
        demo_limit: None,
        benchmark: None,
        benchmark_ticks: None,
        replay_png: None,
        give,
        // A network race starts on the server's clock: no flyby to wait through.
        no_intro: cli.intro.no_intro || net.is_some(),
        original_menu: cli.original_menu,
        dev: cli.session_dev()?,
        net,
        net_bot: cli.net.net_bot,
        host_aids: cli.net.host_aids(),
        lobby: Default::default(),
        prompt_style: cli
            .menu_args
            .prompt_style
            .as_deref()
            .and_then(oag_input::prompt::PromptStyle::from_name),
        autopilot: cli.driver.autopilot,
        autopilot_pilot: autopilot_pilot(cli.driver.autopilot_pilot.as_deref())?,
        autopilot_skill: cli.driver.autopilot_skill,
        ai_choice: cli.driver.ai.unwrap_or_default(),
        players: cli.driver.people(),
        window_layout: cli.driver.window_layout()?,
        windows_fullscreen: cli.driver.windows_fullscreen,
        split_cut: cli.driver.cut(),
        anim_seconds: cli.anim_seconds,
        race: Some(Box::new(loaded)),
        race_options: Some(options),
        trace: cli.diagnostics.trace,
        log_every: cli.race_run.log_every,
        anisotropy,
        scheme,
        settings: settings.clone(),
        // `--race` opens a window straight onto a track: no front end, so no
        // font and no sprite sheet, so no menu tree and no circuit list. The
        // settings still apply, they just cannot be changed from here - which
        // is what makes escape quit on this route rather than back out.
        shell: None,
        // **What makes the sentence above true.** `Session::render_profile`
        // keys on the shell's title, and with no shell it fell all the way to
        // `RenderProfile::default()` - so this route ignored the render scale,
        // the reconstruction, the MSAA level, the motion blur *and* every CLI
        // flag that overrides them, silently. Measured before the fix:
        // `--render-scale 100` and `--render-scale 200` both gave a 0.80 ms
        // scene pass and zero FSR 3.1 chain readings.
        race_title: Some(race_title),
        race_platform: Some(race_platform),
        audio: Some(audio),
        music_discs,
        // `--race` says up front that it ignores `--prefetch` - that converts
        // the front end's movies and sounds, which a race never opens - so
        // there is nothing to wait on here and no loading screen to wait with.
        prefetch: None,
        // Nor anything to draw one with: this route never opens the archives
        // the tips and the glow strip come out of.
        loading_assets: loading::Assets::default(),
        // `--race` names its own source and is refused alongside `--launcher`,
        // so there is nothing here to choose and nothing left to prepare.
        launcher: None,
        pending: None,
        state: None,
        suspended: false,
        occluded: false,
    };
    Ok(crate::app::Launch::Window(Box::new(
        crate::app::Windowed::new(app),
    )))
}

#[cfg(test)]
mod tests;

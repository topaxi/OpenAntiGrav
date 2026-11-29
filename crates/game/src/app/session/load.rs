//! Getting a run under way: the prefetch worker, the loading screen's own
//! progress, and the handoff into a race.

use anyhow::Result;
use log::{debug, error, info, warn};

use crate::render::VideoFormat;
use crate::{boot, loading, movie, prefetch, records};
use oag_raceplay as race;
use oag_ui::frontend::EarnedTier;
use oag_ui::strings;

use crate::app::hints;
use crate::app::loading_stage::RaceBuildError;
use crate::app::stage::Stage;

use super::menus::combine_variant;
use super::{BackdropShape, Session};

impl Session {
    /// Writes the card picture a player changed on the chooser to settings.
    pub(crate) fn keep_launcher_choice(&mut self) {
        let Stage::Launcher(stage) = self.stack.top_mut() else {
            return;
        };
        let Some((card, picture)) = stage.launcher.take_choice() else {
            return;
        };
        self.settings.launcher.pictures.insert(card, picture);
        if let Err(e) = self.save_settings() {
            warn!("cannot save the chooser's picture: {e:#}");
        }
    }

    /// Turns a picked disc image into the boot the window hands on to.
    ///
    /// The other half of `main`'s windowed route, run a few seconds later: the
    /// same [`crate::app::prepare::Pending::windowed`] call, and then the same
    /// [`Stage::loading`] the ordinary boot starts on. A launched boot and a
    /// named one are the same boot from here, which is the point of the split.
    ///
    /// **The `Pending` is dropped on success and kept on failure**, which is
    /// what lets a player whose first choice will not boot pick another: the
    /// chooser is still on screen and everything it needs is still here.
    /// [`Self::finish_loading`] takes its `Shell` up front for the opposite
    /// reason - there is nothing to go back to there.
    ///
    /// # Errors
    ///
    /// Propagates the load, which is a disc that will not open. Reporting it to
    /// the player rather than dying is the caller's business - see
    /// [`Self::frame`].
    pub(crate) fn finish_launcher(&mut self, source: &str) -> Result<()> {
        if self.pending.is_none() {
            return Ok(());
        }

        // **Dropped from the frame timer, not measured.** What follows opens
        // the archives, parses the front end and surveys every image on the
        // search path for the music - a second or so inside one frame. See the
        // `stalled` field, and the note in `Session::frame` about why a load is
        // not a frame time.
        self.stalled = true;
        info!("disc image: {source}");

        let prepared = {
            let Some(pending) = self.pending.as_ref() else {
                return Ok(());
            };
            match pending.windowed(source) {
                Ok(prepared) => prepared,
                // **Not necessarily this title's refusal.** A source that will
                // not open at all fails the same way, so
                // `finish_launcher_placeholder` re-opens it and checks the
                // title's own front end before doing anything with the pick -
                // and hands this error straight back when it is not the one
                // case this route exists for. See
                // `crate::app::session::placeholder`.
                Err(e) => return self.finish_launcher_placeholder(source, e),
            }
        };
        self.pending = None;
        self.cli_foreign_track = prepared.race_options.foreign_track.clone();
        self.race_options = Some(prepared.race_options);
        self.music_discs = prepared.music_discs;
        // The mods' tracks join a two-title race page's CUSTOM list (`docs/tools/mods.md`).
        self.custom_tracks
            .set_mod_files(&prepared.shell.custom_campaigns.tracks);
        self.shell = Some(prepared.shell);
        self.prefetch_pending = prepared.prefetch;
        let assets = prepared.loading_assets;
        self.controls.silence_motors();
        let loading = Stage::loading(
            &self.gpu,
            prepared.boot_shell,
            Some(prepared.media),
            &assets,
            self.trace,
            self.settings.language.as_deref(),
            self.settings.graphics.hud_safe_area,
        )?;
        self.stack.replace(loading, None);
        // Kept rather than dropped with the stage: the same screen goes up
        // again for every race this run launches. See `Session::loading_assets`.
        self.loading_assets = assets;
        Ok(())
    }

    /// Starts `--prefetch`, now that the boot's own movies are out of the cache.
    ///
    /// **Not before.** Both convert through `ffmpeg` into the same directory,
    /// and the boot's two reels are on the worker's list too - two processes
    /// writing one file is a corrupt cache, not a race that resolves. The
    /// ordering used to come free from `boot::load` being blocking; now that
    /// the movies run on a thread, it is this call that keeps it. Taking the
    /// options is what makes it once-only.
    pub(crate) fn start_prefetch(&mut self) {
        let Some(options) = self.prefetch_pending.take() else {
            return;
        };
        self.prefetch = Some(prefetch::Prefetch::spawn(options));
    }

    /// How far the conversion has got, right now.
    ///
    /// A run with no worker reads as finished rather than as
    /// [`prefetch::Progress::default`], which would be "nothing done of
    /// nothing" - true, but it is `finished: false`, and a loading screen shown
    /// that would never freeze or hand the window on.
    ///
    /// **A worker that has been asked for and not yet started reads as
    /// unfinished**, which is the one case the sentence above does not cover:
    /// between the window opening and [`Self::start_prefetch`] there is no
    /// handle, and reading that as "nothing to wait for" would fade the loading
    /// screen out a moment before the conversion it exists for even began.
    fn prefetch_progress(&self) -> prefetch::Progress {
        if self.prefetch_pending.is_some() {
            return prefetch::Progress::default();
        }
        self.prefetch.as_ref().map_or(
            prefetch::Progress {
                finished: true,
                ..prefetch::Progress::default()
            },
            prefetch::Prefetch::progress,
        )
    }

    /// The one snapshot the loading screen draws, over both of its waits.
    ///
    /// The screen counts whatever is converting *now*, and the two things that
    /// convert never overlap: `--prefetch` is not started until the boot's own
    /// movies are done with the cache (see the call to
    /// [`Self::start_prefetch`]), so this is a hand-off rather than a sum. While
    /// the media phase runs its counts are the ones shown; after it, the
    /// prefetch worker's own are, unchanged.
    ///
    /// **`finished` is never the media phase's to answer.** It means "the
    /// prefetch worker has nothing left to do", and the fade is gated on it
    /// *and* [`LoadingStage::media_ready`] separately - folding the two here
    /// would let a boot with no prefetch fade out while a movie was still
    /// decoding.
    pub(crate) fn loading_progress(&self) -> (loading::Phase, prefetch::Progress) {
        let progress = self.prefetch_progress();
        let Stage::Loading(stage) = self.stack.top() else {
            return (loading::Phase::Prefetch, progress);
        };
        // **Answered before the prefetch snapshot is consulted at all.** A race
        // load happens long after the boot, so `--prefetch` has usually
        // finished and its `finished: true` would fade this screen out over a
        // circuit that is still being read.
        if let Some(worker) = stage.race.as_ref() {
            return (loading::Phase::Race, worker.progress().into());
        }
        let Some(media) = stage.media.as_ref().filter(|m| !m.is_finished()) else {
            return (loading::Phase::Prefetch, progress);
        };
        let media = media.progress();
        // Every field is stated rather than taken from the prefetch snapshot:
        // while the media phase runs, none of that worker's figures describe
        // what is on screen, and `..progress` would let a later field quietly
        // arrive from the wrong phase.
        (
            loading::Phase::Media(media.step),
            prefetch::Progress {
                total: media.total,
                done: media.done,
                current: media.current,
                // Not the media phase's to report: nothing here is skipped for
                // being cached and nothing here fails - a movie that will not
                // load is a `None` and a report line, and the phase carries on.
                cached: 0,
                failed: 0,
                planning: false,
                // Never this phase's to answer either. `finished` means the
                // prefetch worker has nothing left to do, and the fade is gated
                // on it *and* `LoadingStage::media_ready` separately; a run with
                // no `--prefetch` reports `true` here from the moment it starts,
                // and letting that through would head the screen "READY" over a
                // movie that is still decoding.
                finished: false,
                load_stage: 0,
            },
        )
    }

    /// Hands the window to the front end once the loading screen's fade is out.
    ///
    /// **Also where the boot's two halves become one.** The movies have landed
    /// by now - the fade does not start until they have, see
    /// [`LoadingStage::media_ready`] - so joining here never actually waits,
    /// and `boot::assemble` is the tail of the load that could not run until
    /// the reels had been measured.
    ///
    /// Taking the `Shell` is what makes this idempotent: a second call finds
    /// `None` and does nothing, so a failed `Stage::frontend` cannot be retried
    /// once a frame for the rest of the run.
    pub(crate) fn finish_loading(&mut self) -> Result<()> {
        // The race path first, and it returns rather than falling through: a
        // race-loading stage carries no `Shell`, so the `None` below would send
        // it back with the screen still up and the circuit already read.
        if matches!(self.stack.top(), Stage::Loading(stage) if stage.race.is_some()) {
            return self.finish_race_loading();
        }
        let (shell, mut media, trace) = match self.stack.top_mut() {
            Stage::Loading(stage) if stage.screen.is_done() => {
                let Some(shell) = stage.shell.take() else {
                    return Ok(());
                };
                (shell, stage.media.take(), stage.trace)
            }
            _ => return Ok(()),
        };
        let media = media
            .as_mut()
            .map(boot::worker::MediaWorker::join)
            .unwrap_or_default();
        oag_raceplay::loader_log::lines(&media.report);
        let mut loaded = boot::assemble(shell, media);
        if self.boot_overlay {
            loaded.frontend.set_overlay(true);
        }
        // Wipeout 2048's own career, folded in once here rather than
        // threaded through `boot::load_shell`/`assemble`: this is the one
        // touch-front-end screen this build ever shows (see
        // `docs/formats/2048-frontend.md`'s "Wired" section - a race always
        // returns into this build's own menus, never back to `newFEshell`),
        // so "once at boot, from the save already loaded into
        // `self.records`" is the whole of what a player's progression needs.
        // A no-op on every title but 2048: `campaign_events()` is empty
        // everywhere else. See `oag_ui::frontend::campaign_map`'s own
        // "Progression" section.
        let title_name = records::campaign_title(loaded.title, loaded.platform);
        loaded.frontend.refresh_campaign_progress(|name| {
            self.records
                .campaign_medal(&title_name, name)
                .and_then(|row| row.best_medal)
                .map(|medal| match medal {
                    records::Medal::Gold => EarnedTier::Elite,
                    records::Medal::Silver | records::Medal::Bronze => EarnedTier::Pass,
                })
        });
        // The map opens on the event last started, as the other campaigns reopen where they
        // were left. A name the map no longer lists leaves it on its default.
        if let Some(name) = self.records.campaign_cursor(&title_name).grid {
            loaded.frontend.select_campaign_event(&name);
        }
        if let Some(race_options) = &self.race_options {
            boot::reveals2048::refresh(
                &mut loaded.frontend,
                &race_options.source,
                &self.records,
                &title_name,
            );
            boot::tiers2048::refresh_locks(
                &mut loaded.frontend,
                loaded.title,
                &race_options.source,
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
        loaded.frontend.seed_craft(
            combine_variant(
                loaded.title,
                &self.settings.race.team,
                &self.settings.race.variant,
            )
            .0,
        );
        // A language chosen on an earlier run skips the picker. Reported either
        // way: silently not asking is indistinguishable from a broken picker,
        // and silently asking again is indistinguishable from a setting that
        // did not save. Here rather than before the window, which is where it
        // used to be: the sequence this asks does not exist until the two
        // halves have met.
        match (self.pick_language, self.settings.language.as_deref()) {
            (false, Some(name)) if loaded.frontend.preselect_language(name) => {
                debug!("language {name} from settings, skipping the picker");
            }
            (false, Some(name)) => {
                warn!("this source does not offer {name:?}, so the picker is shown");
            }
            // A fresh run with no settings language yet: on HD alone, this
            // screen never presents to a player, so it must not be the one
            // this build waits on - see
            // `Frontend::skip_never_shown_picker`.
            (false, None) if loaded.frontend.skip_never_shown_picker(loaded.title) => {
                debug!(
                    "HD's own language picker never presents to a player; defaulting to English"
                );
            }
            _ => {}
        }
        oag_raceplay::loader_log::lines(&loaded.report);
        // A source with no intro reel at all - which is every PS2 source, whose
        // intro is an MPEG-2 program stream outside the archives - has no video
        // format either, and the front end draws without one.
        let video_format = loaded.movie.as_ref().and_then(VideoFormat::of);

        // Taken out of the boot before the front end takes the rest: it belongs
        // to the menus, which outlive the sequence that loaded it.
        //
        // Split in two here, and this is the last place both halves are in one
        // hand: the frames move onto a decode thread and the presentation - the
        // rate, the rectangle - stays behind, because a `Feed` deals in pixels
        // and knows nothing about where they go. `repeat: true`, which is the
        // whole difference between this movie and the intro.
        //
        // **The menu's grid, which is the source's.** This rect is drawn by
        // `MenuStage`'s own renderer, and what matters is only that the rect and
        // that renderer's `screen` uniform are in the same grid: `pillarbox_in`
        // always fills one axis of whatever it is given, so a rect built in one
        // grid and normalised against another overflows the screen on every
        // aspect.
        //
        // This was `Space::PSP` on both sides until the menus started drawing a
        // 1920x1080 source's skin at its own numbers. `open_menus` now calls
        // `set_space` with the same value read here, and `capture.rs` does the
        // same on the `--menu-page` path. Being wrong in the same direction in
        // all three places is what kept the PS2's 640x448 mismatch invisible for
        // as long as it was.
        let space = loaded.frontend.space();
        let touch = loaded.title.front_end.and_then(|front_end| front_end.touch);
        let ship_dir = loaded.title.race.ship_dir;
        (self.backdrop, self.backdrop_shape) = match loaded.backdrop.take() {
            Some(movie) => {
                let shape = BackdropShape {
                    frame_rate: movie.frame_rate,
                    // Pillarboxed rather than stretched, because the PS2's cut is
                    // not the PSP's shape: an `.IPF` declares its own display
                    // aspect. The PSP's `.PMF` is already 480x272, so this is the
                    // full screen there and changes nothing.
                    rect: oag_display::space::pillarbox_in(space, movie.display_aspect),
                };
                let (width, height) = (movie.width, movie.height);
                // No frames is no backdrop, and then there is no shape to keep
                // either: the two are `Some` and `None` together everywhere below.
                match movie.frames {
                    Some(frames) => (
                        Some(movie::Feed::spawn(frames, true, width, height)),
                        Some(shape),
                    ),
                    None => (None, None),
                }
            }
            None => (None, None),
        };
        // Building the front end spawns the intro's decode thread and uploads a
        // sprite sheet; that is a load, and a load is not a frame time.
        self.stalled = true;
        let hull = self
            .race_options
            .as_ref()
            .zip(touch.and_then(|touch| touch.team_model_origin))
            .map(|(options, origin)| {
                crate::team_hull::TeamHull::new(
                    options.source.clone(),
                    options.dlc.clone(),
                    ship_dir,
                    origin,
                )
            });
        self.controls.silence_motors();
        let touch_front_end = loaded
            .title
            .front_end
            .is_some_and(|front_end| front_end.touch_shell().is_some());
        let hud_art = loaded.title.hud_art;
        let frontend = Stage::frontend(&self.gpu, loaded, video_format, trace, &mut self.audio)?;
        self.stack.replace(frontend, None);
        if let Stage::Frontend(stage) = self.stack.top_mut() {
            stage.team_hull = hull;
            // A touch front end (2048's) is the player's whole front end, so it takes the
            // SCREEN SIZE control and the inset itself; every other title's boot screens are
            // unmeasured at a safe area and its menus are `MenuStage`'s.
            if touch_front_end && let Some(area) = hud_art.safe_area {
                let saved = self.settings.graphics.hud_safe_area;
                stage.frontend.set_screen_size(area.value, saved);
                stage.renderer.set_inset(area.value.scale(saved));
            }
        }
        Ok(())
    }

    /// Reads this source's loading-screen assets again, for the styling now
    /// chosen.
    ///
    /// **The illustration is a decoded image**, so a styling that changed has to
    /// be fetched rather than switched to - see
    /// `oag_title::loading::FeatureStyle`, and `Session::apply_setting`, which
    /// is the only caller. A run with no source yet keeps what it has, which is
    /// the drawable default.
    ///
    /// Failures are already notes on the assets themselves and are printed the
    /// same way the boot prints them, so this cannot fail: the worst outcome is
    /// a screen with no illustration, which is what a title with no features
    /// draws anyway.
    pub(crate) fn reload_loading_assets(&mut self) {
        let Some(source) = self
            .race_options
            .as_ref()
            .map(|options| options.source.clone())
        else {
            return;
        };
        let Some(strings) = self.shell.as_ref().map(|shell| shell.strings.clone()) else {
            return;
        };
        let entries = self.shell.as_ref().and_then(|shell| shell.entries.clone());
        let assets = loading::Assets::load(
            &source,
            &strings,
            entries.as_deref(),
            crate::front_end_style::style_of(&self.settings),
        );
        oag_raceplay::loader_log::lines(&assets.notes);
        self.loading_assets = assets;
    }

    /// Puts the loading screen up and starts reading the circuit behind it.
    ///
    /// **This used to be the load itself**, on the frame thread: `self.stalled
    /// = true; let loaded = race::load(options)?;`. That call is 1.5 to 5
    /// seconds depending on the circuit and the disc, and for all of it the
    /// event loop was not pumping - so the window stopped answering the
    /// compositor and the last menu frame sat frozen on screen. The `stalled`
    /// flag was the whole of the mitigation, and all it does is stop the frame
    /// pacer counting the stall as a dropped frame.
    ///
    /// So the load goes to [`race::LoadWorker`] and the screen the original
    /// itself puts up goes over it. The hand-off to the grid is
    /// [`Self::finish_loading`], the same call that hands the boot's own screen
    /// to the front end.
    ///
    /// The window, the device and the surface are the ones already open, so
    /// this costs a thread and not a second window.
    ///
    /// # Errors
    ///
    /// Building the loading screen's own renderer, and - unreachably in
    /// practice - a run with no source yet: only the menus fire this, and there
    /// are no menus before a boot. **The circuit load's own failure is not
    /// here** any more; it arrives at [`Self::finish_loading`], where the
    /// player is put back in the menus rather than dropped out of the game.
    pub(crate) fn launch_race(&mut self) -> Result<()> {
        self.stalled = true;
        // The LAUNCH RACE row means a fresh race even when one is paused under
        // the menus (`Session::resume_race` is the way back to that one).
        self.drop_paused_race();
        // The run's own options on a relaunch, a demo or a benchmark; else the menus' options,
        // snapshotted into the run as the launch saw them (ADR-0099).
        let run = self.run.get_or_insert_default();
        let mut options = match &run.options {
            Some(options) => options.clone(),
            None => {
                let menus = self
                    .race_options
                    .clone()
                    .ok_or_else(|| anyhow::anyhow!("no disc image has been chosen yet"))?;
                run.options = Some(menus.clone());
                menus
            }
        };
        let run = &*run;
        // A fresh seed per race; `--seed` (already in the options) and a network race's server
        // seed (`NetPlay::race_options`, below) replace it.
        options.seed = Some(crate::race_seed::for_launch(options.seed));
        // A campaign cell races at its own rung, which the shield pool follows as the original
        // driver's pack shuffle does (`advance_race_build`); any other launch takes `[ai]
        // difficulty`.
        options.skill_level = campaign_skill_level(
            run.campaign_cell.is_some(),
            run.campaign_custom.as_ref().and_then(|launch| launch.level),
            run.campaign_difficulty,
        );
        let (campaign, vanilla_campaign) = (
            run.campaign_cell.is_some() || run.pending_event.is_some(),
            (run.campaign_cell.is_some() && run.campaign_custom.is_none())
                || run.pending_event.is_some(),
        );
        let options_mode = options.mode;
        let options_track = options.foreign_track.clone();
        // **Refreshed here, not trusted from whenever `race_options` was last
        // built or mutated** (boot, a two-title race page, a campaign cell launch): the
        // OPTIONS page's LANGUAGE row writes `self.settings.language` without
        // touching `race_options` at all, and every launch path funnels
        // through this one function, so this is the one place a launch
        // cannot race a value picked-then-abandoned earlier in the session.
        // See `race::Options::language`'s own doc.
        options.language = self.settings.language.clone();
        options.hud_style = self.settings.display.hud_style_choice();
        // A track file that borrows from another title's disc races as a two-title race
        // with that disc as the track source (ADR-0076 decision 13); RACE, a
        // campaign event and RACE AGAIN all launch here.
        let titles = &self.titles;
        match crate::custom_tracks::route_to_host(
            &mut options,
            |source| {
                titles
                    .iter()
                    .find(|c| c.source == source)
                    .and_then(crate::launcher::Candidate::playable)
                    .or_else(|| oag_source::title::identify(source))
            },
            || titles.clone(),
        ) {
            Ok(Some(line)) => log::info!("{line}"),
            Ok(None) => {}
            Err(why) => log::warn!("{why}"),
        }
        // A saved skin still locked draws the default. The menu launch only: `--race` and
        // `--hud-style` name a skin outright and pass, as `--unlock-all` does.
        if let Some(shell) = self.shell.as_ref() {
            options.hud_style = crate::unlock::available_hud_style(
                options.hud_style.take(),
                &self.records,
                shell.title,
            );
        }
        options.shadow_resolution = self.render_profile().shadow_resolution;
        options.scene_precision = self.render_profile().scene_precision;
        options.circuit_lighting = self.render_profile().circuit_lighting;
        options.reflection_resolution = self.render_profile().reflection_resolution;
        options.reflection_timed = Some(self.pass_stamps.is_some());
        // And for the WATER row: the profile's choice, resolved against the discs this machine has.
        if let Some(shell) = self.shell.as_ref() {
            options.water = crate::water_setting::resolve(
                self.render_profile().water,
                shell.title,
                &crate::menu_tree::disc_probe(),
            );
        }
        // The same refresh, for the BOOST ZOOM row: a race reads it when it loads.
        options.boost_zoom = self
            .settings
            .graphics
            .boost_zoom
            .then(oag_source::title::borrowed_zoom_ring);
        options.trail_hits =
            crate::launcher::trail_hits_from(self.settings.graphics.trail_hits, &self.titles);
        options.wingtip_contrails = crate::launcher::wingtip_contrails_from(
            self.settings.graphics.wingtip_contrails,
            &self.titles,
        );
        options.own_shield = self.settings.graphics.own_shield;
        options.own_rockets = self.settings.graphics.own_rockets;
        // The join screen's seats, or the seats a restart kept: the load reads a
        // title's authored two-player split HUD, so it needs the view count
        // before `split_screen::seat_for_launch` cuts the screen. See `race::Options::views`.
        // The rules modules of the mods that are on, searched again by the load worker
        // (manifests and `.wasm` alike, off this thread) so a MODS page switch counts.
        // None in an original campaign's race (README 1.2; a mod campaign's runs them) or
        // a network race (the host's race runs vanilla).
        options.campaign = campaign;
        #[cfg(feature = "extensions")]
        {
            let vanilla = vanilla_campaign || self.net.is_some();
            crate::mod_extensions::attach(
                &mut options,
                &self.settings.mods,
                &self.settings.mod_settings,
                vanilla,
            );
        }
        crate::texture_pack::attach(&mut options, &self.settings.mods);
        crate::mods::race_mods::attach(
            &mut options,
            &self.settings.mods,
            &self.settings.mod_settings,
        );
        if self.benchmark.runs_without_mods() {
            crate::benchmark::plan::without_mods(&mut options);
        }
        if !options.demo {
            self.seat_the_windows(&mut options);
        }
        options.people = 0;
        if let Some(seats) = self
            .split_lobby
            .as_ref()
            .map(oag_input::lobby::Lobby::count)
            .or_else(|| self.controls.assignment().humans())
        {
            // The grid wants the head count, whatever the windows make of the views.
            options.people = u8::try_from(seats).unwrap_or(u8::MAX);
            // With windows, the load is told what the windows' layout needs: a window each
            // shows the whole-screen HUD, which is what one view packs.
            options.views = u8::try_from(if self.screens.is_empty() {
                seats
            } else {
                crate::split_screen::views_for(&crate::split_screen::layout_for(
                    Some(&self.window_layout),
                    seats,
                    self.open_windows(),
                    self.split_cut,
                ))
            })
            .unwrap_or(u8::MAX);
        }
        // A LAN race is the host's: its circuit, ship, mode and head count replace the
        // pages', one local view (`NetPlay::race_options`).
        if let Some(net) = &self.net {
            options = net.race_options(options, &crate::mods::Mods::load(&self.settings.mods)?)?;
            // Only the circuit goes back (the build request reads it): the server's seed and
            // grid must not leak into the next local race's options.
            let run_options = self.run.as_mut().and_then(|run| run.options.as_mut());
            for stored in [self.race_options.as_mut(), run_options]
                .into_iter()
                .flatten()
            {
                stored.track.clone_from(&options.track);
            }
        }
        // The speed plans start learning on the load thread, beside the scene build, unless
        // something will change who flies which craft: a network host's race
        // (`NetPlay::begin_join`) or split seating (`split_screen::seat_for_launch`).
        // `SimRace::begin_speed_plans` at the hand-over keeps the job when the race still fits it.
        let plan_ahead = self.net.is_none()
            && self.split_lobby.is_none()
            && self.controls.assignment().humans().is_none();
        self.start_race_loading(options, options_mode, options_track, plan_ahead, false)
    }

    /// The loading screen for `options` and the worker that reads the circuit: the half of a
    /// launch that is the same for a race a player set up and a recording being watched.
    ///
    /// `options_track` is the track file the launch was asked for, before a two-title race routed it
    /// anywhere; the loading screen is its own. `over` pushes the load over what is on screen (a
    /// replay watch); else it takes the place of everything the stack holds.
    pub(crate) fn start_race_loading(
        &mut self,
        options: oag_raceplay::Options,
        options_mode: oag_race::Mode,
        options_track: Option<std::path::PathBuf>,
        plan_ahead: bool,
        over: bool,
    ) -> Result<()> {
        // The RACE page's own row for this circuit, which is the disc's
        // localised name rather than the `PI_Track` id - see
        // `oag_raceplay::catalogue::label`. `None` on a run whose source offered
        // no circuit at all, which draws no line rather than an id.
        let label = self.shell.as_ref().and_then(|shell| {
            let entry = options.track.as_deref()?;
            shell
                .tracks
                .iter()
                .find(|(track, _)| track.entry_name() == entry)
                .map(|(_, name)| name.clone())
        });
        // Taken out of the outgoing `MenuStage` before it is dropped below -
        // not the playhead, which `menu_playhead` restarts deliberately on the
        // way back, but the picture it was last drawing, so `escape` does not
        // flash black waiting for the restarted feed's first frame. See
        // `Session::held_menu_backdrop`.
        self.held_menu_backdrop = match self.stack.top_mut() {
            Stage::Menu(stage) => stage
                .backdrop
                .as_mut()
                .and_then(|backdrop| backdrop.held.take()),
            _ => None,
        };
        // Bumped before the screen is built, so the first race of a run draws
        // with 1 rather than with the same seed a capture uses.
        self.races_launched = self.races_launched.saturating_add(1);
        // The frame loop's own device: the scene is built from it, so each
        // texture goes up as it is decoded rather than waiting on the CPU for
        // every other one. See `race::TextureSink`.
        //
        // Not on the web: the load runs on a Web Worker there, and wgpu's web
        // types belong to the page's thread (docs/tools/web.md, "Threads").
        #[cfg(not(target_arch = "wasm32"))]
        let sink = Some(race::TextureSink {
            device: self.gpu.device.clone(),
            queue: self.gpu.queue.clone(),
        });
        #[cfg(target_arch = "wasm32")]
        let sink = None;
        // A campaign event the front end asked for, or the menus' own race.
        // The speed plans start learning on the load thread, beside the scene
        // build, when `plan_ahead` (nothing will change who flies which craft: not a
        // network host's race, not split seating): `SimRace::begin_speed_plans` at the
        // hand-over keeps the job when the race still fits it.
        let (card, event) = self.run.as_mut().map_or((None, None), |run| {
            (run.pending_card.take(), run.pending_event.take())
        });
        let worker = match event {
            Some(event) => race::LoadWorker::spawn_event(options, event, label, sink, plan_ahead),
            None => race::LoadWorker::spawn(options, label, sink, plan_ahead),
        };
        // Spawned alongside the circuit read, for the same reason: fetching
        // this synchronously at the hand-off used to decode a full track on
        // the frame thread, measured at 2.83s for a cold PS2 one - the whole
        // of the gap that used to open up behind the loading screen's fade.
        // `race_music_pick` hands the worker the rule for which track (the
        // listing it may need is read on the worker), and
        // `Audio::finish_race_music` (called once this stage's fade runs out)
        // applies what the worker chose. See `LoadingStage::music` and
        // `oag_sound::MusicFetchWorker`.
        self.resume_race_music();
        let music = self.audio.race_music_fetch(
            &self.music_discs,
            self.music_source(),
            &oag_source::cache::default_audio_cache_dir(),
        );
        let shell = self.shell.clone().ok_or_else(|| {
            anyhow::anyhow!("this run has no menus, so it has no font to draw with")
        })?;
        // A track file's own loading screen: its manifest's `[loading]` table, read now because
        // the screen goes up before the track is built.
        let track_loading = options_track
            .as_deref()
            .filter(|path| oag_raceplay::foreign::is_track_file(path))
            .and_then(|path| match oag_trackfile::read_loading(path) {
                Ok(loading) => loading.map(|loading| {
                    crate::loading::TrackLoading::read(
                        path.parent().unwrap_or_else(|| std::path::Path::new("")),
                        &loading,
                    )
                }),
                Err(why) => {
                    log::warn!("{}: its [loading] table: {why}", path.display());
                    None
                }
            });
        self.controls.silence_motors();
        let loading = Stage::race_loading(
            &self.gpu,
            worker,
            music,
            &shell.font,
            &shell.sprites,
            &self.loading_assets,
            self.races_launched,
            crate::loading::executable_mode(options_mode),
            self.trace,
            self.settings.language.as_deref(),
            shell.title_font.as_ref(),
            shell
                .title
                .hud_art
                .safe_area_scale(self.settings.graphics.hud_safe_area),
            track_loading.as_ref(),
            card,
        )?;
        let run = self.run.as_ref().map(|run| run.id);
        if over {
            self.stack.push(loading, run);
        } else {
            drop(self.stack.replace_all(loading, run));
        }
        Ok(())
    }

    /// Starts building the race scene as soon as the circuit's own load
    /// lands, and collects it once built - both without ever waiting.
    ///
    /// **Two fixes live here.** The first is the gap that used to sit behind
    /// the black screen: `LoadingStage::race_ready` used to mean only "the
    /// disc read is done", so the fade ran to zero opacity while the scene was
    /// still unbuilt, and only then did [`Self::finish_race_loading`] build it.
    /// `race_ready` now waits on [`LoadingStage::built_race`], so the fade
    /// cannot start until there is nothing left to build.
    ///
    /// The second is the freeze that fix left: the build itself - measured at
    /// 8.0 s for Pulse PSP in a release build, most of it wgpu turning WGSL
    /// into pipelines - ran here, inside one frame of the loading screen,
    /// which stopped the wave dead for the whole of it. It runs on a
    /// [`crate::app::race_build::BuildWorker`] now, and this only polls it, so the
    /// loading screen draws every frame until the race is ready. See
    /// `docs/architecture/race-load-transition.md`.
    ///
    /// A no-op off the loading stage and on the boot path, where there is no
    /// worker to poll, and once [`LoadingStage::built_race`] is `Some`.
    pub(crate) fn advance_race_build(&mut self) {
        // Read before the `Stage::Loading` borrow below, the same reason
        // `Session::frame` reads it before its own `match self.stack.top_mut()`:
        // both take `&self` as a whole.
        let pvs_culling = self.pvs_culling();
        let render_profile = self.render_profile();
        let ai_choice = self.ai_choice;
        let cut = self.split_cut;
        let ai_difficulty = crate::app::args::resolve_difficulty(&self.settings);
        let open_windows = self.open_windows();
        let wanted_layout = self.window_layout.clone();
        let Stage::Loading(stage) = self.stack.top_mut() else {
            return;
        };
        if stage.built_race.is_some() {
            return;
        }
        if let Some(build) = stage.build.as_mut() {
            let Some(built) = build.take() else {
                return;
            };
            stage.build = None;
            let mut result = built.stage;
            let mut join_error = None;
            if let Ok(race_stage) = &mut result {
                // A resize that landed while the build ran: the scene was
                // sized for a framebuffer that no longer exists, and
                // `Session::draw`'s own resize only reaches a scene that was
                // already in `built_race` when it happened.
                let allocation = self.framebuffer.allocation();
                if built.allocation != allocation
                    && let Some(scene) = race_stage.scene.as_mut()
                {
                    scene.resize(&self.gpu.device, self.gpu.output.config.format, allocation);
                }
                // Moved here, not copied: this is the one place a launch's run and a stage that
                // is about to become live meet (`RaceStage::run`). It leaves `self.run` empty
                // for whatever races next.
                race_stage.run = self.run.take().unwrap_or_default();
                // The benchmark: its race, timed. Nothing it does is a result or a ghost.
                if let Some(live) = self.benchmark.take_launch() {
                    race_stage.benchmark = Some(Box::new(live));
                    race_stage.result_saved = true;
                    race_stage.race.set_ghost_visible(false);
                }
                // A LAN race is the host's: its start state is what this machine proves
                // before it says it is ready, and its AI, seats and views are the server's
                // (`NetPlay::begin_join`), so none of the local launch below applies.
                if let Some(net) = &self.net {
                    let title = self.shell.as_ref().map_or("", |shell| shell.title.name);
                    if let Err(e) = net.begin_join(&mut race_stage.race, title) {
                        join_error = Some(e);
                    } else if self.settings.replay.record && crate::replays::WRITES {
                        // The confirmed run, rebuilt as the room's race (the room is in the
                        // header). Armed after `begin_join`: the tick-zero hash is the
                        // prepared state both ends proved.
                        match net.replay_options() {
                            Ok(options) => {
                                race_stage.replay_header.options = options;
                                race_stage.arm_auto_replay();
                            }
                            Err(e) => join_error = Some(e),
                        }
                    }
                } else if let Some(run) = self.demo.loading.take() {
                    // An attract demo: the race a player would have, with nobody in it. The
                    // opponents' driver is chosen while a person is still seated, then the
                    // person's slot goes to the AI too.
                    crate::ai_choice::apply(
                        &mut race_stage.race,
                        ai_choice,
                        crate::ai_choice::Source::Free(ai_difficulty),
                    );
                    // Several windows (a wallpaper on several monitors): a camera each, on
                    // craft of its own, and nobody seated.
                    if let Some(shell) = &self.shell {
                        crate::demo::hand_over(
                            &mut race_stage.race,
                            &shell.title.demo,
                            open_windows,
                        );
                    }
                    race_stage.race.core.begin_speed_plans();
                    race_stage.demo = Some(run);
                    // Never the player's best-lap ghost.
                    race_stage.race.set_ghost_visible(false);
                    // Nothing a demo does is a result.
                    race_stage.result_saved = true;
                } else if let Some(watching) = self.watching.take() {
                    // A recording: the viewer seats the race from the header and moves it; the
                    // lobby, the windows and the AI choice of a launch are not its.
                    match super::replays::open_viewer(
                        &mut self.replay_refused,
                        self.settings.language.as_deref(),
                        race_stage,
                        *watching,
                    ) {
                        Ok(active) => {
                            if let Some(differ) = &active.mods_differ {
                                self.notice = Some(super::shot_open::Notice::mods(differ));
                            }
                            self.viewer = Some(active);
                            self.shot_pending = false;
                        }
                        Err(e) => join_error = Some(e),
                    }
                } else {
                    // The join screen's players: the views, the local slots and the
                    // devices on them. Drained here, with the cell, for the same
                    // reason - this is where a launch and a live stage meet.
                    crate::split_screen::seat_for_launch(
                        &mut self.split_lobby,
                        &mut self.controls,
                        &mut race_stage.race,
                        cut,
                    );
                    // Several windows are open: deal the people across them, window 1 first, each
                    // window cutting its own seats. With one window the split is its, as ever,
                    // unless the seat assignment ran (`pane_people`): its answer says who sits in
                    // which view, which only `deal_windows` carries out.
                    if crate::split_screen::deals_the_panes(open_windows, &self.pane_people) {
                        let layout = crate::split_screen::layout_for(
                            Some(&wanted_layout),
                            race_stage.race.view_state().viewport_count(),
                            open_windows,
                            cut,
                        );
                        crate::split_screen::deal_windows(
                            &mut race_stage.race,
                            &layout,
                            &self.pane_people,
                        );
                    }
                    // Applied here, once, before the stage ever ticks - see
                    // `RunContext::campaign_ai_skill_scale`'s own doc.
                    // `oag_ai::Difficulty::tune_at_scale` is the continuous
                    // generalisation of `SimSetup::difficulty`'s own discrete
                    // `tune()`, which `race::Race::start` already ran once with
                    // whatever ambient difficulty the RACE page had selected -
                    // this overrides it with the campaign's own resolved
                    // position rather than adding to it, the same "replaces,
                    // not adds" shape `AI_ResolveSkillScale`'s own campaign
                    // branch has.
                    // The finished player's thrust reads the same scale:
                    // `AI_ResolveSkillScale` is its one source too.
                    if let Some(scale) = race_stage.run.campaign_ai_skill_scale {
                        race_stage.race.core.sim.apply_campaign_skill(scale);
                    }
                    // **Whose driver flies the opponents** (`crate::ai_choice`):
                    // the original's, in every race with opponents, unless
                    // `--ai ours`. A campaign cell brings its resolved scale (else
                    // the race's ambient `AI_ResolveSkillScale` value the load
                    // already took) and the rung the pack shuffle reads, which
                    // `CellSelection_CommitSelection` writes to the original's
                    // `g_skill_level`; a 2048 event brings its own `m_skillScale`
                    // and level and the two AI skills the ring rate follows; any
                    // other race takes its `[ai] difficulty` as the rung. A class
                    // with no tables keeps this project's driver.
                    // A mod campaign event's own AI (ADR-0077): its pilot for
                    // every opponent, and whose driver flies.
                    let custom = race_stage.run.campaign_custom.clone();
                    // The rung the load took for the shield pools, recorded so a rebuild
                    // repeats it.
                    let shield_rung = campaign_skill_level(
                        race_stage.run.campaign_cell.is_some(),
                        custom.as_ref().and_then(|c| c.level),
                        race_stage.run.campaign_difficulty,
                    );
                    if let Some(pilot) = custom.as_ref().and_then(|c| c.pilot.as_ref()) {
                        race_stage
                            .race
                            .core
                            .sim
                            .set_opponent_pilot(pilot, ai_difficulty);
                    }
                    let source = if let Some(custom) = custom.as_ref()
                        && custom.ai == crate::campaign::custom::Ai::Ours
                    {
                        None
                    } else if race_stage.run.campaign_cell.is_some() {
                        Some(crate::ai_choice::Source::Campaign {
                            skill: race_stage.run.campaign_ai_skill_scale,
                            level: campaign_level(
                                custom.as_ref().and_then(|c| c.level),
                                race_stage.run.campaign_difficulty,
                            ),
                        })
                    } else if let Some(event) = race_stage.campaign_2048_event.as_ref() {
                        Some(crate::ai_choice::Source::Event2048(event.ai))
                    } else {
                        Some(crate::ai_choice::Source::Free(ai_difficulty))
                    };
                    match source {
                        Some(source) => {
                            // What the original driver was asked goes into the header, so a
                            // rebuild of the race flies the same opponents.
                            let (_, original) = crate::ai_choice::apply_noting(
                                &mut race_stage.race,
                                ai_choice,
                                source,
                            );
                            race_stage.note_ai(original, shield_rung);
                        }
                        None => {
                            race_stage.note_ai(None, shield_rung);
                            log::info!(
                                "AI: this project's driver flies (the campaign event asks for it)"
                            );
                        }
                    }
                    // Last, once nothing else will change the race before its first
                    // tick: the speed plans are learned on a thread while the loading
                    // screen runs out, and the hand-over below waits for them, so the
                    // first tick does not (a fork's route plans cost 1.6 s on the Deck).
                    // A fork's job started on the load thread already
                    // (`plan_ahead` in `launch_race`) and is kept if it still fits.
                    race_stage.race.core.begin_speed_plans();
                    // After everything above that writes to the race, so the recording's
                    // tick-zero hash is the one a rebuild from its header must reproduce.
                    if self.settings.replay.record
                        && crate::replays::WRITES
                        && race_stage.benchmark.is_none()
                    {
                        race_stage.arm_auto_replay();
                    }
                }
            }
            if let Some(e) = join_error {
                // The run goes back to pending, so the failed load below ends it as it would any.
                if let Ok(race_stage) = &mut result {
                    self.run = Some(std::mem::take(&mut race_stage.run));
                }
                result = Err(RaceBuildError::Load(e));
            }
            if let Some(probe) = self.load_probe.as_mut() {
                probe.span("race-build thread: build_race_stage", built.build);
                probe.span("race-build thread: warm_up", built.warm_up);
            }
            stage.built_race = Some(result);
            // The reference point the other two diagnostic timestamps are read
            // against - see `Session::race_ready_at`.
            self.race_ready_at = Some(web_time::Instant::now());
            return;
        }
        let Some(worker) = stage.race.as_mut() else {
            return;
        };
        if !worker.is_finished() {
            return;
        }
        // Finished, so this join returns at once - see `LoadWorker::join`.
        let loaded = worker
            .join()
            .unwrap_or_else(|| Err(anyhow::anyhow!("the circuit's load thread would not start")));
        match loaded {
            Ok(loaded) => {
                oag_raceplay::loader_log::lines(&loaded.report);
                // The viewer's timeline starts its own race from the same setup.
                if let Some(watching) = self.watching.as_mut() {
                    watching.setup = Some((
                        loaded.setup.clone(),
                        loaded.view.clone(),
                        loaded.modules.clone(),
                    ));
                }
                let request = crate::app::race_build::Request {
                    gpu: self.gpu.handles(),
                    allocation: self.framebuffer.allocation(),
                    // The extent: this is a viewport, not an attachment size.
                    extent: self.framebuffer.extent(),
                    warm_target: self.framebuffer.view().clone(),
                    anisotropy: self.anisotropy,
                    settings: self.settings.clone(),
                    render_profile,
                    scheme: self.scheme,
                    autopilot: self.autopilot,
                    autopilot_pilot: self.autopilot_pilot,
                    autopilot_skill: self.autopilot_skill,
                    // The same options this load itself was started from: the run's, which
                    // `Session::launch_race` snapshotted, else the menus' (a watched recording).
                    track_entry: self
                        .run
                        .as_ref()
                        .and_then(|run| run.options.as_ref())
                        .or(self.race_options.as_ref())
                        .and_then(|options| options.track.clone()),
                    pvs_culling,
                    anim_seconds: self.anim_seconds,
                };
                stage.build = Some(crate::app::race_build::BuildWorker::spawn(request, loaded));
            }
            Err(e) => {
                stage.built_race = Some(Err(RaceBuildError::Load(e)));
                self.race_ready_at = Some(web_time::Instant::now());
            }
        }
    }

    /// Swaps the loading screen for the grid, once the circuit has landed and
    /// the fade has run out.
    ///
    /// The race counterpart of the front-end hand-off in [`Self::finish_loading`],
    /// and called from it rather than beside it: both are "the loading screen is
    /// done, hand the window to whatever it was covering", and having one caller
    /// is what stops a future screen being handed on twice.
    ///
    /// **The heavy work is already done by now.** [`Self::advance_race_build`]
    /// built the scene as soon as the circuit landed, long before the fade
    /// finished counting down - see [`LoadingStage::built_race`] - so this is
    /// just the swap and the same audio hand-off it always was.
    ///
    /// # Errors
    ///
    /// **Not the circuit's own load.** That failed on the frame thread before
    /// this existed, where `launch_race`'s caller reported it and left the menus
    /// up; it fails on a worker thread now, and the recovery has to be here or a
    /// bad circuit would take the window down through
    /// [`Self::finish_loading`]'s caller. So a failed load is reported and the
    /// menus are reopened, which is the same thing escaping a race does.
    ///
    /// What does propagate is reopening those menus, and a GPU pipeline that
    /// would not build - not something to carry on from, exactly as before
    /// this moved to [`Self::advance_race_build`].
    fn finish_race_loading(&mut self) -> Result<()> {
        // A LAN race starts when the host says so, with every seat loaded: the loading screen
        // stays up until then (`NetPlay::poll_start`).
        if let Some(net) = &self.net
            && matches!(self.stack.top(), Stage::Loading(stage)
                if stage.screen.is_done() && stage.built_race.as_ref().is_some_and(Result::is_ok))
        {
            match net.poll_start() {
                Ok(true) => {}
                Ok(false) => return Ok(()),
                Err(e) => {
                    error!("cannot start a race: {e:#}");
                    return self.open_menus();
                }
            }
        }
        let Some((built, music)) = (match self.stack.top_mut() {
            Stage::Loading(stage)
                if stage.screen.is_done()
                    && stage
                        .built_race
                        .as_ref()
                        .and_then(|built| built.as_ref().ok())
                        .is_none_or(|ready| ready.race.core.speed_plans_ready()) =>
            {
                stage
                    .built_race
                    .take()
                    .map(|built| (built, stage.music.take()))
            }
            _ => None,
        }) else {
            return Ok(());
        };
        let race_stage = match built {
            Ok(mut race_stage) => {
                // Begun here, at the hand-over, so no frame is drawn with the chase camera and
                // the HUD before the flyby's first tick. A race resumed from the menus
                // (`escape.rs`) is not a new one and does not come through here.
                // A recording being watched has no flyby: the viewer owns the camera from tick 0.
                if !self.no_intro
                    && self.net.is_none()
                    && self.viewer.is_none()
                    && (race_stage.demo.is_none() || self.demo_plays_intro())
                    && race_stage.race.begin_intro()
                {
                    crate::sound::prepare_intro_voice(
                        &mut self.audio,
                        &self.music_discs,
                        &race_stage.race,
                    );
                }
                race_stage
            }
            Err(RaceBuildError::Load(e)) => {
                error!("cannot start a race: {e:#}");
                // The run ends with its load: a relaunch has nothing to continue from, and its
                // snapshotted options must not stand in for the next launch's. A Tournament
                // leg's standings go with it, which would otherwise offer NEXT RACE after the
                // next unrelated race (`docs/architecture/navigation-map.md`, "A leg that will
                // not load"). What a mod campaign event replaced in the menus' options goes
                // back first.
                let origin = self.end_run().and_then(|run| run.origin);
                // A benchmark that would not load gives the player's own run back.
                self.abandon_benchmark_launch();
                // A demo that would not load ends a `--demo` chain rather than retrying it.
                if self.demo.loading.take().is_some() {
                    self.demo.cli = None;
                    self.restore_player_run();
                }
                // A recording that would not load is listed dimmed with why.
                if self.shot_pending {
                    self.shot_failed(&oag_raceplay::ModsDiffer::or_chain(&e));
                    self.watching = None;
                } else if let Some(watching) = self.watching.take() {
                    self.replay_refused
                        .insert(watching.path, crate::replays::page::refusal(&e));
                }
                // A watch pushed over a finished race pops back to it.
                if self.pop_watch(origin) {
                    return Ok(());
                }
                return self.open_menus_from(origin);
            }
            Err(RaceBuildError::Gpu(e)) => return Err(e),
        };
        // The second diagnostic timestamp - see `Session::race_ready_at`. Not
        // taken: `Session::frame` reads it again once the first race frame
        // presents.
        if let Some(ready_at) = self.race_ready_at {
            debug!(
                "race hand-off: {:?} since the scene was ready",
                ready_at.elapsed()
            );
        }
        let run = Some(race_stage.run.id);
        drop(self.stack.replace(Stage::Race(race_stage), run));
        self.race_on_screen(music);
        Ok(())
    }

    /// What a race stage just put on top of the stack takes over from what was there: the pause
    /// and photo state, the race's sound and music, the rumble and the window title. The same for
    /// a race whose load ended and a finished race's watch built without one
    /// ([`Self::watch_last_race`]). `music` is the fetch its load started, if any.
    pub(crate) fn race_on_screen(&mut self, music: Option<oag_sound::MusicFetchWorker>) {
        // Never inherited from whatever race was on screen before this one -
        // see `Session::paused`.
        self.pause = crate::pause::State::Running;
        self.photo = None;
        // The outgoing race's held voices, if this is a relaunch rather than a
        // first start. The back-out path does this too, but a race launched
        // straight from a race never passes through it - and a carried-over
        // `SfxVoices` holds a `VoiceId` into a pool the new race is about to
        // reuse. See `Audio::stop_race_sfx`.
        self.audio.stop_race_sfx();
        self.audio.enter_race_mix();
        // After the stage swap succeeds, not before: a failed launch must
        // leave the menu music playing rather than having already silenced
        // it. See `Audio::finish_race_music`.
        //
        // Timed as a diagnostic, kept from the round that found the decode
        // running here: `Audio::finish_race_music` only ever joins an
        // already-finished `MusicFetchWorker` (see `LoadingStage::race_ready`),
        // so this should now read near-instant rather than the 2.83s a cold
        // PS2 track measured before the worker existed.
        self.hold_race_song();
        if let (Stage::Race(stage), Some(title)) = (self.stack.top(), self.title_raced()) {
            crate::sound::arm_rear_low_pass(&mut self.audio, title, stage.race.track_emitters());
        }
        self.arm_rumble();
        let music_start = web_time::Instant::now();
        match music {
            Some(worker) => self.audio.finish_race_music(
                worker,
                &self.music_discs,
                self.music_source(),
                &oag_source::cache::default_audio_cache_dir(),
            ),
            // No fetch was spawned: `Audio::race_music_fetch` found the track
            // already decoded in `race_cache`, which `start_race_music` applies
            // without reading anything. Should the cache have changed since, it
            // spawns the fetch itself, still off this thread.
            None => self.audio.start_race_music(
                &self.music_discs,
                self.music_source(),
                &oag_source::cache::default_audio_cache_dir(),
            ),
        }
        debug!("race music started in {:?}", music_start.elapsed());
        self.gpu
            .output
            .window
            .set_title(&hints::race_title(&strings::project_table(
                self.settings.language.as_deref(),
            )));
    }
}

/// The integer rung a campaign cell races at: a mod event's own, else the cell's rung, else
/// Medium (**chosen, not measured**: a cell that authors none).
fn campaign_level(
    custom: Option<usize>,
    rung: Option<oag_tables::race_campaign::Difficulty>,
) -> usize {
    custom.unwrap_or_else(|| rung.map_or(1, rung_level))
}

/// The rung a launch names for the shield pools: a campaign cell's, `None` for any other
/// launch (which takes `[ai] difficulty`).
fn campaign_skill_level(
    campaign: bool,
    custom: Option<usize>,
    rung: Option<oag_tables::race_campaign::Difficulty>,
) -> Option<u8> {
    campaign.then(|| u8::try_from(campaign_level(custom, rung)).unwrap_or(u8::MAX))
}

/// A campaign rung as the original's integer `g_skill_level`: Easy `0`,
/// Medium `1`, Hard `2` (`race-campaign.md`, `CellSelection_CommitSelection`).
/// A cell with no rung reads Medium, **chosen, not measured**.
fn rung_level(rung: oag_tables::race_campaign::Difficulty) -> usize {
    match rung {
        oag_tables::race_campaign::Difficulty::Easy => 0,
        oag_tables::race_campaign::Difficulty::Medium => 1,
        oag_tables::race_campaign::Difficulty::Hard => 2,
    }
}

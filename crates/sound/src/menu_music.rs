//! The front end's music, read and decoded on its own thread.
//!
//! [`Audio::start_music`] used to read and decode the loop on the frame
//! thread, from the front end's tick: measured on the Steam Deck at 231 ms for
//! HD (13 ms for its mix tables, 218 ms to decode the MP3) and 94 ms for Pulse,
//! on a frame the 40 ms warning does not see because the stage change marks it
//! a load stall. Now the frame thread starts a [`MenuJob`] and [`Audio::tick`]
//! starts the voice the tick it lands.

use super::*;

/// The track the front end's style plays instead of the title's own, and the one sounding.
#[derive(Debug, Default)]
pub(super) struct StyleTrack {
    wanted: Option<&'static str>,
    /// What the landed loop was read from ([`Loaded::what`]).
    playing: Option<String>,
}

/// What the menu-music worker hands back.
pub(super) struct MenuLanded {
    /// HD's authored mix, when the booted title has one.
    maps: Option<hd_mix::Maps>,
    loaded: Result<Option<Loaded>>,
    /// The front end's spectrum sidecar; `Ok(None)` for a title that ships none.
    spectrum: Result<Option<oag_music::spectrum::Spectrum>>,
}

#[cfg(test)]
impl MenuLanded {
    /// A read that found `loaded` and nothing else.
    pub(super) fn of(loaded: Loaded) -> Self {
        Self {
            maps: None,
            loaded: Ok(Some(loaded)),
            spectrum: Ok(None),
        }
    }
}

/// The menu music being read, polled by [`Audio::tick`].
pub(super) struct MenuJob(oag_thread::Task<MenuLanded>);

impl std::fmt::Debug for MenuJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuJob")
            .field("finished", &self.0.is_finished())
            .finish()
    }
}

impl MenuJob {
    /// Reads the mix tables and the menu's music for `discs` in the background.
    ///
    /// Without `soundtrack` it reads the mix tables alone: no loop to decode and no spectrum.
    /// `styled` is the track of the menus' style, if it has one of its own.
    fn spawn(
        discs: MusicDiscs,
        choice: MusicSource,
        cache_dir: PathBuf,
        soundtrack: bool,
        styled: Option<&'static str>,
    ) -> Self {
        Self(oag_thread::Task::spawn("menu-music", move || {
            discs.wait_surveyed();
            let maps = match discs.booted() {
                Some(Platform::Ps3 | Platform::Vita) => discs
                    .pick(MusicSource::Auto)
                    .and_then(|(source, _)| hd_mix::read_maps(discs.library, source)),
                _ => None,
            };
            // The PS2's front-end music is a soundtrack track, so it goes through
            // `fetch_track` and is stamped with its release; the PSP's is loaded
            // unstamped, and `music_from` staying `None` is the scoping rule.
            let loaded = match discs.booted() {
                _ if !soundtrack => Ok(None),
                Some(Platform::Ps2) => {
                    race_music::fetch_track(&discs, choice, &cache_dir, MUSIC_TRACK)
                }
                _ => front_end_music(&discs, styled, &cache_dir),
            };
            let spectrum = match discs.pick(MusicSource::Auto) {
                _ if !soundtrack => Ok(None),
                Some((source, _)) if discs.booted() != Some(Platform::Ps2) => {
                    library::load_front_end_spectrum(discs.library, source)
                }
                _ => Ok(None),
            };
            MenuLanded {
                maps,
                loaded,
                spectrum,
            }
        }))
    }

    /// Takes the result, waiting natively if it is not in yet.
    pub(super) fn land(&mut self) -> MenuLanded {
        match self.0.join() {
            Some(Ok(landed)) => landed,
            Some(Err(_)) => MenuLanded {
                maps: None,
                spectrum: Ok(None),
                loaded: Err(anyhow::anyhow!("the menu music read panicked")),
            },
            None => MenuLanded {
                maps: None,
                spectrum: Ok(None),
                loaded: Err(anyhow::anyhow!("the menu music thread would not start")),
            },
        }
    }
}

impl Audio {
    /// Starts the music this source plays under the front end, looping.
    ///
    /// Not at boot: the intro reel (`LogoFMV`) carries its own sound on
    /// [`Bus::Music`], so the front end's tick loops call this once the
    /// sequence has left a movie state (`Frontend::is_playing_movie`). Callers
    /// with no sequence to wait on start it outright.
    ///
    /// The releases play different things, by the disc's doing: the PSP its own
    /// 28-second loop, the PS2 [`PS2_MUSIC_PATH`] track [`MUSIC_TRACK`], one of
    /// the sixteen. [`MusicSource`] cannot reach the PSP's;
    /// [`Self::set_music_source`] enforces it.
    ///
    /// **Reads nothing here**: a [`MenuJob`] reads and decodes it, and
    /// [`Self::tick`] starts the voice once it lands, unless a race has started
    /// meanwhile, in which case the sound is kept for
    /// [`Self::pause_race_music`].
    ///
    /// `cache_dir` is where a decoded ATRAC track lands
    /// (`oag_source::cache::default_audio_cache_dir`); the PS2 path ignores it.
    ///
    /// Never fatal: a source with no decodable music (a PSP disc in a build that
    /// links no ATRAC3+ decoder) says so in the log and plays nothing.
    pub fn start_music(&mut self, discs: &MusicDiscs, choice: MusicSource, cache_dir: &Path) {
        // Idempotent: the front end's tick loops call this every tick and track
        // no edge. See [`Self::music_attempted`].
        if self.music_attempted {
            return;
        }
        self.music_attempted = true;
        // A PS2 soundtrack track already read this run starts on the spot.
        if discs.booted() == Some(Platform::Ps2)
            && let Some((_, platform)) = discs.pick(choice)
            && let Some((_, sound)) = self.held.iter().find(|(held, _)| *held == platform)
        {
            let loaded = Loaded {
                from: Some(platform),
                sound: Arc::clone(sound),
                what: format!("{platform} soundtrack track {MUSIC_TRACK}, already read"),
                song: None,
            };
            self.apply_menu_landed(MenuLanded {
                maps: None,
                spectrum: Ok(None),
                loaded: Ok(Some(loaded)),
            });
            return;
        }
        self.menu_job = Some(MenuJob::spawn(
            discs.clone(),
            choice,
            cache_dir.to_path_buf(),
            self.soundtrack,
            self.menu_style.wanted,
        ));
        self.poll_menu_job();
        self.settle_if_dumping();
    }

    /// Names the track of the style the menus are in, or `None` for the title's own loop.
    ///
    /// Before [`Self::start_music`] it only says what that will read. Afterwards a changed
    /// track is read in the background and takes over from its start as it lands, the old one
    /// playing until then; under a race it is kept for [`Self::pause_race_music`].
    pub fn set_menu_track(
        &mut self,
        track: Option<&'static str>,
        discs: &MusicDiscs,
        choice: MusicSource,
        cache_dir: &Path,
    ) {
        if self.menu_style.wanted == track {
            return;
        }
        self.menu_style.wanted = track;
        if self.music_attempted {
            self.music_attempted = false;
            self.start_music(discs, choice, cache_dir);
        }
    }

    /// Applies [`Self::menu_job`] once it has landed; a no-op while in flight.
    pub(super) fn poll_menu_job(&mut self) {
        if !self
            .menu_job
            .as_ref()
            .is_some_and(|job| job.0.is_finished())
        {
            return;
        }
        if let Some(mut job) = self.menu_job.take() {
            self.apply_menu_landed(job.land());
        }
    }

    /// Installs HD's mix and starts the menu voice on a landed read.
    pub(super) fn apply_menu_landed(&mut self, landed: MenuLanded) {
        if let Some(maps) = landed.maps {
            self.set_hd_mix(maps);
        }
        match landed.spectrum {
            Ok(Some(spectrum)) => {
                debug!(
                    "audio: music spectrum, {} rows, {:.1} s",
                    spectrum.frames(),
                    spectrum.seconds()
                );
                self.menu_spectrum = Some(spectrum);
            }
            Ok(None) => {}
            Err(error) => warn!("audio: music spectrum not loaded, the map stays still: {error:#}"),
        }
        match landed.loaded {
            Ok(Some(loaded)) => {
                // A style whose own track no disc has plays on in the loop it had.
                if self.menu_style.playing.as_ref() == Some(&loaded.what) {
                    return;
                }
                self.menu_style.playing = Some(loaded.what.clone());
                let seconds = loaded.sound.seconds();
                // So `pause_race_music` can restart this decode without the disc or a decoder.
                self.menu_sound = Some(Arc::clone(&loaded.sound));
                if let Some(platform) = loaded.from
                    && !self.held.iter().any(|(held, _)| *held == platform)
                {
                    self.held.push((platform, Arc::clone(&loaded.sound)));
                }
                // A race that started while this was read owns the music bus;
                // `pause_race_music` starts the loop from `menu_sound` later.
                if self.race_context.is_some() || self.race_voice.is_some() {
                    debug!("audio: music {} kept for after the race", loaded.what);
                    return;
                }
                // The loop of the style before this one.
                if let Some(playing) = self.music.take() {
                    self.output.with_mixer(|mixer| mixer.stop(playing));
                }
                self.music = self
                    .output
                    .with_mixer(|mixer| mixer.play(Play::looping(loaded.sound, Bus::Music)));
                self.music_from = self.music.and(loaded.from);
                debug!("audio: music {}, {seconds:.1} s, looping", loaded.what);
            }
            Ok(None) if !self.soundtrack => {}
            Ok(None) => warn!("audio: this source carries no music this can play"),
            Err(error) => race_music::warn_no_music("no music", &error),
        }
    }

    /// The band levels of the front end's music at the moment it is sounding,
    /// or `None` with no spectrum sidecar or no music voice. An output of the
    /// music path, read each tick; never simulation state.
    #[must_use]
    pub fn music_levels(&self) -> Option<oag_music::spectrum::Levels> {
        let spectrum = self.menu_spectrum.as_ref()?;
        let voice = self.music?;
        let seconds = self.output.with_mixer(|mixer| mixer.position(voice))?;
        Some(spectrum.sample_at(seconds as f32))
    }
}

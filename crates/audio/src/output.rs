//! The device half: a real `cpal` stream, or nothing at all.
//!
//! [`Output`] owns a [`Mixer`] behind a lock and, when there is a device, the
//! stream whose callback drains it. The composition root holds one of these;
//! no gameplay crate ever sees it.
//!
//! # Why a null backend is not a test fixture
//!
//! CI has no sound card, this project's own runs are headless, and
//! `--screenshot` captures must not depend on one either. [`Output::null`] is
//! therefore a first-class mode rather than something tests reach for -
//! [`Mixer`] still advances, [`Output::render_tick`] still produces samples,
//! and only the handoff to hardware is missing. That mirrors
//! `oag_input::Controls::without_pad`, which exists for exactly the same reason.

use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(feature = "device")]
use anyhow::Result;
#[cfg(feature = "device")]
use cpal::traits::StreamTrait;
#[cfg(feature = "device")]
use log::{debug, error, info, warn};

#[cfg(all(test, feature = "device"))]
use crate::mixer::CHANNELS;
use crate::mixer::Mixer;
use crate::spectrum::{Analyzer, Spectrum};

#[cfg(feature = "device")]
mod device;
#[cfg(all(feature = "device", not(target_arch = "wasm32")))]
mod feed;
#[cfg(feature = "device")]
mod health;
#[cfg(feature = "device")]
mod render;
#[cfg(all(feature = "device", any(test, target_arch = "wasm32")))]
mod shared_ring;
#[cfg(feature = "device")]
mod tap;
#[cfg(all(feature = "device", target_arch = "wasm32"))]
mod web;
#[cfg(all(test, feature = "device", not(target_arch = "wasm32")))]
use device::*;
#[cfg(all(test, feature = "device", not(target_arch = "wasm32")))]
use feed::*;
#[cfg(feature = "device")]
pub use health::Health;
#[cfg(feature = "device")]
pub use tap::Tap;

/// What `--tap-audio` asks for: how much to record, and where to put it.
#[derive(Debug, Clone)]
pub struct TapSpec {
    /// Seconds of output to keep. The recording starts when the stream does.
    pub seconds: f32,
    pub path: std::path::PathBuf,
}

/// The rate used when there is no device to ask.
///
/// 44,100 Hz because that is what every ATRAC3+ stream on the disc is; the PS2
/// PCM archives are 48,000 and get resampled, which is the direction that costs
/// nothing.
pub const DEFAULT_SAMPLE_RATE: u32 = 44_100;

/// The least audio this project renders ahead of the device.
///
/// **60 ms, and it is a real number now rather than a request.** It used to be
/// a buffer size asked of the device, which the ALSA host honoured and the
/// PipeWire host ignored - see [`render`] for that measurement. The audio is
/// held in this crate's own ring instead, so this is how long a stall the queue
/// covers on every host, and it is also exactly how late a cue is heard.
///
/// 60 ms is three and a half frames at 60 Hz, chosen against the stalls
/// actually measured in a Wipeout HD race on the machine that reported the
/// fault: frames of 40 to 80 ms, with a callback 25 ms late behind them. It
/// does not cover the worst of those and is not meant to - past here the delay
/// on a collision starts being something a player can feel, and the honest
/// place to spend the rest is the stall.
///
/// **It is a ceiling and not a constant.** The render thread stops a chunk
/// short of it rather than filling to the brim, so a cue is heard between
/// `60 ms - CHUNK` and 60 ms after the tick that raised it - about 49 to 60 ms
/// at 48 kHz. Against what it replaced that is roughly 40 ms added: the device
/// buffer this used to rely on was 5 to 21 ms on PipeWire, and cue emission
/// already cost up to a tick on top of either.
///
/// **A caller whose loop is slower than 60 Hz should ask for more**, because
/// what matters is frames rather than milliseconds: at a 30 Hz cap this is one
/// and four fifths of a frame.
pub const MIN_BUFFER: Duration = Duration::from_millis(60);

/// A mixer, and optionally the device draining it.
pub struct Output {
    mixer: Arc<Mutex<Mixer>>,
    /// Dropping this stops the stream, so it is held even though nothing reads
    /// it. `None` is the null backend.
    #[cfg(feature = "device")]
    stream: Option<cpal::Stream>,
    /// The thread filling the ring the callback drains.
    ///
    /// Declared after [`Self::stream`] so it is dropped after it: the device
    /// stops asking first, and only then is the thread told to stop and joined.
    /// Either order is safe - a ring whose far half has gone simply stops
    /// accepting or yielding - but this one never leaves the callback reading a
    /// ring nobody is filling.
    #[cfg(feature = "device")]
    ahead: Option<render::Ahead>,
    /// The browser's stream: the ring the page's `AudioWorklet` drains, in
    /// place of [`Self::stream`], which stays `None` there. See [`web`].
    #[cfg(all(feature = "device", target_arch = "wasm32"))]
    web: Option<web::Stream>,
    sample_rate: u32,
    device: Option<String>,
    /// What the callback saw, shared with the callback itself.
    ///
    /// The mixer's own `starved` counter is the precedent: a failure the
    /// player can hear should be one a maintainer can count. Unlike `starved`
    /// this one is read by [`Output::report_health`] rather than by tests
    /// alone, because it is the only way a machine that cannot open a window
    /// learns what is happening on the machine that can.
    #[cfg(feature = "device")]
    health: Arc<Health>,
    /// The recording `--tap-audio` asked for, and where it goes.
    #[cfg(feature = "device")]
    tap: Option<(Arc<Tap>, std::path::PathBuf)>,
    /// The Zone visualiser's own input: a live spectrum of what
    /// [`Self::ahead`] is actually rendering. `Arc`'d rather than owned
    /// outright because [`render::Ahead`]'s thread writes it directly - see
    /// [`Self::spectrum`].
    spectrum: Arc<Spectrum>,
    /// The analyser a dump's [`Self::render_tick`] runs on the music it just rendered, so a
    /// run with no device publishes the same [`Self::spectrum`] the render-ahead thread does.
    /// `None` on every other backend.
    dump_analyzer: Option<Mutex<Analyzer>>,
}

/// The mixer of an [`Output`] with no device, for a host whose audio thread renders it while
/// the simulation starts and tunes the voices through the `Output`.
#[derive(Clone)]
pub struct MixerHandle(Arc<Mutex<Mixer>>);

impl std::fmt::Debug for MixerHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MixerHandle").finish_non_exhaustive()
    }
}

impl MixerHandle {
    /// Runs `f` on the mixer, holding the lock for that long: for a host that reads the voices
    /// or moves the mixer's time itself.
    pub fn with_mixer<T>(&self, f: impl FnOnce(&mut Mixer) -> T) -> T {
        f(&mut oag_thread::lock(&self.0).expect("the audio mixer lock is poisoned"))
    }

    /// Fills `out` (stereo frames) with the next audio ([`Mixer::render`]), holding the lock for
    /// that long.
    ///
    /// # Panics
    ///
    /// If a previous call panicked while holding the lock.
    pub fn render(&self, out: &mut [f32]) {
        oag_thread::lock(&self.0)
            .expect("the audio mixer lock is poisoned")
            .render(out);
    }

    /// Appends one tick's audio to `out` ([`Mixer::render_tick`]), for a host that writes its
    /// mix to a file.
    ///
    /// # Panics
    ///
    /// As [`Self::render`].
    pub fn render_tick(&self, tick_hz: u32, out: &mut Vec<f32>) -> usize {
        oag_thread::lock(&self.0)
            .expect("the audio mixer lock is poisoned")
            .render_tick(tick_hz, out)
    }
}

// `cpal::Stream` is deliberately not `Debug`, and the workspace warns on a
// missing one, so this is written out rather than derived.
impl std::fmt::Debug for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = f.debug_struct("Output");
        out.field("sample_rate", &self.sample_rate)
            .field("device", &self.device);
        #[cfg(feature = "device")]
        out.field("streaming", &self.stream.is_some())
            .field("rendering ahead", &self.ahead.is_some())
            .field("dropped", &self.health.dropped_buffers());
        out.finish()
    }
}

impl Output {
    /// A mixer with no device behind it.
    ///
    /// Never fails, which is the point: a machine with no sound card runs the
    /// game rather than refusing to start.
    #[must_use]
    pub fn null(sample_rate: u32) -> Self {
        let rate = if sample_rate == 0 {
            DEFAULT_SAMPLE_RATE
        } else {
            sample_rate
        };
        Self {
            mixer: Arc::new(Mutex::new(Mixer::new(rate))),
            #[cfg(feature = "device")]
            stream: None,
            sample_rate: rate,
            device: None,
            #[cfg(feature = "device")]
            health: Arc::new(Health::default()),
            #[cfg(feature = "device")]
            ahead: None,
            #[cfg(all(feature = "device", target_arch = "wasm32"))]
            web: None,
            #[cfg(feature = "device")]
            tap: None,
            // No render-ahead thread ever runs on the null backend, so this
            // never publishes - which is the honest reading for a machine
            // with nothing playing, not an invented level.
            spectrum: Arc::new(Spectrum::new()),
            dump_analyzer: None,
        }
    }

    /// A null mixer for a run with no device: `silent` makes it mix nothing
    /// ([`Mixer::set_silent`]), for a run no one hears and nothing reads, which still needs its
    /// voices to start and end. A dump wants the mix, so it is not silent.
    #[must_use]
    ///
    /// A mix that is kept (`silent` false) is also analysed as it is rendered, so the Zone
    /// visualiser reads the music's spectrum on a dump the way it does on a device.
    pub fn headless(sample_rate: u32, silent: bool) -> Self {
        let mut output = Self::null(sample_rate);
        output.with_mixer(|mixer| mixer.set_silent(silent));
        if !silent {
            output.dump_analyzer = Some(Mutex::new(Analyzer::new()));
        }
        output
    }

    /// Pauses or restarts the device's stream, for a window that is not on
    /// screen (Android `Suspended`, a minimised desktop window).
    ///
    /// The mixer and its render-ahead thread are untouched: the ring simply
    /// fills and the thread waits, so a voice resumes where it was rather than
    /// being cut. The null backend has no stream and does nothing. A host that
    /// cannot pause a stream is logged and left playing; that is the only
    /// failure there is.
    pub fn set_paused(&self, paused: bool) {
        #[cfg(not(feature = "device"))]
        let _ = paused;
        #[cfg(all(feature = "device", target_arch = "wasm32"))]
        if let Some(web) = &self.web {
            web.set_paused(paused);
        }
        #[cfg(feature = "device")]
        {
            let Some(stream) = &self.stream else {
                return;
            };
            let result = if paused {
                stream.pause()
            } else {
                stream.play()
            };
            if let Err(e) = result {
                warn!(
                    "audio: could not {} the stream: {e}",
                    if paused { "pause" } else { "restart" }
                );
            }
        }
    }

    /// Opens the default device, falling back to silence with a note on stdout.
    ///
    /// The same degradation the video path already takes when its decoder is
    /// missing: say what is absent, by name, and carry on.
    #[must_use]
    pub fn open_or_null(tap: Option<&TapSpec>, buffer: Duration) -> Self {
        #[cfg(not(feature = "device"))]
        {
            let _ = (tap, buffer);
            Self::null(DEFAULT_SAMPLE_RATE)
        }
        #[cfg(feature = "device")]
        match Self::open(tap, buffer) {
            Ok(output) => output,
            Err(error) => {
                warn!("audio: no output device ({error:#}); running silent");
                Self::null(DEFAULT_SAMPLE_RATE)
            }
        }
    }

    /// The rate the mixer renders at.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The device's name, or `None` when running silent.
    #[must_use]
    pub fn device_name(&self) -> Option<&str> {
        self.device.as_deref()
    }

    /// Whether a real device is attached.
    #[must_use]
    pub fn is_streaming(&self) -> bool {
        #[cfg(all(feature = "device", target_arch = "wasm32"))]
        if self.web.is_some() {
            return true;
        }
        #[cfg(feature = "device")]
        return self.stream.is_some();
        #[cfg(not(feature = "device"))]
        false
    }

    /// A live spectrum of what this output is actually playing, for the Zone
    /// visualiser.
    ///
    /// Silence on [`Output::null`] and until the render-ahead thread's first
    /// chunk - see [`Spectrum`]'s own docs for why that is the honest default
    /// rather than a gap to fill in.
    #[must_use]
    pub fn spectrum(&self) -> &Spectrum {
        &self.spectrum
    }

    /// Runs `f` against the mixer.
    ///
    /// This is how a tick starts, stops and retunes voices. It blocks against
    /// the render-ahead thread, which only ever holds the lock for one chunk;
    /// in the browser, where the page's thread may not block, it spins for
    /// that long instead ([`oag_thread::lock`]).
    ///
    /// # Panics
    ///
    /// If a previous call panicked while holding the lock.
    pub fn with_mixer<T>(&self, f: impl FnOnce(&mut Mixer) -> T) -> T {
        let mut mixer = oag_thread::lock(&self.mixer).expect("the audio mixer lock is poisoned");
        f(&mut mixer)
    }

    /// The mixer alone, shareable with a thread of the host's own.
    #[must_use]
    pub fn mixer_handle(&self) -> MixerHandle {
        MixerHandle(Arc::clone(&self.mixer))
    }

    /// Starts building the HRTF convolver on its own thread if the mixer has
    /// none and nobody is building one; it is installed when ready, and until
    /// then `headphones` sounds as the rear cue. See
    /// [`SpatialMode::Headphones`](crate::SpatialMode::Headphones).
    pub fn ensure_binaural(&self) {
        let rate = self.sample_rate;
        if !self.with_mixer(Mixer::request_binaural) {
            return;
        }
        let mixer = Arc::clone(&self.mixer);
        // Detached: the result lands in the mixer, nobody polls for it.
        let _ = oag_thread::Task::spawn("oag-binaural", move || {
            let built = crate::binaural::Binaural::new(rate)
                .inspect_err(|why| log::error!("headphones: {why:#}"))
                .ok();
            if let Ok(mut mixer) = oag_thread::lock(&mixer) {
                mixer.set_binaural(built);
            }
        });
    }

    /// Moves the mixer on one tick and keeps no samples ([`Mixer::advance_tick`]): what a null
    /// backend does each simulation tick that no dump reads. Nothing with a device attached,
    /// whose callback drains the mixer.
    pub fn advance_tick(&self, tick_hz: u32) {
        if !self.is_streaming() {
            self.with_mixer(|mixer| mixer.advance_tick(tick_hz));
        }
    }

    /// Renders one tick's audio into `out`, for the offline dump.
    ///
    /// Only meaningful on a null backend: with a device attached the callback
    /// is already draining the mixer, and pulling from it here would race the
    /// hardware for the same samples. Returns the frames written, or zero if a
    /// device is attached.
    ///
    /// # Panics
    ///
    /// If a previous call panicked while holding the lock.
    pub fn render_tick(&self, tick_hz: u32, out: &mut Vec<f32>) -> usize {
        if self.is_streaming() {
            return 0;
        }
        let sample_rate = self.sample_rate;
        self.with_mixer(|mixer| {
            let frames = mixer.render_tick(tick_hz, out);
            if let Some(analyzer) = &self.dump_analyzer {
                let mut analyzer =
                    oag_thread::lock(analyzer).expect("the dump analyser lock is poisoned");
                self.spectrum
                    .publish(analyzer.process(mixer.music_tap(), sample_rate));
                self.spectrum.publish_total(analyzer.total());
            }
            frames
        })
    }
}

#[cfg(all(test, feature = "device"))]
mod tests;

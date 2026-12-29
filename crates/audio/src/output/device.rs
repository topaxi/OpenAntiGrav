//! The device half of [`Output`]: opening a `cpal` stream (or the page's worklet), the
//! callback that copies out of the ring, and what it reports.

#[cfg(not(target_arch = "wasm32"))]
use super::feed::{Feed, Pace};
#[cfg(not(target_arch = "wasm32"))]
use super::render::Demand;
use super::*;
use crate::mixer::CHANNELS;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use anyhow::Context;
use cpal::traits::StreamTrait;
#[cfg(not(target_arch = "wasm32"))]
use cpal::traits::{DeviceTrait, HostTrait};

/// The formats to try, the device's own default first, then `i16` and `f32`.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn formats_to_try(default: cpal::SampleFormat) -> Vec<cpal::SampleFormat> {
    let mut formats = vec![default];
    for fallback in [cpal::SampleFormat::I16, cpal::SampleFormat::F32] {
        if !formats.contains(&fallback) {
            formats.push(fallback);
        }
    }
    formats
}

/// Builds the stream in the device's own default sample format and, when that
/// is refused, in the other formats a mixer can convert to.
///
/// **Some drivers advertise a default they then refuse.** Android's AAudio on a
/// Galaxy S24 reports `f32` and fails `build_output_stream` with
/// `IllegalArgument`, where the same device takes `i16`. The ring's consumer is
/// moved into the callback and lost when a build fails, so each attempt gets
/// a ring of its own and the producer of the one that worked is returned.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn build_stream(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    default: cpal::SampleFormat,
    demand: &Arc<Demand>,
    health: &Arc<Health>,
    tap: Option<&Arc<Tap>>,
) -> Result<(cpal::Stream, rtrb::Producer<f32>, cpal::SampleFormat)> {
    let mut first_error = None;
    for format in formats_to_try(default) {
        let (producer, consumer) = rtrb::RingBuffer::new(demand.capacity());
        let built = match format {
            cpal::SampleFormat::F32 => build::<f32>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::F64 => build::<f64>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::I8 => build::<i8>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::I16 => build::<i16>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::I32 => build::<i32>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::I64 => build::<i64>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::U8 => build::<u8>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::U16 => build::<u16>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::U32 => build::<u32>(device, config, consumer, demand, health, tap),
            cpal::SampleFormat::U64 => build::<u64>(device, config, consumer, demand, health, tap),
            // `SampleFormat` is `#[non_exhaustive]`, and the packed 24-bit and
            // DSD formats have no `FromSample<f32>` to convert through. Named
            // rather than silently silent.
            other => Err(anyhow::anyhow!("unsupported sample format {other}")),
        };
        match built {
            Ok(stream) => {
                if first_error.is_some() {
                    warn!("audio: the default {default} stream was refused; using {format}");
                }
                return Ok((stream, producer, format));
            }
            Err(error) => {
                let error = error.context(format!("building a {format} output stream"));
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    Err(first_error.unwrap_or_else(|| anyhow::anyhow!("no sample format to try")))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    ring: rtrb::Consumer<f32>,
    demand: &Arc<Demand>,
    health: &Arc<Health>,
    tap: Option<&Arc<Tap>>,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32> + Send + 'static,
{
    let device_channels = usize::from(config.channels).max(1);
    let sample_rate = config.sample_rate;
    let callback_demand = Arc::clone(demand);
    let callback_health = Arc::clone(health);
    let callback_tap = tap.cloned();
    let error_health = Arc::clone(health);
    let mut feed = Feed::new(ring, Arc::clone(demand), Arc::clone(health));
    let mut pace = Pace::default();

    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let frames = data.len() / device_channels;
            let burst = callback_demand.burst();
            if let Some(over) = pace.tick(Instant::now(), frames, burst, sample_rate) {
                callback_health.late(over);
            }

            // **The whole of the audio thread's work: copy.** No lock, no
            // mixing, no allocation - the render thread did all of it ahead of
            // time. See `output::render`.
            let (stereo, _) = feed.pull(frames);

            if let Some(tap) = &callback_tap {
                tap.push(stereo);
            }

            spread(stereo, data, device_channels);
        },
        move |err| stream_error(&error_health, &err),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

/// The stream's error callback. An underrun is only counted, for the health
/// line: on Android it arrives on the audio thread, where formatting a message
/// is itself a way to underrun.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn stream_error(health: &Health, err: &cpal::Error) {
    if err.kind() == cpal::ErrorKind::Xrun {
        health.underrun();
    } else {
        error!("audio: output stream error: {err}");
    }
}

/// Copies interleaved stereo into a buffer of `channels` channels, converting
/// to the device's sample type on the way.
///
/// Fewer than two channels take the left; more than two get silence in the
/// extras rather than a copy, because duplicating a stereo pair into surrounds
/// is a mix decision and not one this layer should be making quietly.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn spread<T: cpal::FromSample<f32> + cpal::Sample>(
    stereo: &[f32],
    out: &mut [T],
    channels: usize,
) {
    let silence = T::from_sample_(0.0f32);
    if channels == CHANNELS {
        let n = out.len().min(stereo.len());
        for (slot, &sample) in out[..n].iter_mut().zip(&stereo[..n]) {
            *slot = T::from_sample_(sample);
        }
        out[n..].fill(silence);
        return;
    }
    out.fill(silence);
    for (frame, chunk) in out.chunks_exact_mut(channels).enumerate() {
        let at = frame * CHANNELS;
        if at + 1 >= stereo.len() {
            break;
        }
        if channels == 1 {
            chunk[0] = T::from_sample_((stereo[at] + stereo[at + 1]) * 0.5);
        } else {
            chunk[0] = T::from_sample_(stereo[at]);
            chunk[1] = T::from_sample_(stereo[at + 1]);
        }
    }
}

impl Output {
    /// Opens the default output device.
    ///
    /// # Errors
    ///
    /// If there is no default device, its configuration cannot be read, or the
    /// stream cannot be built or started. Callers that would rather be silent
    /// than fail should use [`Output::open_or_null`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(tap: Option<&TapSpec>, buffer: Duration) -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .context("no default audio output device")?;
        // cpal 0.18 replaced `Device::name` with a richer description; the
        // name is only used for messages, so an unreadable one is not fatal.
        let name = device
            .description()
            .map_or_else(|_| "<unnamed>".to_string(), |d| d.name().to_string());
        let supported = device
            .default_output_config()
            .with_context(|| format!("reading the default output config of {name}"))?;

        let config: cpal::StreamConfig = supported.config();
        // `cpal::SampleRate` is a plain `u32` alias as of 0.18, not a newtype.
        let sample_rate = config.sample_rate;

        // **The device's own buffer, whatever it is.** This used to ask for a
        // bigger one; the ALSA host honoured that and the PipeWire host - the
        // default on every current desktop - does not, and cannot. The audio
        // that covers a stall is held in this crate's own ring instead, so
        // whatever the device asks for per callback is now nobody's problem.
        // See `output::render`.

        let mixer = Arc::new(Mutex::new(Mixer::new(sample_rate)));
        let health = Arc::new(Health::default());
        let demand = Arc::new(Demand::growing(sample_rate, buffer.max(MIN_BUFFER)));
        if let Some(spec) = tap {
            log::info!(
                "audio: recording {:.0} s of output to {}",
                spec.seconds,
                spec.path.display()
            );
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a sample count from a caller-supplied duration"
        )]
        let recording = tap.map(|spec| {
            (
                Arc::new(Tap::new(
                    (sample_rate as f32 * spec.seconds.clamp(1.0, 600.0)) as usize * CHANNELS,
                )),
                spec.path.clone(),
            )
        });

        // **The device's own sample format, not `f32`.** This built an `f32`
        // stream unconditionally until finding U1 of the 2026-08-18 review, and
        // a device whose default format is anything else - bare ALSA `hw:` is
        // routinely `i16` - failed at `build_output_stream` and, through
        // `open_or_null`, left the whole session silent on a working card. The
        // mixer still renders `f32` and the conversion happens on the way out;
        // `spread` is generic over the destination for that reason.
        let (stream, producer, format) = build_stream(
            &device,
            config,
            supported.sample_format(),
            &demand,
            &health,
            recording.as_ref().map(|(t, _)| t),
        )
        .with_context(|| format!("building an output stream on {name}"))?;

        // On AAudio the burst; elsewhere whatever the host calls one buffer.
        let buffer_frames = stream.buffer_size().ok();
        log::debug!(
            "audio: stream {sample_rate} Hz, {} channel(s), {format}, device buffer {} frame(s)",
            config.channels,
            buffer_frames.map_or_else(|| "unknown".to_string(), |n| n.to_string()),
        );
        // Only AAudio's figure is known to be a burst; another host's may be
        // the whole buffer, which would raise the latency for nothing.
        #[cfg(target_os = "android")]
        if let Some(frames) = buffer_frames {
            demand.set_burst(frames as usize);
        }

        let spectrum = Arc::new(Spectrum::new());
        // After the stream, so a device that refuses to open does not leave a
        // thread rendering into a ring nothing will ever read.
        let ahead = render::Ahead::spawn(
            Arc::clone(&mixer),
            producer,
            demand,
            sample_rate,
            Arc::clone(&spectrum),
        );

        Ok(Self {
            mixer,
            stream: Some(stream),
            ahead: Some(ahead),
            sample_rate,
            device: Some(name),
            health,
            tap: recording,
            spectrum,
            dump_analyzer: None,
        })
    }

    /// Opens the page's audio output: an `AudioWorklet` reading a ring this
    /// module renders into from a Web Worker. See [`web`].
    ///
    /// # Errors
    ///
    /// The page offers no audio (not this project's page, no `AudioContext`,
    /// or `?audio=off`), or it refused to start the worklet.
    #[cfg(target_arch = "wasm32")]
    pub fn open(tap: Option<&TapSpec>, buffer: Duration) -> Result<Self> {
        if tap.is_some() {
            warn!("audio: --tap-audio records nothing in a browser; the page's ?audiotap= does");
        }
        web::open(buffer)
    }

    /// Writes the recording once it is full, and says where it went.
    ///
    /// Called once a frame beside [`Output::report_health`]. Writing from here
    /// rather than at exit is deliberate: a run killed at the terminal still
    /// leaves the evidence behind.
    pub fn flush_tap(&self) {
        let Some((tap, path)) = &self.tap else {
            return;
        };
        if !tap.is_full() {
            return;
        }
        let Some(samples) = tap.take() else {
            return;
        };
        #[expect(clippy::cast_precision_loss, reason = "a duration for a message")]
        let seconds = samples.len() as f32 / (self.sample_rate as f32 * CHANNELS as f32);
        let wav = crate::wav::from_samples(&samples, self.sample_rate);
        match std::fs::write(path, wav) {
            Ok(()) => warn!(
                "audio: wrote {} - {seconds:.1} s of exactly what the device was handed",
                path.display()
            ),
            Err(e) => error!("audio: could not write {}: {e}", path.display()),
        }
    }

    /// What the output callback has seen, for a test or an overlay to read.
    #[must_use]
    pub fn health(&self) -> &Health {
        &self.health
    }

    /// Logs what the callback saw since the last report, if anything changed.
    ///
    /// **Called from the frame loop, never from the callback.** Formatting a
    /// message allocates, and the audio thread is the one place in this crate
    /// where an allocation is a dropout of its own; the callback therefore only
    /// ever bumps an atomic and this reads them back from a thread that can
    /// afford the sentence.
    ///
    /// The mixer's own two counters are folded in here rather than reported
    /// separately, because the useful reading is which of the five moved
    /// together - see [`Health`].
    pub fn report_health(&self) {
        if !self.health.due() {
            return;
        }
        if let Some((frames, held, base)) =
            self.ahead.as_ref().and_then(|a| a.demand().newly_raised())
        {
            let ms = |samples: usize| samples * 1000 / CHANNELS / self.sample_rate.max(1) as usize;
            info!(
                "audio: the device asks for {frames} frames at once; holding {} ms ahead instead of {} ms",
                ms(held),
                ms(base)
            );
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(web) = &self.web {
            web.observe(&self.health);
        }
        let (starved, clipped) = self.with_mixer(|mixer| (mixer.starved(), mixer.clipped()));
        self.health.report(starved, clipped);
    }
}

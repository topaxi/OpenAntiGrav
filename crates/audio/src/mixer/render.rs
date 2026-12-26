//! The per-voice loop of one render, and the advance that only moves the voices.

use super::playhead::{Closing, Playhead, Step};
use super::*;

impl Mixer {
    /// [`Self::render`] between two steps of the modulators: `out` starts at frame `from` of
    /// the buffer.
    pub(super) fn render_span(&mut self, out: &mut [f32], from: usize) {
        let master = self.master_gain * self.master_trim;
        let bus_gain = self.bus_gain;
        let bus_trim = self.bus_trim;
        let rate = f64::from(self.sample_rate);
        let spatial = self.spatial;
        let rear_occlusion = self.rear_occlusion;
        if spatial == SpatialMode::Headphones && self.binaural.is_some() {
            self.rank_hrtf_voices();
        } else {
            // Leaving `Headphones` mid-race: no voice wants the convolver, so
            // each fades out over `HRTF_CROSSFADE_FRAMES` instead of cutting.
            for voice in &mut self.voices {
                voice.hrtf_wanted = false;
            }
        }
        let binaural = &mut self.binaural;
        let music_tap = &mut self.music_tap[from..];
        let modulators = &self.modulators;
        let groups = &mut self.groups;
        for group in groups.iter_mut().filter(|g| g.open) {
            group.sum.clear();
            group.sum.resize(out.len(), 0.0);
        }

        for voice in &mut self.voices {
            if voice.held {
                continue;
            }
            let Some(sound) = voice.sound.clone() else {
                continue;
            };
            let Some(bus) = voice.bus else {
                continue;
            };
            let modulation = modulators.now(voice.modulator);
            let gain = voice.gain
                * modulation.gain
                * bus_gain[bus.index()]
                * bus_trim[bus.index()]
                * master;
            let pan = if modulation.degrees == 0 {
                voice.pan
            } else {
                let bearing = voice.bearing + modulation.degrees;
                Some(crate::spatial::pan_of_angle_folded(bearing))
            };
            // One pair for the whole buffer. The original moves a pan over a
            // ramp inside SCREAM rather than per sample, and a tick is short
            // enough that stepping it here would model an interpolator we have
            // not read.
            let channel_gain = pan.map_or([1.0; CHANNELS], crate::spatial::pan_gains);
            // A headphone voice goes through the convolver; asked for before the
            // sphere has loaded, it takes the rear cue meanwhile.
            // `Original` drops the convolver at once (it is bit-identical to a
            // mixer that never had one); `RearCue` lets a live one fade out.
            let hrtf_ready =
                spatial != SpatialMode::Original && pan.is_some() && binaural.is_some();
            let want_hrtf = spatial == SpatialMode::Headphones && hrtf_ready && voice.hrtf_wanted;
            if want_hrtf && voice.hrtf.is_none() {
                voice.hrtf = Some(Box::new(VoiceState::new()));
                if voice.heard_rear {
                    voice.hrtf_weight = 0.0;
                    voice.hrtf_warmup = LATENCY as u32;
                } else {
                    voice.hrtf_weight = 1.0;
                    voice.hrtf_warmup = 0;
                }
            }
            if !hrtf_ready {
                voice.hrtf = None;
                voice.hrtf_weight = 1.0;
            }
            let hrtf_step = 1.0 / HRTF_CROSSFADE_FRAMES as f32;
            let mut hrtf_weight = voice.hrtf_weight;
            let mut hrtf_warmup = voice.hrtf_warmup;
            let mut heard_rear = voice.heard_rear;
            // The rear cue runs whenever the voice may sound through it at all.
            let rear_active = spatial != SpatialMode::Original
                && pan.is_some()
                && (voice.hrtf.is_none() || hrtf_weight < 1.0 || !want_hrtf);
            let (rear_coeff, rear_gain) = if rear_active {
                rear_cue(voice.front, self.sample_rate)
            } else if let (SpatialMode::Original, Some(max), true) =
                (spatial, rear_occlusion, pan.is_some())
            {
                let hz = voice
                    .occlusion_hz
                    .unwrap_or_else(|| crate::spatial::rear_occlusion_cutoff(voice.front, max));
                (
                    crate::spatial::low_pass_coefficient(hz, self.sample_rate),
                    1.0,
                )
            } else {
                (1.0, 1.0)
            };
            let (side, front) = (pan.unwrap_or(0.0), voice.front);
            let step = Step::new(
                f64::from(sound.sample_rate()) / rate * f64::from(voice.pitch * modulation.rate),
            );
            let frames = sound.frames();

            let mut finished = false;
            // Counted down inside the loop so the fade is per output frame
            // rather than per buffer: a 512-frame buffer would otherwise take
            // the whole release in one step, which is the click this removes.
            let mut release = voice.release;
            let closing = Closing::new(step, frames);
            let mut delay = voice.delay;
            let into: &mut [f32] = match voice.group {
                Some(index) => &mut groups[usize::from(index)].sum,
                None => &mut *out,
            };
            // A voice at no gain only moves: nothing of it is read or mixed, and the output is
            // what mixing zeroes would give. Not with a filter or a convolver on it, whose
            // state follows the samples.
            let quiet = gain == 0.0
                && voice.hrtf.is_none()
                && rear_coeff >= 1.0
                && !(bus == Bus::Music && voice.gain != 0.0);
            let mixed = if quiet {
                let count = into.len() / CHANNELS;
                let (ended, last) = walk(
                    &mut voice.position,
                    &mut delay,
                    &mut release,
                    step,
                    frames,
                    voice.looping,
                    count,
                );
                finished = ended;
                if let Some(last) = last {
                    voice.rear_state = read(&sound, last, voice.looping);
                    heard_rear |= spatial != SpatialMode::Original && pan.is_some();
                }
                &mut [][..]
            } else if voice.hrtf.is_none()
                && rear_coeff >= 1.0
                && rear_gain == 1.0
                && bus != Bus::Music
                && sound.channels == 1
                && sound.adpcm.is_none()
                && delay == 0
                && release.is_none()
                && closing.clear_of(voice.position, step, into.len() / CHANNELS, voice.looping)
            {
                // The commonest voice, mixed by the loop below with every factor that is
                // one left out.
                let last = mix_plain(
                    into,
                    &sound.samples,
                    &mut voice.position,
                    step,
                    gain,
                    channel_gain,
                );
                voice.rear_state = [last; CHANNELS];
                heard_rear |= spatial != SpatialMode::Original && pan.is_some();
                &mut [][..]
            } else {
                into
            };
            'frames: for (at, chunk) in mixed.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
                let mut ended = false;
                'frame: {
                    let fade = match voice_gate(
                        &mut delay,
                        &mut release,
                        &mut voice.position,
                        frames,
                        voice.looping,
                    ) {
                        Gate::Waiting => continue 'frames,
                        Gate::Ended => {
                            ended = true;
                            break 'frame;
                        }
                        Gate::Sounding { fade } => fade,
                    };

                    let now = read(&sound, voice.position, voice.looping);
                    // **The closing fade, on the waveform rather than after it.** A
                    // one-shot that stops mid-signal is cut at whatever value it
                    // reached, and on Wipeout HD that is routinely most of full
                    // scale - so the last stretch of the source is ramped down
                    // instead. Ramping the *signal* rather than holding its last
                    // sample and decaying that matters: a held value ramped to zero
                    // is a unipolar pulse, which is itself a low-frequency thump,
                    // and the longer the ramp the deeper it sits. This costs the
                    // cue the level of its final few milliseconds and adds nothing.
                    let closing_fade = if voice.looping {
                        1.0
                    } else {
                        closing.level(voice.position)
                    };
                    let mut raw = [0.0; CHANNELS];
                    let mut heard = [0.0; CHANNELS];
                    for c in 0..CHANNELS {
                        let x = now[c];
                        raw[c] = x;
                        heard[c] = if rear_coeff < 1.0 {
                            let state = &mut voice.rear_state[c];
                            *state += rear_coeff * (x - *state);
                            *state
                        } else {
                            voice.rear_state[c] = x;
                            x
                        };
                    }
                    if bus == Bus::Music {
                        music_tap[at] += 0.5 * (raw[0] + raw[1]) * voice.gain * fade * closing_fade;
                    }
                    if let (Some(state), Some(bin)) = (voice.hrtf.as_deref_mut(), binaural.as_mut())
                    {
                        // A convolver entered mid-signal starts from silence; the
                        // source is faded in over the warm-up so that start is
                        // not a step the crossfade then has to hide.
                        let fade_in = 1.0 - hrtf_warmup as f32 / LATENCY as f32;
                        if hrtf_warmup > 0 {
                            hrtf_warmup -= 1;
                        } else if want_hrtf {
                            hrtf_weight = (hrtf_weight + hrtf_step).min(1.0);
                        } else {
                            hrtf_weight = (hrtf_weight - hrtf_step).max(0.0);
                        }
                        let mono = 0.5 * (raw[0] + raw[1]) * gain * fade * closing_fade * fade_in;
                        let (l, r) = state.push(bin, mono, side, front);
                        chunk[0] += l * hrtf_weight;
                        chunk[1] += r * hrtf_weight;
                        let rear_weight = 1.0 - hrtf_weight;
                        if rear_weight > 0.0 {
                            heard_rear = true;
                            for (c, sample) in chunk.iter_mut().enumerate() {
                                *sample += heard[c]
                                    * rear_gain
                                    * gain
                                    * channel_gain[c]
                                    * fade
                                    * closing_fade
                                    * rear_weight;
                            }
                        }
                    } else {
                        if spatial != SpatialMode::Original && pan.is_some() {
                            heard_rear = true;
                        }
                        for (c, sample) in chunk.iter_mut().enumerate() {
                            *sample +=
                                heard[c] * rear_gain * gain * channel_gain[c] * fade * closing_fade;
                        }
                    }
                    voice.position.advance(step);
                }
                if ended {
                    let tail = match (voice.hrtf.as_deref_mut(), binaural.as_mut()) {
                        (Some(state), Some(bin)) => state.flush(bin, side, front),
                        _ => None,
                    };
                    let Some((l, r)) = tail else {
                        finished = true;
                        break;
                    };
                    chunk[0] += l * hrtf_weight;
                    chunk[1] += r * hrtf_weight;
                }
            }

            if !finished && voice.hrtf.is_some() && hrtf_weight <= 0.0 && !want_hrtf {
                voice.hrtf = None;
                hrtf_weight = 1.0;
            }
            voice.hrtf_weight = hrtf_weight;
            voice.hrtf_warmup = hrtf_warmup;
            voice.heard_rear = heard_rear;
            if finished {
                *voice = Voice::default();
            } else {
                voice.release = release;
                voice.delay = delay;
            }
        }

        self.mix_stream(out, from);
        self.sum_groups(out);
        self.retire_groups(out.len() / CHANNELS);

        if self.limiting {
            self.limiter.process(out);
        }
        for sample in out.iter_mut() {
            if *sample < -1.0 || *sample > 1.0 {
                self.clipped += 1;
                *sample = sample.clamp(-1.0, 1.0);
            }
        }
    }

    /// Moves every voice on by `frames` output frames without mixing any of them: the same
    /// delay, release, loop and end bookkeeping as [`Self::render`] (one [`voice_gate`]), so a
    /// voice ends and frees its slot on the frame it would have been heard to.
    pub(super) fn advance_voices(&mut self, frames: usize) {
        let mut left = frames;
        while left > 0 {
            let span = self.modulators.span(left);
            self.advance_span(span);
            self.step_modulators(span);
            left -= span;
        }
    }

    fn advance_span(&mut self, frames: usize) {
        let rate = f64::from(self.sample_rate);
        for voice in &mut self.voices {
            if voice.held {
                continue;
            }
            let (Some(sound), Some(_)) = (&voice.sound, voice.bus) else {
                continue;
            };
            let step = Step::new(
                f64::from(sound.sample_rate()) / rate
                    * f64::from(voice.pitch * self.modulators.now(voice.modulator).rate),
            );
            let source_frames = sound.frames();
            let (mut delay, mut release) = (voice.delay, voice.release);
            let (finished, _) = walk(
                &mut voice.position,
                &mut delay,
                &mut release,
                step,
                source_frames,
                voice.looping,
                frames,
            );
            if finished {
                *voice = Voice::default();
            } else {
                voice.release = release;
                voice.delay = delay;
            }
        }
    }
}

/// The source at `position`, between its two frames; a loop's last frame runs into its first.
fn read(sound: &Sound, position: Playhead, looping: bool) -> [f32; CHANNELS] {
    let index = position.index();
    let frac = position.frac();
    let a = sound.frame(index);
    let b = if looping && index + 1 >= sound.frames() {
        sound.frame(0)
    } else {
        sound.frame(index + 1)
    };
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * frac)
}

/// Mixes a mono voice that neither ends, wraps nor fades within `into`, and returns the last
/// source value it read. The same operations in the same order as the general loop.
fn mix_plain(
    into: &mut [f32],
    samples: &[i16],
    position: &mut Playhead,
    step: Step,
    gain: f32,
    channel_gain: [f32; CHANNELS],
) -> f32 {
    let mut last = 0.0;
    for chunk in into.as_chunks_mut::<CHANNELS>().0 {
        let index = position.index();
        let a = f32::from(samples[index]) / -f32::from(i16::MIN);
        let b = f32::from(samples[index + 1]) / -f32::from(i16::MIN);
        last = a + (b - a) * position.frac();
        let level = last * gain;
        for (c, sample) in chunk.iter_mut().enumerate() {
            *sample += level * channel_gain[c];
        }
        position.advance(step);
    }
    last
}

/// Moves one voice on by `count` output frames without reading it: the delay, release, loop and
/// end bookkeeping of the mix (one [`voice_gate`]). Returns whether it ended, and where it last
/// sounded.
fn walk(
    position: &mut Playhead,
    delay: &mut u32,
    release: &mut Option<u32>,
    step: Step,
    frames: usize,
    looping: bool,
    count: usize,
) -> (bool, Option<Playhead>) {
    // A sounding voice that cannot reach its end or its wrap within these frames only moves:
    // the same additions, none of the checks.
    if count > 0
        && *delay == 0
        && release.is_none()
        && position.stays_within(step, count + 1, frames)
    {
        for _ in 1..count {
            position.advance(step);
        }
        let last = *position;
        position.advance(step);
        return (false, Some(last));
    }
    let mut last = None;
    for _ in 0..count {
        match voice_gate(delay, release, position, frames, looping) {
            Gate::Waiting => {}
            Gate::Ended => return (true, last),
            Gate::Sounding { .. } => {
                last = Some(*position);
                position.advance(step);
            }
        }
    }
    (false, last)
}

#[cfg(test)]
mod tests;

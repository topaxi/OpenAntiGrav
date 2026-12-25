//! What the mixer in [`super`] is asserted to do: voice lifetime and slot reuse,
//! playheads and seeking, bus gains, and the determinism of a rendered tick.
//!
//! Its own file rather than a `#[cfg(test)]` block at the end of
//! `mixer.rs`: the tests are 267 lines, past the 200 an inline test module
//! may hold. See `scripts/check-file-size.py`, which is the rule as a gate.

use super::*;
use crate::spatial::SpatialMode;
use group::{GROUP_CEILING, LIMIT_GROUPS};

fn tone(frames: usize, channels: u16, rate: u32) -> Arc<Sound> {
    let samples = (0..frames * channels as usize)
        .map(|i| i16::try_from(i % 1000).unwrap_or(0))
        .collect();
    Arc::new(Sound::new(samples, channels, rate).expect("sound"))
}

#[test]
fn a_sound_needs_whole_frames() {
    assert!(Sound::new(vec![0; 3], 2, 44_100).is_err());
    assert!(Sound::new(vec![0; 4], 2, 44_100).is_ok());
    assert!(Sound::new(vec![0; 4], 0, 44_100).is_err());
    assert!(Sound::new(vec![0; 4], 2, 0).is_err());
}

#[test]
fn rendering_with_nothing_playing_writes_silence_not_a_short_buffer() {
    let mut mixer = bare(44_100);
    let mut out = vec![1.0f32; 64];
    mixer.render(&mut out);
    assert_eq!(out.len(), 64, "render must fill the whole buffer");
    assert!(out.iter().all(|s| *s == 0.0), "expected silence");
}

#[test]
fn a_one_shot_frees_its_slot_when_it_ends() {
    let mut mixer = bare(44_100);
    let id = mixer
        .play(Play::once(tone(4, 2, 44_100), Bus::Sfx))
        .expect("a free slot");
    assert_eq!(mixer.active_voices(), 1);

    let mut out = vec![0.0f32; 64 * CHANNELS];
    mixer.render(&mut out);

    assert_eq!(mixer.active_voices(), 0, "the voice should have finished");
    assert!(!mixer.is_playing(id), "the handle should be stale");
    assert_eq!(mixer.position(id), None, "and report no playhead");
}

/// The playhead is in the **source's** seconds, so a caller pacing a movie
/// against it does not have to know the device's rate. Rendered at 44.1 kHz
/// against a 22.05 kHz source, so the two would disagree by a factor of two
/// if the resampling step were left in.
#[test]
fn a_playhead_is_measured_in_the_sources_own_seconds() {
    let mut mixer = bare(44_100);
    let id = mixer
        .play(Play::looping(tone(22_050, 1, 22_050), Bus::Music))
        .expect("a free slot");
    assert_eq!(mixer.position(id), Some(0.0), "nothing rendered yet");

    // 4,410 output frames is a tenth of a second at 44.1 kHz, and a tenth
    // of a second of a 22.05 kHz source is 2,205 of its frames.
    let mut out = vec![0.0f32; 4_410 * CHANNELS];
    mixer.render(&mut out);
    let seconds = mixer.position(id).expect("still sounding");
    assert!(
        (seconds - 0.1).abs() < 1e-9,
        "expected a tenth of a second, got {seconds}"
    );
}

/// [`Mixer::seek`] and [`Mixer::position`] are each other's inverse, and the
/// unit they agree in is the **source's** seconds. Two sounds at different
/// rates, because that is the case the whole signature exists for: carrying
/// a playhead from a 48 kHz track to a 44.1 kHz one has to land at the same
/// moment of the music, not at the same frame number.
#[test]
fn a_seek_lands_where_the_playhead_then_reports() {
    for rate in [22_050, 44_100, 48_000] {
        let mut mixer = bare(44_100);
        let id = mixer
            .play(Play::looping(tone(rate as usize * 4, 2, rate), Bus::Music))
            .expect("a free slot");

        assert!(mixer.seek(id, 2.5), "the voice is sounding");
        let seconds = mixer.position(id).expect("still sounding");
        assert!(
            (seconds - 2.5).abs() < 1e-9,
            "at {rate} Hz: expected 2.5 s, got {seconds}"
        );
    }
}

/// Past the end of a **looping** sound the seek wraps, the same rule
/// `render` applies when the playhead runs off one. Landing at four times
/// the length of a one-second bed has to be the start of it, not silence
/// for ever.
#[test]
fn a_seek_past_the_end_of_a_loop_wraps_into_it() {
    let mut mixer = bare(44_100);
    let id = mixer
        .play(Play::looping(tone(44_100, 2, 44_100), Bus::Music))
        .expect("a free slot");

    assert!(mixer.seek(id, 4.25));
    let seconds = mixer.position(id).expect("still sounding");
    assert!(
        (seconds - 0.25).abs() < 1e-9,
        "expected 0.25 s, got {seconds}"
    );

    // A negative or non-finite request is the start rather than a refusal:
    // a voice parked at a NaN position renders nothing and says nothing.
    assert!(mixer.seek(id, -3.0));
    assert_eq!(mixer.position(id), Some(0.0));
    assert!(mixer.seek(id, f64::NAN));
    assert_eq!(mixer.position(id), Some(0.0));
}

#[test]
fn seeking_a_stale_handle_does_nothing() {
    let mut mixer = bare(44_100);
    let id = mixer
        .play(Play::once(tone(4, 2, 44_100), Bus::Sfx))
        .expect("a free slot");
    let mut out = vec![0.0f32; 64 * CHANNELS];
    mixer.render(&mut out);
    assert!(!mixer.seek(id, 1.0), "the voice has already finished");
}

#[test]
fn a_looping_voice_keeps_going_past_its_end() {
    let mut mixer = bare(44_100);
    let id = mixer
        .play(Play::looping(tone(4, 2, 44_100), Bus::Sfx))
        .expect("a free slot");
    let mut out = vec![0.0f32; 1024 * CHANNELS];
    mixer.render(&mut out);
    assert!(mixer.is_playing(id), "a looping voice must not free itself");
}

#[test]
fn a_stale_handle_cannot_steer_the_voice_that_took_its_slot() {
    let mut mixer = bare(44_100);
    let old = mixer
        .play(Play::once(tone(2, 2, 44_100), Bus::Sfx))
        .expect("a free slot");
    // Run it out so the slot is recycled.
    let mut out = vec![0.0f32; 64 * CHANNELS];
    mixer.render(&mut out);
    let new = mixer
        .play(Play::looping(tone(64, 2, 44_100), Bus::Sfx))
        .expect("a free slot");

    assert!(!mixer.is_playing(old));
    mixer.stop(old);
    assert!(
        mixer.is_playing(new),
        "stopping a stale handle must not stop whoever took the slot"
    );
}

#[test]
fn the_pool_refuses_rather_than_steals_when_it_is_full() {
    let mut mixer = bare(44_100);
    for _ in 0..MAX_VOICES {
        assert!(
            mixer
                .play(Play::looping(tone(64, 2, 44_100), Bus::Sfx))
                .is_some()
        );
    }
    assert_eq!(mixer.active_voices(), MAX_VOICES);
    assert!(
        mixer
            .play(Play::once(tone(4, 2, 44_100), Bus::Sfx))
            .is_none()
    );
    assert_eq!(mixer.starved(), 1);
    assert_eq!(
        mixer.active_voices(),
        MAX_VOICES,
        "a refused start must not have displaced anyone"
    );
}

#[test]
fn the_music_tap_hears_the_music_before_its_fader_and_nothing_else() {
    let mut mixer = Mixer::new(48_000);
    mixer.play(Play::looping(tone(2048, 2, 48_000), Bus::Music));
    mixer.play(Play::looping(tone(2048, 2, 48_000), Bus::Sfx));
    mixer.set_bus_gain(Bus::Music, 0.0);
    mixer.set_bus_trim(Bus::Music, 0.0);
    mixer.set_master_gain(0.0);
    let mut out = [0.0; 64];
    mixer.render(&mut out);
    assert_eq!(out, [0.0; 64]);
    let full_scale = 32_768.0;
    let tapped = mixer.music_tap();
    assert_eq!(tapped.len(), 32);
    for (frame, &sample) in tapped.iter().enumerate() {
        let left = (frame * 2) as f32 / full_scale;
        let right = (frame * 2 + 1) as f32 / full_scale;
        assert!(
            (sample - (left + right) * 0.5).abs() < 1e-6,
            "frame {frame}"
        );
    }
}

#[test]
fn a_bus_gain_only_moves_its_own_bus() {
    let sound = tone(1024, 2, 44_100);
    let mut mixer = bare(44_100);
    mixer.play(Play::looping(sound.clone(), Bus::Music));
    mixer.set_bus_gain(Bus::Sfx, 0.0);
    let mut out = vec![0.0f32; 128 * CHANNELS];
    mixer.render(&mut out);
    let music_energy: f32 = out.iter().map(|s| s.abs()).sum();
    assert!(music_energy > 0.0, "silencing SFX must not silence music");

    mixer.stop_all();
    // A stopped voice fades over `RELEASE_FRAMES` rather than vanishing, so
    // render that out before measuring: otherwise what the SFX assertion below
    // sees is the music's own release tail. Three 128-frame buffers cover 256.
    for _ in 0..3 {
        mixer.render(&mut out);
    }
    mixer.play(Play::looping(sound, Bus::Sfx));
    mixer.render(&mut out);
    let sfx_energy: f32 = out.iter().map(|s| s.abs()).sum();
    assert_eq!(sfx_energy, 0.0, "the SFX bus was set to zero");
}

/// The regression `Sound::pan_volume_gain`'s own doc comment names: `set_gain`
/// has to fold it in exactly the way `play` does, or a voice re-levelled every
/// tick - `~ENGINE`'s own held loop, `sfx::engine`'s only caller until
/// `sfx::track` grew a second - carries the factor for one frame and then
/// loses it. Nothing here can catch that by *measuring the gap*, since the
/// gap this pass closed and the bug this test guards against look identical
/// from a dB meter after the first frame; only comparing the two paths
/// directly does.
#[test]
fn set_gain_folds_in_pan_volume_gain_the_same_way_play_does() {
    let scaled = Arc::new((*tone(256, 1, 44_100)).clone().with_pan_volume_gain(0.5));

    let mut via_play = bare(44_100);
    via_play.play(Play::once(scaled.clone(), Bus::Sfx));
    let mut out_play = vec![0.0f32; 64 * CHANNELS];
    via_play.render(&mut out_play);

    let mut via_set_gain = bare(44_100);
    let id = via_set_gain
        .play(Play::once(scaled, Bus::Sfx))
        .expect("a free mixer has a slot");
    via_set_gain.set_gain(id, 1.0);
    let mut out_set_gain = vec![0.0f32; 64 * CHANNELS];
    via_set_gain.render(&mut out_set_gain);

    assert_eq!(
        out_play, out_set_gain,
        "set_gain(1.0) must land the voice at the same samples play() did"
    );
}

/// The measured reason [`RELEASE_FRAMES`] exists: a held cue is loud where it
/// is stopped, and clearing the slot there is a step from most of full scale to
/// zero - which a speaker reproduces as a thump.
#[test]
fn a_stopped_voice_fades_out_instead_of_being_cut_dead() {
    // Full scale throughout, which is what a held cue looks like at the moment
    // something stops it: nothing about a stop lands near a zero crossing.
    let flat = Arc::new(Sound::new(vec![i16::MAX; 4096 * 2], 2, 44_100).expect("sound"));
    let mut mixer = bare(44_100);
    let id = mixer.play(Play::looping(flat, Bus::Sfx)).expect("slot");

    let mut out = vec![0.0f32; 256 * CHANNELS];
    mixer.render(&mut out);
    assert!(out[0] > 0.9, "the voice is loud before it is stopped");

    mixer.stop(id);
    assert!(!mixer.is_playing(id), "the handle dies with the stop");
    mixer.render(&mut out);

    // Down over the release rather than across one sample, and silent after it.
    assert!(out[0] > 0.9, "the fade starts where the waveform was");
    for frame in 1..RELEASE_FRAMES as usize {
        assert!(
            out[frame * CHANNELS] < out[(frame - 1) * CHANNELS],
            "frame {frame} did not fall"
        );
    }
    assert!(
        out[RELEASE_FRAMES as usize * CHANNELS..]
            .iter()
            .all(|s| *s == 0.0),
        "past the release the voice is gone"
    );

    // And the slot comes back, so a release cannot leak one.
    assert_eq!(mixer.active_voices(), 0);
    let again = Arc::new(Sound::new(vec![1_000i16; 64 * 2], 2, 44_100).expect("sound"));
    assert!(
        mixer.play(Play::once(again, Bus::Sfx)).is_some(),
        "the released slot is reusable"
    );
}

/// A second stop does not restart the fade, which would make a voice on its way
/// out get louder again.
#[test]
fn stopping_twice_does_not_reopen_the_fade() {
    let flat = Arc::new(Sound::new(vec![i16::MAX; 4096 * 2], 2, 44_100).expect("sound"));
    let mut mixer = bare(44_100);
    let id = mixer.play(Play::looping(flat, Bus::Sfx)).expect("slot");
    let mut out = vec![0.0f32; 32 * CHANNELS];
    mixer.render(&mut out);

    mixer.stop(id);
    mixer.render(&mut out);
    let after_first = out[31 * CHANNELS];
    mixer.stop(id);
    mixer.stop_all();
    mixer.render(&mut out);
    assert!(
        out[0] < after_first,
        "the second stop restarted the fade: {} then {}",
        after_first,
        out[0]
    );
}

#[test]
fn stopping_a_bus_leaves_the_other_one_sounding() {
    let sound = tone(1024, 2, 44_100);
    let mut mixer = bare(44_100);
    let music = mixer
        .play(Play::looping(sound.clone(), Bus::Music))
        .expect("slot");
    let sfx = mixer.play(Play::looping(sound, Bus::Sfx)).expect("slot");
    mixer.stop_bus(Bus::Sfx);
    assert!(mixer.is_playing(music));
    assert!(!mixer.is_playing(sfx));
}

#[test]
fn a_tick_renders_the_same_frame_count_every_time() {
    let mut mixer = bare(48_000);
    let mut out = Vec::new();
    for _ in 0..60 {
        assert_eq!(mixer.render_tick(60, &mut out), 800);
    }
    assert_eq!(
        out.len(),
        48_000 * CHANNELS,
        "sixty ticks at 60 Hz is one second of audio"
    );
}

#[test]
fn the_same_control_sequence_renders_the_same_samples_twice() {
    let render = || {
        let mut mixer = bare(44_100);
        mixer.play(Play::looping(tone(777, 1, 48_000), Bus::Music));
        let mut out = Vec::new();
        for tick in 0..30 {
            if tick == 10 {
                mixer.play(Play::once(tone(300, 2, 22_050), Bus::Sfx));
            }
            mixer.render_tick(60, &mut out);
        }
        out
    };
    assert_eq!(render(), render(), "the mixer must not read a clock");
}

#[test]
fn a_mono_source_arrives_on_both_channels() {
    let mut mixer = bare(44_100);
    mixer.play(Play::looping(tone(512, 1, 44_100), Bus::Sfx));
    let mut out = vec![0.0f32; 64 * CHANNELS];
    mixer.render(&mut out);
    for pair in out.as_chunks::<CHANNELS>().0 {
        assert_eq!(pair[0], pair[1], "mono must duplicate, not pan");
    }
}

#[test]
fn resampling_a_faster_source_consumes_it_faster() {
    // 88.2 kHz into a 44.1 kHz mixer is two source frames per output
    // frame, so a 200-frame sound lasts 100 output frames.
    let mut mixer = bare(44_100);
    let id = mixer
        .play(Play::once(tone(200, 2, 88_200), Bus::Sfx))
        .expect("slot");
    let mut out = vec![0.0f32; 99 * CHANNELS];
    mixer.render(&mut out);
    assert!(mixer.is_playing(id), "99 frames in, it should still sound");
    mixer.render(&mut out);
    assert!(!mixer.is_playing(id), "198 frames in, it should be done");
}

/// Finding U6's guard: a voice that could never advance is refused, and the
/// refusal is visible rather than silent.
#[test]
fn a_zero_pitch_voice_is_refused_rather_than_parked() {
    let mut mixer = bare(44_100);
    let before = mixer.starved();

    for pitch in [0.0, -1.0, f32::NAN] {
        let mut play = Play::once(tone(2048, 2, 44_100), Bus::Sfx);
        play.pitch = pitch;
        assert!(
            mixer.play(play).is_none(),
            "pitch {pitch} would never advance the playhead"
        );
    }
    assert_eq!(
        mixer.starved(),
        before + 3,
        "a refusal that does not count is a slot lost silently"
    );

    // And an ordinary pitch still plays, so the guard refuses the broken case
    // rather than the quiet one.
    let mut slow = Play::once(tone(2048, 2, 44_100), Bus::Sfx);
    slow.pitch = 0.01;
    assert!(mixer.play(slow).is_some());
}

/// Finding U7's guard: a sample rate that does not divide the tick rate must
/// not lose frames, or the `--dump-audio` WAV drifts behind the simulation.
#[test]
fn a_non_divisible_sample_rate_averages_out_over_a_second() {
    let mut mixer = bare(44_100);
    let mut out = Vec::new();
    let mut frames = 0;
    for _ in 0..64 {
        frames += mixer.render_tick(64, &mut out);
    }
    assert_eq!(
        frames, 44_100,
        "a second of ticks must be a second of audio"
    );
    assert_eq!(out.len(), 44_100 * CHANNELS);
}

#[test]
fn a_voice_with_no_pan_reaches_both_channels_unchanged() {
    // The default, and the reason `Play::pan` is an `Option`: music and movie
    // audio must not be pulled down 3 dB by a law that was never applied to
    // them. A regression here is silent - everything just gets quieter.
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 4], 1, 8).unwrap());
    mixer.play(Play::once(sound, Bus::Sfx)).unwrap();
    let mut out = vec![0.0; 2 * CHANNELS];
    mixer.render(&mut out);
    assert!((out[0] - 1.0).abs() < 1e-3);
    assert!((out[1] - 1.0).abs() < 1e-3);
}

#[test]
fn panning_hard_left_empties_the_right_channel() {
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 4], 1, 8).unwrap());
    mixer
        .play(Play {
            pan: Some(-1.0),
            ..Play::once(sound, Bus::Sfx)
        })
        .unwrap();
    let mut out = vec![0.0; 2 * CHANNELS];
    mixer.render(&mut out);
    assert!((out[0] - 1.0).abs() < 1e-3, "left was {}", out[0]);
    assert!(out[1].abs() < 1e-6, "right was {}", out[1]);
}

#[test]
fn a_centred_pan_is_quieter_than_no_pan_at_all() {
    // Not a bug: the original's own table gives a centred source 0.7071 in each
    // channel. This test exists so that "fixing" it to 1.0 fails loudly.
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 4], 1, 8).unwrap());
    mixer
        .play(Play {
            pan: Some(0.0),
            ..Play::once(sound, Bus::Sfx)
        })
        .unwrap();
    let mut out = vec![0.0; 2 * CHANNELS];
    mixer.render(&mut out);
    assert!((out[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
    assert!((out[1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
}

#[test]
fn a_live_voice_can_be_moved_across_the_field_and_back_to_none() {
    // The per-tick half: the original recomputes an emitter's angle every frame
    // and pushes it at the sounding instance, so an overtaking craft crosses
    // rather than jumping at its next cue.
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 64], 1, 8).unwrap());
    let id = mixer
        .play(Play {
            pan: Some(-1.0),
            ..Play::looping(sound, Bus::Sfx)
        })
        .unwrap();
    let mut out = vec![0.0; CHANNELS];
    mixer.render(&mut out);
    assert!(out[1].abs() < 1e-6);

    mixer.set_pan(id, Some(1.0));
    mixer.render(&mut out);
    assert!(out[0].abs() < 1e-6, "left did not empty: {}", out[0]);
    assert!((out[1] - 1.0).abs() < 1e-3);

    mixer.set_pan(id, None);
    mixer.render(&mut out);
    assert!(
        (out[0] - 1.0).abs() < 1e-3,
        "taking the position away should \
        restore both channels, not leave the last pan in place"
    );
}

#[test]
fn a_sum_past_full_scale_saturates_and_is_counted() {
    // Three voices of the same full-scale tone is the grid start in miniature:
    // the original's chain is unity end to end and mixes into a 16-bit buffer,
    // so the console saturates here too. What must not happen is the mixer
    // handing the host a sample outside `-1.0..=1.0` and leaving each backend
    // to deal with it somewhere else.
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 64], 1, 8).unwrap());
    for _ in 0..3 {
        mixer
            .play(Play::looping(Arc::clone(&sound), Bus::Sfx))
            .unwrap();
    }
    let mut out = vec![0.0; CHANNELS * 4];
    mixer.render(&mut out);

    assert!(
        out.iter().all(|s| (-1.0..=1.0).contains(s)),
        "the sum left full scale: {out:?}"
    );
    assert!(
        (out[0] - 1.0).abs() < 1e-6,
        "saturation should reach full scale, not fall short"
    );
    assert_eq!(mixer.clipped(), out.len() as u64);
}

#[test]
fn a_mix_with_headroom_left_counts_no_clipping() {
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 64], 1, 8).unwrap());
    mixer.play(Play::looping(sound, Bus::Sfx)).unwrap();
    let mut out = vec![0.0; CHANNELS * 4];
    mixer.render(&mut out);
    assert_eq!(mixer.clipped(), 0);
}

#[test]
fn every_bus_has_its_own_gain_slot() {
    // `Bus::COUNT` is an array size and `Bus::index` is the only place the
    // mapping is written, so a variant added without extending either would
    // silently share somebody else's gain. See ADR-0027.
    let mut seen = [false; Bus::COUNT];
    let all = [Bus::Music, Bus::Sfx, Bus::Speech]
        .into_iter()
        .chain((1..=GROUPS as u8).map(Bus::Group));
    for bus in all {
        let at = bus.index();
        assert!(at < Bus::COUNT, "{bus:?} indexes past Bus::COUNT");
        assert!(!seen[at], "{bus:?} shares a gain slot with another bus");
        seen[at] = true;
    }
    assert!(seen.iter().all(|&s| s), "a gain slot belongs to no bus");
}

#[test]
fn a_voice_follows_its_own_bus_and_the_master() {
    // The property the settings rows rely on: a gain applies at mix time, so a
    // live voice follows the row the player is standing on rather than needing
    // to be restarted.
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 64], 1, 8).unwrap());
    mixer.play(Play::looping(sound, Bus::Speech)).unwrap();
    let mut out = vec![0.0; CHANNELS];

    mixer.render(&mut out);
    assert!((out[0] - 1.0).abs() < 1e-3);

    mixer.set_bus_gain(Bus::Speech, 0.5);
    mixer.render(&mut out);
    assert!(
        (out[0] - 0.5).abs() < 1e-3,
        "the speech bus did not move: {}",
        out[0]
    );

    // And the other buses are untouched by it.
    mixer.set_bus_gain(Bus::Sfx, 0.0);
    mixer.render(&mut out);
    assert!(
        (out[0] - 0.5).abs() < 1e-3,
        "SFX moved a speech voice: {}",
        out[0]
    );

    mixer.set_master_gain(0.5);
    mixer.render(&mut out);
    assert!(
        (out[0] - 0.25).abs() < 1e-3,
        "the master is not after the bus: {}",
        out[0]
    );
}

/// A title's trim scales the sum ahead of the limiter and is not the player's master volume.
#[test]
fn the_title_trim_scales_the_sum_and_leaves_the_master_alone() {
    let mut mixer = bare(8);
    mixer.set_limiting(false);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 64], 1, 8).unwrap());
    mixer.play(Play::looping(sound, Bus::Sfx)).unwrap();
    let mut out = vec![0.0; CHANNELS];

    mixer.set_master_trim(0.5);
    mixer.render(&mut out);
    assert!(
        (out[0] - 0.5).abs() < 1e-3,
        "the trim did not apply: {}",
        out[0]
    );

    mixer.set_master_gain(0.5);
    mixer.render(&mut out);
    assert!(
        (out[0] - 0.25).abs() < 1e-3,
        "trim and master do not multiply: {}",
        out[0]
    );
}

/// The measured reason the closing fade exists: a cue that stops loud was cut
/// loud, and a step from four fifths of full scale to zero is a thump heard
/// just *after* the effect rather than during it.
///
/// Wipeout HD's numbers, which is where this came from: 102 of its 112
/// `.COLLISIONS` waveforms end above 0.1 and the worst at 0.766, against every
/// Pulse cue under 0.02.
#[test]
fn a_cue_that_ends_loud_fades_out_instead_of_being_cut() {
    // Ends at full scale, the way HD's collision waveforms do.
    let abrupt = Arc::new(Sound::new(vec![i16::MAX; 400 * 2], 2, 44_100).expect("sound"));
    let mut mixer = bare(44_100);
    mixer.play(Play::once(abrupt, Bus::Sfx)).expect("slot");

    let mut out = vec![0.0f32; 512 * CHANNELS];
    mixer.render(&mut out);

    let end = out
        .as_chunks::<CHANNELS>()
        .0
        .iter()
        .rposition(|f| f[0] != 0.0 || f[1] != 0.0)
        .expect("the cue sounded");
    assert!(
        out[end * CHANNELS].abs() < 0.02,
        "the last sample before silence is {}, which is a click",
        out[end * CHANNELS]
    );
    // Full level well before the end, and monotone down into it.
    assert!(
        out[200 * CHANNELS] > 0.9,
        "the body of the cue is untouched"
    );
    for frame in (end - 90)..=end {
        assert!(
            out[frame * CHANNELS] <= out[(frame - 1) * CHANNELS],
            "frame {frame} did not fall"
        );
    }
    assert_eq!(mixer.active_voices(), 0);
}

/// The fade rides the waveform, so it cannot make a cue any longer than its own
/// source - which is the failure the first attempt at this had.
///
/// That one held the finished voice's last sample and decayed *that*, which
/// adds a unipolar pulse after the cue: a thump of its own, and one that gets
/// deeper the longer the fade. This ramps the signal instead, so there is
/// nothing after the source to hear.
#[test]
fn the_fade_does_not_outlast_the_source() {
    let abrupt = Arc::new(Sound::new(vec![i16::MAX; 100 * 2], 2, 44_100).expect("sound"));
    let mut mixer = bare(44_100);
    mixer.play(Play::once(abrupt, Bus::Sfx)).expect("slot");

    let mut out = vec![0.0f32; 256 * CHANNELS];
    mixer.render(&mut out);
    assert!(
        out[100 * CHANNELS..].iter().all(|s| *s == 0.0),
        "nothing sounds past the source's own 100 frames"
    );
    assert_eq!(mixer.active_voices(), 0);
}

/// A cue that already ends near zero - which every Pulse cue does - is scaled
/// by a ramp that has nothing to remove, so this costs nothing where nothing
/// was wrong.
#[test]
fn a_cue_that_ends_quietly_is_unchanged_by_the_fade() {
    let clean = Arc::new(Sound::new(vec![0i16; 400 * 2], 2, 44_100).expect("sound"));
    let mut mixer = bare(44_100);
    mixer.play(Play::once(clean, Bus::Sfx)).expect("slot");
    let mut out = vec![0.0f32; 512 * CHANNELS];
    mixer.render(&mut out);
    assert_eq!(mixer.active_voices(), 0);
    assert!(out.iter().all(|s| *s == 0.0));
}

#[test]
fn a_delayed_voice_is_silent_until_its_delay_runs_out_then_plays_from_its_start() {
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 2], 1, 8).unwrap());
    let id = mixer.play(Play::once(sound, Bus::Sfx)).unwrap();
    mixer.delay_start(id, 0.5);
    assert!(
        mixer.is_playing(id),
        "a delayed voice already holds its slot"
    );
    let mut out = vec![0.0; 6 * CHANNELS];
    mixer.render(&mut out);
    let frames: Vec<f32> = out.chunks(CHANNELS).map(|f| f[0]).collect();
    assert!(frames[..4].iter().all(|&x| x == 0.0), "{frames:?}");
    assert!(frames[4] > 0.9 && frames[5] > 0.9, "{frames:?}");
}

#[test]
fn a_delay_carries_across_render_calls() {
    let mut mixer = bare(8);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 2], 1, 8).unwrap());
    let id = mixer.play(Play::once(sound, Bus::Sfx)).unwrap();
    mixer.delay_start(id, 0.5);
    let mut out = vec![0.0; 3 * CHANNELS];
    mixer.render(&mut out);
    assert!(out.iter().all(|&x| x == 0.0));
    mixer.render(&mut out);
    assert_eq!(out[0], 0.0, "one frame of delay was left");
    assert!(out[CHANNELS] > 0.9);
}

/// A bright, loud mono source: an alternating sign at the Nyquist rate.
fn buzz() -> Arc<Sound> {
    let samples = (0..2048)
        .map(|i| if i % 2 == 0 { 12_000 } else { -12_000 })
        .collect();
    Arc::new(Sound::new(samples, 1, 44_100).expect("sound"))
}

fn rendered(mode: SpatialMode, pan: Option<f32>, front: f32) -> Vec<f32> {
    let mut mixer = bare(44_100);
    mixer.set_spatial_mode(mode);
    mixer
        .play(Play {
            pan,
            front,
            ..Play::looping(buzz(), Bus::Sfx)
        })
        .expect("voice");
    let mut out = vec![0.0; 2 * 512];
    mixer.render(&mut out);
    out
}

fn energy(out: &[f32]) -> f32 {
    out.iter().skip(64).map(|s| s * s).sum()
}

#[test]
fn original_ignores_where_a_voice_is_along_the_forward_axis() {
    let ahead = rendered(SpatialMode::Original, Some(0.3), 1.0);
    let behind = rendered(SpatialMode::Original, Some(0.3), -1.0);
    assert_eq!(
        ahead.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        behind.iter().map(|s| s.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn rear_cue_leaves_the_front_half_bit_identical_to_original() {
    for front in [1.0, 0.5, 0.0] {
        let original = rendered(SpatialMode::Original, Some(-0.4), front);
        let cued = rendered(SpatialMode::RearCue, Some(-0.4), front);
        assert_eq!(
            original.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
            cued.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
            "front = {front}"
        );
    }
}

#[test]
fn rear_cue_filters_and_lowers_a_voice_behind_the_listener() {
    let original = rendered(SpatialMode::Original, Some(0.0), -1.0);
    let cued = rendered(SpatialMode::RearCue, Some(0.0), -1.0);
    assert!(
        energy(&cued) < energy(&original) * 0.05,
        "a Nyquist buzz behind is mostly removed: {} vs {}",
        energy(&cued),
        energy(&original)
    );
    let half = rendered(SpatialMode::RearCue, Some(0.0), -0.5);
    assert!(energy(&half) > energy(&cued), "the cue eases in");
    assert!(energy(&half) < energy(&original), "and has begun at -0.5");
}

#[test]
fn rear_cue_leaves_an_unplaced_voice_alone() {
    let original = rendered(SpatialMode::Original, None, -1.0);
    let cued = rendered(SpatialMode::RearCue, None, -1.0);
    assert_eq!(
        original.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        cued.iter().map(|s| s.to_bits()).collect::<Vec<_>>()
    );
}

/// A mixer with the limiter off, for tests that read exact sample positions.
fn bare(rate: u32) -> Mixer {
    let mut mixer = Mixer::new(rate);
    mixer.set_limiting(false);
    mixer
}

#[test]
fn the_limiter_keeps_a_saturated_sum_under_the_ceiling_without_clamping() {
    let mut mixer = Mixer::new(48_000);
    let sound = Arc::new(Sound::new(vec![i16::MAX; 64], 1, 48_000).unwrap());
    for _ in 0..8 {
        mixer
            .play(Play::looping(Arc::clone(&sound), Bus::Sfx))
            .unwrap();
    }
    let mut out = vec![0.0; CHANNELS * 4_800];
    mixer.render(&mut out);
    assert_eq!(mixer.clipped(), 0);
    assert!(
        out.iter()
            .all(|s| s.abs() <= crate::limiter::CEILING + 1e-5)
    );
    assert!(mixer.peak() > 7.0);
    assert!(mixer.limited() > 0);
    assert!(mixer.deepest_limit() < 0.2);
}

fn rendered_occluded(max: Option<f32>, pan: Option<f32>, front: f32) -> Vec<f32> {
    let mut mixer = bare(44_100);
    mixer.set_spatial_mode(SpatialMode::Original);
    mixer.set_rear_occlusion(max);
    let id = mixer
        .play(Play {
            pan,
            front: 1.0,
            ..Play::looping(buzz(), Bus::Sfx)
        })
        .expect("voice");
    mixer.set_front(id, front);
    let mut out = vec![0.0; 2 * 512];
    mixer.render(&mut out);
    out
}

fn bits(out: &[f32]) -> Vec<u32> {
    out.iter().map(|s| s.to_bits()).collect()
}

#[test]
fn rear_occlusion_low_passes_a_voice_behind_the_listener_under_original() {
    let ahead = rendered_occluded(Some(14_000.0), Some(0.0), 1.0);
    let behind = rendered_occluded(Some(14_000.0), Some(0.0), -1.0);
    assert!(
        energy(&behind) < energy(&ahead) * 0.8,
        "a Nyquist buzz behind is cut: {} vs {}",
        energy(&behind),
        energy(&ahead)
    );
}

#[test]
fn rear_occlusion_leaves_a_voice_ahead_bit_identical_to_no_law() {
    for front in [1.0, 0.5, 0.0] {
        let plain = rendered_occluded(None, Some(-0.4), front);
        let law = rendered_occluded(Some(14_000.0), Some(-0.4), front);
        assert_eq!(bits(&plain), bits(&law), "front = {front}");
    }
}

#[test]
fn without_the_law_original_stays_bit_identical_front_and_back() {
    let ahead = rendered_occluded(None, Some(0.3), 1.0);
    let behind = rendered_occluded(None, Some(0.3), -1.0);
    assert_eq!(bits(&ahead), bits(&behind));
    assert_eq!(
        bits(&behind),
        bits(&rendered(SpatialMode::Original, Some(0.3), -1.0))
    );
}

#[test]
fn rear_occlusion_leaves_an_unplaced_voice_alone() {
    let plain = rendered_occluded(None, None, -1.0);
    let law = rendered_occluded(Some(14_000.0), None, -1.0);
    assert_eq!(bits(&plain), bits(&law));
}

#[test]
fn the_cutoff_eases_in_over_ticks_not_at_once() {
    let mut mixer = bare(44_100);
    mixer.set_rear_occlusion(Some(2_000.0));
    let id = mixer
        .play(Play {
            pan: Some(0.0),
            ..Play::looping(buzz(), Bus::Sfx)
        })
        .expect("voice");
    mixer.set_front(id, 1.0);
    let mut last = 23_999.0;
    for _ in 0..5 {
        mixer.set_front(id, -1.0);
        let hz = mixer.voices[0].occlusion_hz.expect("cutoff");
        assert!(hz < last && hz > 2_000.0, "{hz}");
        last = hz;
    }
}

/// Scratch sweep: what the rear low-pass costs per voice, 32 placed voices all behind the listener
/// (the worst case: every voice filters). Prints; asserts nothing. Run with `--release`.
#[test]
#[ignore = "scratch sweep: set OAG_SWEEP"]
fn rear_occlusion_cost_per_voice() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    for (name, law) in [("no law", None), ("law, all behind", Some(14_000.0))] {
        let mut mixer = Mixer::new(48_000);
        mixer.set_rear_occlusion(law);
        for i in 0..32 {
            mixer
                .play(Play {
                    pan: Some((i as f32 * 0.37).sin()),
                    front: -1.0,
                    ..Play::looping(buzz(), Bus::Sfx)
                })
                .expect("voice");
        }
        let mut out = vec![0.0; 2 * 512];
        for _ in 0..16 {
            mixer.render(&mut out);
        }
        let blocks = 2000;
        let start = std::time::Instant::now();
        for _ in 0..blocks {
            mixer.render(&mut out);
        }
        let per_block = start.elapsed() / blocks;
        println!(
            "original, {name}, 32 voices: {per_block:?} per 512 frames, {:.2} % of one core, {:?} per voice",
            per_block.as_secs_f64() / (512.0 / 48_000.0) * 100.0,
            per_block / 32
        );
    }
}

/// A mix of one-shots, loops, delayed starts, a stopped voice's release and an off-rate pitch,
/// played into two mixers for many ticks.
fn busy_mixer(silent: bool) -> (Mixer, Vec<VoiceId>) {
    let mut mixer = bare(48_000);
    mixer.set_silent(silent);
    let mut ids = Vec::new();
    for (frames, rate, pitch, looping, delay, bus) in [
        (3_000, 44_100, 1.0, false, 0.0, Bus::Sfx),
        (9_001, 48_000, 1.3, false, 0.0, Bus::Sfx),
        (700, 22_050, 1.0, true, 0.0, Bus::Sfx),
        (20_000, 44_100, 0.7, false, 0.004, Bus::Music),
        (50_000, 48_000, 1.0, false, 0.02, Bus::Speech),
        (0, 48_000, 1.0, false, 0.0, Bus::Sfx),
    ] {
        let mut play = Play::once(tone(frames, 2, rate), bus);
        play.pitch = pitch;
        play.looping = looping;
        let id = mixer.play(play).expect("a free slot");
        if delay > 0.0 {
            mixer.delay_start(id, delay);
        }
        ids.push(id);
    }
    mixer.stop(ids[2]);
    (mixer, ids)
}

#[test]
fn a_silent_mixer_moves_every_voice_as_a_rendering_one_does() {
    let (mut heard, ids) = busy_mixer(false);
    let (mut silent, _) = busy_mixer(true);
    let (mut out, mut none) = (Vec::new(), Vec::new());
    for tick in 0..120 {
        out.clear();
        none.clear();
        heard.render_tick(60, &mut out);
        silent.render_tick(60, &mut none);
        assert_eq!(out.len(), none.len(), "tick {tick}: the same frames");
        assert!(none.iter().all(|s| *s == 0.0), "tick {tick}: nothing mixed");
        assert_eq!(heard.active_voices(), silent.active_voices(), "tick {tick}");
        for &id in &ids {
            assert_eq!(heard.is_playing(id), silent.is_playing(id), "tick {tick}");
            assert_eq!(heard.position(id), silent.position(id), "tick {tick}");
        }
    }
    assert!(heard.active_voices() < ids.len(), "some voices ended");
    assert_eq!(silent.clipped(), 0);
}

#[test]
fn a_mixer_that_is_not_silent_still_mixes() {
    let (mut heard, _) = busy_mixer(false);
    let mut out = Vec::new();
    heard.render_tick(60, &mut out);
    assert!(out.iter().any(|s| *s != 0.0));
}

#[test]
fn advancing_a_silent_mixer_without_a_buffer_moves_the_voices_like_a_rendered_tick() {
    let (mut heard, ids) = busy_mixer(false);
    let (mut silent, _) = busy_mixer(true);
    let mut out = Vec::new();
    for tick in 0..120 {
        out.clear();
        heard.render_tick(60, &mut out);
        silent.advance_tick(60);
        assert_eq!(heard.active_voices(), silent.active_voices(), "tick {tick}");
        for &id in &ids {
            assert_eq!(heard.position(id), silent.position(id), "tick {tick}");
        }
    }
}

fn render_frames(mixer: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; frames * CHANNELS];
    mixer.render(&mut out);
    out
}

/// A held voice stands still under `render` and under the silent `advance` path, mixes nothing,
/// and goes on from the same sample when released.
#[test]
fn a_held_voice_stands_still_and_resumes_where_it_stopped() {
    for silent in [false, true] {
        let mut mixer = bare(1_000);
        mixer.set_silent(silent);
        let id = mixer
            .play(Play::once(tone(1_000, 1, 1_000), Bus::Speech))
            .expect("a free slot");
        render_frames(&mut mixer, 100);
        let before = mixer.position(id).expect("sounding");
        assert!((before - 0.1).abs() < 1e-9, "silent {silent}: {before}");

        mixer.hold(id);
        assert_eq!(mixer.held_voices(), 1);
        let out = render_frames(&mut mixer, 300);
        assert!(
            out.iter().all(|s| *s == 0.0),
            "silent {silent}: a held voice mixes nothing"
        );
        assert_eq!(
            mixer.position(id),
            Some(before),
            "silent {silent}: the playhead holds"
        );
        assert!(mixer.is_playing(id), "silent {silent}: still addressable");

        mixer.release_held();
        render_frames(&mut mixer, 100);
        let after = mixer.position(id).expect("sounding");
        assert!((after - 0.2).abs() < 1e-9, "silent {silent}: {after}");
    }
}

/// The word already sounding plays out, and so does a voice started after the hold (the pause
/// screen's own sounds); only the word that has not begun waits.
#[test]
fn a_hold_leaves_a_sounding_word_and_voices_started_after_it() {
    let mut mixer = bare(1_000);
    let sounding = mixer
        .play(Play::once(tone(1_000, 1, 1_000), Bus::Speech))
        .expect("slot");
    let later = mixer
        .play(Play::once(tone(1_000, 1, 1_000), Bus::Speech))
        .expect("slot");
    mixer.delay_start(later, 0.5);
    render_frames(&mut mixer, 100);
    assert_eq!(
        mixer.hold_unstarted(),
        1,
        "only the word that has not begun"
    );
    let nav = mixer
        .play(Play::once(tone(1_000, 1, 1_000), Bus::Sfx))
        .expect("slot");
    render_frames(&mut mixer, 100);
    assert!((mixer.position(sounding).expect("word") - 0.2).abs() < 1e-9);
    assert!((mixer.position(nav).expect("nav") - 0.1).abs() < 1e-9);
    assert_eq!(mixer.position(later), Some(0.0));
}

/// A held start delay does not run down, so a later word of a timeline starts after the pause
/// as late as it was going to.
#[test]
fn a_held_start_delay_waits_too() {
    let mut mixer = bare(1_000);
    let id = mixer
        .play(Play::once(tone(1_000, 1, 1_000), Bus::Speech))
        .expect("slot");
    mixer.delay_start(id, 0.2);
    render_frames(&mut mixer, 100);
    assert_eq!(mixer.hold_unstarted(), 1);
    render_frames(&mut mixer, 500);
    mixer.release_held();
    render_frames(&mut mixer, 100);
    assert_eq!(
        mixer.position(id),
        Some(0.0),
        "100 of the 200 delay frames are left"
    );
    render_frames(&mut mixer, 150);
    assert!((mixer.position(id).expect("sounding") - 0.15).abs() < 1e-9);
}

/// A held voice that is stopped fades out and frees its slot, and a voice already fading is not
/// held in the first place.
#[test]
fn a_stopped_held_voice_frees_its_slot() {
    let mut mixer = bare(44_100);
    let id = mixer
        .play(Play::looping(tone(44_100, 1, 44_100), Bus::Sfx))
        .expect("slot");
    mixer.delay_start(id, 1.0);
    let fading = mixer
        .play(Play::looping(tone(44_100, 1, 44_100), Bus::Sfx))
        .expect("slot");
    mixer.delay_start(fading, 1.0);
    mixer.stop(fading);
    assert_eq!(mixer.hold_unstarted(), 1, "the fading one is not held");
    assert_eq!(mixer.held_voices(), 1);
    mixer.stop_held();
    assert_eq!(mixer.held_voices(), 0);
    assert!(!mixer.is_playing(id));
    render_frames(&mut mixer, 50_000);
    assert_eq!(mixer.active_voices(), 0);
    assert!(
        mixer
            .play(Play::once(tone(4, 1, 44_100), Bus::Sfx))
            .is_some(),
        "the slot is free again"
    );
}

fn loud(frames: usize) -> Arc<Sound> {
    let samples = (0..frames * 2)
        .map(|i| if (i / 2) % 40 < 20 { 30_000 } else { -30_000 })
        .collect();
    Arc::new(Sound::new(samples, 2, 48_000).expect("sound"))
}

fn out_peak(mixer: &mut Mixer, frames: usize) -> f32 {
    let mut out = vec![0.0f32; frames * CHANNELS];
    mixer.render(&mut out);
    mixer.peak()
}

#[test]
fn a_group_of_voices_sums_to_no_more_than_the_ceiling_and_a_lone_voice_is_untouched() {
    let ids = |mixer: &mut Mixer, n: usize| -> Vec<VoiceId> {
        (0..n)
            .filter_map(|_| mixer.play(Play::looping(loud(4_800), Bus::Sfx)))
            .collect()
    };
    let mut free = Mixer::new(48_000);
    ids(&mut free, 3);
    let ungrouped = out_peak(&mut free, 4_800);
    assert!(
        ungrouped > 2.0,
        "three loud voices sum past the ceiling: {ungrouped}"
    );

    let mut grouped = Mixer::new(48_000);
    let voices = ids(&mut grouped, 3);
    grouped.group(&voices);
    let peak = out_peak(&mut grouped, 4_800);
    assert!(peak <= GROUP_CEILING + 1e-3, "{peak}");
    assert!(peak > GROUP_CEILING * 0.9, "limited, not silenced: {peak}");

    let mut single = Mixer::new(48_000);
    let one = ids(&mut single, 1);
    single.group(&one);
    assert!(
        single.voices.iter().all(|v| v.group.is_none()),
        "one voice is no group"
    );
}

#[test]
fn a_finished_group_frees_its_limiter_and_the_pool_never_grows() {
    let mut mixer = Mixer::new(48_000);
    for _ in 0..(LIMIT_GROUPS * 3) {
        let voices: Vec<VoiceId> = (0..2)
            .filter_map(|_| mixer.play(Play::once(loud(480), Bus::Sfx)))
            .collect();
        mixer.group(&voices);
        for _ in 0..4 {
            out_peak(&mut mixer, 480);
        }
    }
    assert!(
        mixer.groups.iter().all(|g| !g.open),
        "every group closed after its voices ended"
    );
    assert_eq!(mixer.groups.len(), LIMIT_GROUPS);
}

#[test]
fn a_full_group_pool_plays_the_next_cue_ungrouped_and_drops_nothing() {
    let mut mixer = Mixer::new(48_000);
    let mut all = Vec::new();
    for _ in 0..(LIMIT_GROUPS + 2) {
        let voices: Vec<VoiceId> = (0..2)
            .filter_map(|_| mixer.play(Play::looping(loud(4_800), Bus::Sfx)))
            .collect();
        mixer.group(&voices);
        all.extend(voices);
    }
    assert_eq!(all.len(), 2 * (LIMIT_GROUPS + 2), "every voice started");
    let grouped = mixer.voices.iter().filter(|v| v.group.is_some()).count();
    assert_eq!(grouped, 2 * LIMIT_GROUPS, "the pool's worth are grouped");
    assert!(
        all.iter().all(|&id| mixer.is_playing(id)),
        "the cues past the pool still sound, ungrouped"
    );
}

#[test]
fn a_stopped_held_group_gives_its_slot_back_after_its_tail() {
    let mut mixer = Mixer::new(48_000);
    let voices: Vec<VoiceId> = (0..2)
        .filter_map(|_| mixer.play(Play::looping(loud(4_800), Bus::Sfx)))
        .collect();
    mixer.group(&voices);
    out_peak(&mut mixer, 4_800);
    assert!(mixer.groups.iter().any(|g| g.open));
    for id in voices {
        mixer.stop(id);
    }
    for _ in 0..8 {
        out_peak(&mut mixer, 480);
    }
    assert!(
        mixer.groups.iter().all(|g| !g.open),
        "the slot is free after the loop ends"
    );
}

/// A sound's group byte moves it to `userN` (byte `N + 2`) only once routing is on, and the
/// bytes below that keep the caller's bus.
#[test]
fn a_tagged_sound_plays_on_its_group_only_while_routing_is_on() {
    let heard = |routing: bool, group: u8| {
        let mut mixer = Mixer::new(48_000);
        mixer.set_volume_group_routing(routing);
        mixer.set_bus_gain(Bus::Group(7), 0.0);
        let sound = Sound::new(vec![8_000; 4_800], 1, 48_000)
            .expect("a sound")
            .with_volume_group(group);
        mixer.play(Play::once(std::sync::Arc::new(sound), Bus::Sfx));
        let mut out = vec![0.0; 2 * 4_800];
        mixer.render(&mut out);
        out.iter().any(|s| *s != 0.0)
    };
    assert!(!heard(true, 9), "byte 9 is user7, which is silent");
    assert!(heard(false, 9), "routing off keeps the caller's bus");
    for below in [0, 1, 2] {
        assert!(heard(true, below), "byte {below} keeps the caller's bus");
    }
}

/// The console's skip against the mix, one tick at a time, over every kind of voice
/// [`busy_mixer`] holds: the same voices are free after the same tick.
#[test]
fn a_skipped_tick_ends_every_voice_on_the_tick_the_mix_does() {
    let (mut heard, ids) = busy_mixer(false);
    let (mut skipped, _) = busy_mixer(false);
    let mut out = Vec::new();
    for tick in 0..120 {
        out.clear();
        heard.render_tick(60, &mut out);
        skipped.skip_tick(60);
        assert_eq!(
            heard.active_voices(),
            skipped.active_voices(),
            "tick {tick}"
        );
        // Releasing voices too, which no handle reaches.
        let taken = |mixer: &Mixer| mixer.voices.iter().filter(|v| !v.is_free()).count();
        assert_eq!(taken(&heard), taken(&skipped), "tick {tick}");
        // A voice stopped while it sounds goes out on its release.
        if tick == 1 {
            heard.stop(ids[1]);
            skipped.stop(ids[1]);
        }
        for &id in &ids {
            assert_eq!(heard.is_playing(id), skipped.is_playing(id), "tick {tick}");
            match (heard.position(id), skipped.position(id)) {
                (Some(a), Some(b)) => assert!((a - b).abs() < 1e-6, "tick {tick}: {a} {b}"),
                (a, b) => assert_eq!(a, b, "tick {tick}"),
            }
        }
    }
    assert!(heard.active_voices() < ids.len(), "some voices ended");
}

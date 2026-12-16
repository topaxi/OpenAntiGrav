use super::*;
use crate::sfx::layers::{CueVoice, start};
use oag_audio::{Bus, Sound};
use oag_bytes::ByteOrder;
use oag_formats::sblk::modulator::Record;

/// A cosine of `target`, full depth, a tenth of a second long.
fn start_of(target: u8, handler: usize) -> ModulatorStart {
    let mut bytes = [0, target, 0, 1, 0, 4, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0];
    bytes[12..].copy_from_slice(&(0x0800_0000_u32 / 24).to_le_bytes());
    ModulatorStart {
        tick: 0,
        handler,
        record: Record::parse(&bytes, ByteOrder::Little).expect("runs"),
    }
}

fn voices(handlers: &[Option<Arc<Modulated>>]) -> Vec<CueVoice> {
    let sound = Arc::new(Sound::new(vec![16_384; 480], 1, 48_000).expect("sound"));
    handlers
        .iter()
        .map(|modulated| CueVoice {
            modulated: modulated.clone(),
            ..CueVoice::plain(Arc::clone(&sound), true)
        })
        .collect()
}

#[test]
fn the_voices_of_one_handler_share_its_modulators_and_another_handlers_do_not() {
    let templates = Modulated::by_handler(&[start_of(1, 1)], 2, 240.0);
    assert!(templates[0].is_none());
    let one = templates[1]
        .as_ref()
        .expect("handler 1")
        .play(&mut Rng::new(1));
    let mut mixer = Mixer::new(48_000);
    let ids = start(
        &mut mixer,
        &voices(&[Some(Arc::clone(&one)), Some(one), None]),
        Bus::Sfx,
        Where::DRY,
    );
    assert_eq!(mixer.active_modulators(), 1);
    // A quarter period in, then a quarter more: the level is at its highest.
    mixer.render(&mut vec![0.0; 2 * 1_200]);
    let moved = mixer.modulation(ids[0]);
    assert!(moved.gain > 0.9, "{moved:?}");
    assert_eq!(moved, mixer.modulation(ids[1]));
    assert_eq!(mixer.modulation(ids[2]), Modulation::NONE);
    // Half a period on it is at its lowest.
    mixer.render(&mut vec![0.0; 2 * 2_400]);
    assert!(mixer.modulation(ids[0]).gain < 0.1);
    for id in ids {
        mixer.stop(id);
    }
    mixer.render(&mut vec![0.0; 2 * 2_400]);
    assert_eq!((mixer.active_modulators(), mixer.active_voices()), (0, 0));
}

#[test]
fn a_turning_cue_is_panned_from_its_first_frame() {
    let templates = Modulated::by_handler(&[start_of(2, 0)], 1, 240.0);
    let turning = templates[0].as_ref().expect("one").play(&mut Rng::new(1));
    assert!(turning.pans());
    let mut mixer = Mixer::new(48_000);
    mixer.set_limiting(false);
    start(&mut mixer, &voices(&[Some(turning)]), Bus::Sfx, Where::DRY);
    let mut out = vec![0.0; 2];
    mixer.render(&mut out);
    // Centred through the pan law, 3 dB under an unpanned voice's 0.5.
    assert!((out[0] - 0.5 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
}

#[test]
fn a_pitch_offset_is_a_hundred_and_twenty_eighth_of_a_semitone() {
    let octave = modulation(Offsets {
        pitch: 12 * 128,
        ..Offsets::default()
    });
    assert!((octave.rate - 2.0).abs() < 1e-6);
}

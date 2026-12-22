use std::sync::Arc;

use super::super::{Bus, Mixer, Play, Sound, VoiceId};
use super::*;

const RATE: u32 = 48_000;

/// The limits `Weapons_NGP.bnk` and `shipHD.bnk` author: copies, cut the quietest, cut the oldest.
const CANNON_FIRE: CopyLimit = limit(60, 2, false, true);
const ROCKET: CopyLimit = limit(77, 2, true, false);
const PLASMA: CopyLimit = limit(89, 3, false, true);
const MISSILE_LOCK: CopyLimit = limit(63, 1, false, false);

const fn limit(cue: u64, copies: i8, cut_quietest: bool, cut_oldest: bool) -> CopyLimit {
    CopyLimit {
        cue,
        copies,
        cut_quietest,
        cut_oldest,
        quietest_needs_louder: false,
        counts_stopping: false,
    }
}

fn start(mixer: &mut Mixer, limit: &CopyLimit, gain: f32) -> Option<VoiceId> {
    let copy = mixer.admit_copy(limit, gain, 1.0)?;
    let sound = Arc::new(Sound::new(vec![8_000; RATE as usize], 1, RATE).unwrap());
    let id = mixer.play(Play {
        gain,
        ..Play::once(sound, Bus::Sfx)
    })?;
    mixer.join_copy(copy, id);
    Some(id)
}

fn sounding(mixer: &Mixer, ids: &[Option<VoiceId>]) -> Vec<bool> {
    ids.iter()
        .map(|id| id.is_some_and(|id| mixer.is_playing(id)))
        .collect()
}

#[test]
fn a_burst_never_has_more_copies_than_the_cue_allows_and_the_oldest_gives_way() {
    for cue in [CANNON_FIRE, PLASMA] {
        let mut mixer = Mixer::new(RATE);
        let shots: Vec<_> = (0..8)
            .map(|_| {
                let id = start(&mut mixer, &cue, 1.0);
                mixer.render_tick(10, &mut Vec::new());
                assert!(mixer.active_voices() <= cue.copies as usize);
                id
            })
            .collect();
        let kept = cue.copies as usize;
        let want: Vec<bool> = (0..8).map(|n| n >= 8 - kept).collect();
        assert_eq!(sounding(&mixer, &shots), want);
        assert_eq!(mixer.copies_of(cue.cue), kept);
    }
}

#[test]
fn the_quietest_copy_gives_way_by_its_gain_now_and_the_earlier_of_two_equals() {
    let mut mixer = Mixer::new(RATE);
    let loud = start(&mut mixer, &ROCKET, 0.9);
    let quiet = start(&mut mixer, &ROCKET, 0.2);
    // The new one is let in even though it is the quietest of the three.
    let third = start(&mut mixer, &ROCKET, 0.1);
    assert_eq!(sounding(&mixer, &[loud, quiet, third]), [true, false, true]);
    // The gain a follower has set since is the one compared.
    mixer.set_gain(loud.unwrap(), 0.05);
    let fourth = start(&mut mixer, &ROCKET, 0.1);
    assert_eq!(
        sounding(&mixer, &[loud, third, fourth]),
        [false, true, true]
    );
    let fifth = start(&mut mixer, &ROCKET, 0.1);
    assert_eq!(
        sounding(&mixer, &[third, fourth, fifth]),
        [false, true, true]
    );
}

#[test]
fn a_cue_that_names_no_victim_refuses_the_new_copy() {
    let mut mixer = Mixer::new(RATE);
    let first = start(&mut mixer, &MISSILE_LOCK, 1.0);
    assert!(start(&mut mixer, &MISSILE_LOCK, 1.0).is_none());
    mixer.stop(first.unwrap());
    // A stopped copy is not counted, though its voice is still fading.
    assert!(start(&mut mixer, &MISSILE_LOCK, 1.0).is_some());
    assert!(start(&mut mixer, &limit(1, 0, true, true), 1.0).is_none());
}

#[test]
fn a_copy_is_every_voice_it_started_and_two_cues_do_not_share_a_count() {
    let mut mixer = Mixer::new(RATE);
    let pair = |mixer: &mut Mixer| {
        let copy = mixer
            .admit_copy(&limit(5, 1, false, true), 1.0, 1.0)
            .unwrap();
        [0, 1].map(|_| {
            let sound = Arc::new(Sound::new(vec![1; 48_000], 1, RATE).unwrap());
            let id = mixer.play(Play::once(sound, Bus::Sfx)).unwrap();
            mixer.join_copy(copy, id);
            Some(id)
        })
    };
    let first = pair(&mut mixer);
    let other = start(&mut mixer, &CANNON_FIRE, 1.0);
    let second = pair(&mut mixer);
    assert_eq!(sounding(&mixer, &first), [false, false]);
    assert_eq!(sounding(&mixer, &second), [true, true]);
    assert_eq!(sounding(&mixer, &[other]), [true]);
}

#[test]
fn a_copy_that_ended_on_its_own_is_not_counted_and_a_kept_one_is() {
    let mut mixer = Mixer::new(RATE);
    start(&mut mixer, &MISSILE_LOCK, 1.0);
    for _ in 0..11 {
        mixer.render_tick(10, &mut Vec::new());
    }
    assert_eq!(mixer.copies_of(MISSILE_LOCK.cue), 0);
    let kept = mixer.admit_copy(&MISSILE_LOCK, 1.0, 1.0).expect("room");
    mixer.keep_copy(kept);
    assert!(mixer.admit_copy(&MISSILE_LOCK, 1.0, 1.0).is_none());
    mixer.retire_copy(kept);
    assert!(mixer.admit_copy(&MISSILE_LOCK, 1.0, 1.0).is_some());
}

/// The rule of the builds older than 2048: the quietest gives way only to a louder newcomer.
const fn older(limit: CopyLimit) -> CopyLimit {
    CopyLimit {
        quietest_needs_louder: true,
        ..limit
    }
}

#[test]
fn the_older_rule_cuts_the_quietest_only_for_a_louder_newcomer() {
    let rocket = older(ROCKET);
    for (third, admitted) in [(0.5, true), (0.3, false), (0.2, false)] {
        let mut mixer = Mixer::new(RATE);
        let loud = start(&mut mixer, &rocket, 0.9);
        let quiet = start(&mut mixer, &rocket, 0.3);
        assert!(quiet.is_some(), "under the limit nothing is compared");
        let new = start(&mut mixer, &rocket, third);
        assert_eq!(new.is_some(), admitted, "at {third}");
        assert_eq!(sounding(&mixer, &[loud, quiet]), [true, !admitted]);
    }
}

/// Two equal levels stay equal after the waveform's own level has gone into the voice's gain and
/// come back out.
#[test]
fn an_equal_level_is_refused_whatever_the_waveforms_own_level() {
    for own in [0.1, 0.3, 0.57, 0.7, 0.9] {
        let mut mixer = Mixer::new(RATE);
        let one = older(limit(9, 1, true, false));
        let sound = Arc::new(
            Sound::new(vec![1; RATE as usize], 1, RATE)
                .unwrap()
                .with_pan_volume_gain(own),
        );
        for level in [0.33, 1.0] {
            let copy = mixer.admit_copy(&one, level, 1.0);
            let Some(copy) = copy else {
                panic!("a louder start at {level} over {own}");
            };
            let play = Play::once(Arc::clone(&sound), Bus::Sfx);
            let id = mixer
                .play(Play {
                    gain: level,
                    ..play
                })
                .unwrap();
            mixer.join_copy(copy, id);
            assert!(
                mixer.admit_copy(&one, level, 1.0).is_none(),
                "{level} {own}"
            );
        }
    }
}

#[test]
fn the_older_rule_leaves_the_oldest_cut_alone_and_falls_to_it_when_not_louder() {
    let mut mixer = Mixer::new(RATE);
    let cannon = older(CANNON_FIRE);
    let shots: Vec<_> = (0..3).map(|_| start(&mut mixer, &cannon, 0.5)).collect();
    assert_eq!(sounding(&mixer, &shots), [false, true, true]);
    let both = older(limit(3, 2, true, true));
    let first = start(&mut mixer, &both, 0.5);
    let second = start(&mut mixer, &both, 0.9);
    // Not louder than the quietest, which is also the oldest.
    let third = start(&mut mixer, &both, 0.5);
    assert_eq!(
        sounding(&mixer, &[first, second, third]),
        [false, true, true]
    );
}

/// Pure counts a copy it has cut until its voices are gone, so a third start in the same frame
/// meets the stopping copy as the quietest, "cuts" it again and leaves two sounding beside it.
#[test]
fn a_stopping_copy_counts_only_where_the_rule_says_so() {
    for counts_stopping in [false, true] {
        let mut mixer = Mixer::new(RATE);
        let rocket = CopyLimit {
            counts_stopping,
            ..older(ROCKET)
        };
        let first = start(&mut mixer, &rocket, 0.2);
        let second = start(&mut mixer, &rocket, 0.9);
        let third = start(&mut mixer, &rocket, 0.5);
        let fourth = start(&mut mixer, &rocket, 0.4);
        assert_eq!(
            sounding(&mixer, &[first, second, third]),
            [false, true, true]
        );
        // Without the stopping copy the quietest is the third, and 0.4 is not louder.
        assert_eq!(fourth.is_some(), counts_stopping);
        mixer.render_tick(10, &mut Vec::new());
        let fifth = start(&mut mixer, &rocket, 0.1);
        assert!(fifth.is_none(), "the stopped copy is gone once its fade is");
    }
}

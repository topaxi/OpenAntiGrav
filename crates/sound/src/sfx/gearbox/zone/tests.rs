use std::collections::BTreeMap;
use std::sync::Arc;

use oag_audio::{Bus, Mixer, Sound};
use oag_core::rng::Rng;

use super::super::{Craft, Inputs, Place, Set};
use super::{Cue, Pair, Phase};
use crate::sfx::copies;
use crate::sfx::layers::CueVoice;

const PLAIN: u64 = 7;
const SHIFTED: u64 = 8;

fn pair() -> Pair {
    let sound = Arc::new(Sound::new(vec![4_000; 4_800], 1, 48_000).expect("a sound"));
    let cue = |id| Cue {
        voices: vec![(
            CueVoice::plain(Arc::clone(&sound), true).limited(&copies::one(id, 2, true, false)),
            12,
            12,
        )],
    };
    [cue(PLAIN), cue(SHIFTED)]
}

fn craft() -> Craft {
    let set = Set {
        zone: BTreeMap::from([(1, Arc::new(pair()))]),
        ..Set::default()
    };
    Craft::new(Arc::new(set), 1).expect("a craft")
}

/// A craft that is not the player's, on a throttle it never reads.
fn inputs(lean: f32, racing: bool, finished: bool) -> Inputs {
    Inputs {
        speed_field: 500.0,
        pedal: 100.0,
        lean,
        player: false,
        racing,
        finished,
        zone: 0,
        internal: false,
        reversing: false,
        height: 5.0,
        lands: false,
        accel_over: false,
        decel_over: false,
    }
}

fn tick(craft: &mut Craft, mixer: &mut Mixer, i: Inputs, on: bool) {
    let actions = craft.tick(
        mixer,
        &mut Rng::new(1),
        i,
        on,
        Place {
            position: [0.0, 0.0, -5.0],
            bus: Bus::Sfx,
            range: None,
        },
        &oag_audio::Listener::at_origin(),
    );
    assert!(actions.is_empty(), "a Zone craft has no box: {actions:?}");
}

fn voices(craft: &Craft, mixer: &Mixer) -> [(f32, f32); 2] {
    craft.zone.voices.each_ref().map(|v| {
        let id = v[0].expect("a voice");
        (
            mixer.gain(id).expect("playing"),
            mixer.pitch(id).expect("playing"),
        )
    })
}

#[test]
fn the_phase_multiplies_each_voice() {
    assert_eq!(Phase::Countdown.gains(), (0.3, 0.2));
    assert_eq!(Phase::Racing.gains(), (1.0, 1.0));
    assert_eq!(Phase::Finished.gains(), (0.1, 0.2));
}

/// The pair holds the box's lean gains and bend times the race phase, for a craft
/// that is not the player's, and keeps sounding past the finish.
#[test]
fn a_zone_craft_holds_its_pair_at_the_lean_gains_and_the_phase() {
    let (mut c, mut m) = (craft(), Mixer::new(48_000));
    tick(&mut c, &mut m, inputs(0.0, false, false), true);
    let grid = voices(&c, &m);
    tick(&mut c, &mut m, inputs(0.0, true, false), true);
    let racing = voices(&c, &m);
    let level = racing[0].0;
    assert!(level > 0.0);
    assert!(
        (grid[0].0 - 0.3 * level).abs() < 1e-6,
        "{grid:?} {racing:?}"
    );
    assert_eq!((grid[1].0, racing[1].0), (0.0, 0.0));

    tick(&mut c, &mut m, inputs(0.5, true, false), true);
    let leaning = voices(&c, &m);
    assert!((leaning[0].0 - 0.975 * level).abs() < 1e-6, "{leaning:?}");
    assert!((leaning[1].0 - 0.025 * level).abs() < 1e-6, "{leaning:?}");
    let semitones = leaning[1].1.log2() * 12.0;
    assert!(
        (semitones + 1.2).abs() < 1e-3,
        "-0.2 * 0.5 of 12: {semitones}"
    );

    tick(&mut c, &mut m, inputs(0.5, false, true), false);
    let over = voices(&c, &m);
    assert!((over[0].0 - 0.0975 * level).abs() < 1e-6, "{over:?}");
    assert!((over[1].0 - 0.005 * level).abs() < 1e-6, "{over:?}");

    tick(&mut c, &mut m, inputs(0.5, false, false), false);
    assert_eq!(c.open_voices(&m), 0, "off and not over: released");
}

/// The bank allows each cue two copies: a third craft cuts one, and the cut one is
/// not posted again until it is released.
#[test]
fn a_third_zone_craft_cannot_pass_the_cue_limit_and_the_cut_one_stays_down() {
    let mut mixer = Mixer::new(48_000);
    let mut crafts = [craft(), craft(), craft()];
    for _ in 0..20 {
        for c in &mut crafts {
            tick(c, &mut mixer, inputs(0.0, true, false), true);
        }
        mixer.render(&mut vec![0.0; 2 * 800]);
    }
    assert_eq!((mixer.copies_of(PLAIN), mixer.copies_of(SHIFTED)), (2, 2));
    let open: Vec<usize> = crafts.iter().map(|c| c.open_voices(&mixer)).collect();
    assert_eq!(open.iter().sum::<usize>(), 4, "{open:?}");
    assert!(open.contains(&0), "{open:?}");
}

/// Each speed-class change multiplies the pair's bend by 1.5, until the pitch word clamps.
#[test]
fn a_zone_speed_class_change_deepens_the_pairs_lean_bend() {
    let set = Set {
        zone: BTreeMap::from([(1, Arc::new(pair()))]),
        gear_ups: &[2, 9, 17],
        ..Set::default()
    };
    let mut c = Craft::new(Arc::new(set), 1).expect("a craft");
    let mut m = Mixer::new(48_000);
    let at = |zone| Inputs {
        zone,
        ..inputs(0.5, true, false)
    };
    let semitones = |c: &mut Craft, m: &mut Mixer, zone| {
        tick(c, m, at(zone), true);
        voices(c, m)[0].1.log2() * 12.0
    };
    for (zone, want) in [(1, -1.2), (2, -1.8), (9, -2.7), (17, -4.05)] {
        let got = semitones(&mut c, &mut m, zone);
        assert!((got - want).abs() < 1e-3, "zone {zone}: {got} for {want}");
    }
    assert!((super::bend_factor(&[2; 16], 90) - 1.5_f32.powi(16)).abs() < 1.0);
}

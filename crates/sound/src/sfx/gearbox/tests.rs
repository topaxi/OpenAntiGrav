use super::*;

/// The craft's speed field as the sound frame builds it from a speed in km/h.
fn field(kmh: f32) -> f32 {
    kmh * oag_core::math::SPEED_FIELD_GAIN
}

fn inputs(speed_field: f32, pedal: f32) -> Inputs {
    Inputs {
        speed_field,
        pedal,
        lean: 0.0,
        player: false,
        racing: true,
        internal: false,
        accel_over: false,
        decel_over: false,
    }
}

fn step(machine: &mut Machine, i: Inputs) -> Vec<Action> {
    machine.step(i, || 2)
}

fn starts(actions: &[Action]) -> Option<Band> {
    actions.iter().find_map(|a| match a {
        Action::Start(band) => Some(*band),
        _ => None,
    })
}

#[test]
fn a_box_that_never_stood_still_stays_in_no_gear_and_silent() {
    let mut machine = Machine::default();
    for _ in 0..30 {
        let actions = step(&mut machine, inputs(field(300.0), 100.0));
        assert_eq!(starts(&actions), None, "{actions:?}");
    }
    assert_eq!(machine.gear(), 0);
}

#[test]
fn the_gears_climb_as_each_acc_pair_ends_and_the_top_two_alternate() {
    let mut machine = Machine::default();
    step(&mut machine, inputs(field(0.0), 0.0));
    assert_eq!(machine.gear(), 1);
    let held_slow = step(&mut machine, inputs(field(5.0), 100.0));
    assert_eq!(held_slow, [Action::StopAll]);

    let mut posted = Vec::new();
    let mut over = false;
    for _ in 0..14 {
        let mut i = inputs(field(200.0), 100.0);
        i.accel_over = over;
        let actions = step(&mut machine, i);
        match starts(&actions) {
            Some(band) => {
                assert!(band.accel);
                posted.push(BANDS[usize::from(band.gear) - 1]);
                over = true;
            }
            None => over = false,
        }
    }
    assert_eq!(
        posted,
        ["Low", "Mid", "High", "High", "vHigh", "High", "vHigh"]
    );
}

#[test]
fn a_release_plays_the_dec_of_the_gear_and_walks_down_to_one() {
    let mut machine = Machine::default();
    step(&mut machine, inputs(field(0.0), 0.0));
    for gear in 0..4 {
        let mut i = inputs(field(200.0), 100.0);
        i.accel_over = gear > 0;
        step(&mut machine, i);
        if gear > 0 {
            step(&mut machine, inputs(field(200.0), 100.0));
        }
    }
    assert_eq!(machine.gear(), 4);

    let mut seen = Vec::new();
    let mut over = false;
    for _ in 0..12 {
        let mut i = inputs(field(200.0), 0.0);
        i.decel_over = over;
        let actions = step(&mut machine, i);
        match starts(&actions) {
            Some(band) => {
                assert!(!band.accel);
                seen.push(band.gear);
                over = true;
            }
            None => over = false,
        }
    }
    assert_eq!(seen, [4, 3, 2, 1, 1, 1]);
}

#[test]
fn the_shifted_voice_comes_in_with_the_lean_to_either_side_and_goes_as_it_levels() {
    for side in [1.0, -1.0] {
        let mut machine = Machine::default();
        let mut lean = |size: f32| {
            let mut i = inputs(field(200.0), 100.0);
            i.lean = side * size;
            step(&mut machine, i);
            (machine.gains(), machine.bend())
        };
        let near = |(plain, shifted): (f32, f32), want: f32| {
            assert!((shifted - want).abs() < 1e-6, "{shifted} for {want}");
            assert!((plain - (1.0 - want)).abs() < 1e-6, "{plain} for {want}");
        };
        assert_eq!(lean(0.0), ((1.0, 0.0), 0));
        lean(0.2);
        lean(0.6);
        let (gains, bend) = lean(1.0);
        near(gains, 0.075);
        // A fifth of the full range down, whichever side.
        assert_eq!(bend, -6553);
        // A lean held still moves neither, and the pedal has no say.
        assert_eq!(lean(1.0), (gains, bend));
        near(lean(0.5).0, 0.05);
    }
}

#[test]
fn only_the_player_in_a_running_race_hears_the_press_and_release() {
    let shots = |actions: &[Action]| {
        actions
            .iter()
            .filter_map(|a| match a {
                Action::Shot(s) => Some(*s),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let run = |player, racing, kmh: f32| {
        let mut machine = Machine::default();
        let mut i = inputs(field(kmh), 100.0);
        (i.player, i.racing) = (player, racing);
        let press = shots(&step(&mut machine, i));
        i.pedal = 0.0;
        let release = shots(&step(&mut machine, i));
        (press, release)
    };
    // 150 km/h is below the 300 field and 400 km/h above it at either gain.
    assert_eq!(
        run(true, true, 150.0),
        (vec![Shot::PressLow], vec![Shot::Release])
    );
    assert_eq!(run(true, true, 400.0).0, [Shot::Press]);
    assert_eq!(run(false, true, 150.0), (vec![], vec![]));
    assert_eq!(run(true, false, 150.0), (vec![], vec![]));
}

#[test]
fn the_player_hears_the_change_and_the_cockpit_adds_its_own() {
    let mut machine = Machine::default();
    let mut i = inputs(field(0.0), 0.0);
    i.player = true;
    i.racing = false;
    step(&mut machine, i);
    i.speed_field = field(200.0);
    i.pedal = 100.0;
    i.internal = true;
    let actions = step(&mut machine, i);
    assert_eq!(
        actions,
        [
            Action::StopAll,
            Action::Shot(Shot::GearChange),
            Action::Shot(Shot::GearUp),
            Action::Start(Band {
                accel: true,
                gear: 1,
                variant: 2
            }),
        ]
    );
}

#[test]
fn only_the_five_2048_teams_have_a_ship_number() {
    assert_eq!(ship_number(r"Feisar2048\3"), Some(1));
    assert_eq!(ship_number(r"Qirex2048\5"), Some(2));
    assert_eq!(ship_number(r"Piranha2048\4"), Some(3));
    assert_eq!(ship_number(r"Auricom2048\2"), Some(4));
    assert_eq!(ship_number(r"AG_Systems2048\1"), Some(5));
    assert_eq!(ship_number(r"Assegai\1"), None);
    assert_eq!(
        cue_name(3, 4, true, true, 2),
        "~Ship3_HighAcc_G_2".to_string()
    );
}

#[test]
fn a_lean_lowers_both_band_voices_by_a_fifth_of_their_own_range() {
    let sound = Arc::new(oag_audio::Sound::new(vec![8000; 22_050], 1, 22_050).expect("a sound"));
    let mut bands = Bands::new();
    for (shifted, down) in [(false, 4), (true, 12)] {
        let sound = Arc::clone(&sound);
        bands.insert(("Low", true, shifted, 1), BandSound { sound, down, up: 0 });
    }
    for variant in [2, 3] {
        for shifted in [false, true] {
            let copy = bands[&("Low", true, shifted, 1)].clone();
            bands.insert(("Low", true, shifted, variant), copy);
        }
    }
    let set = Set {
        ships: BTreeMap::from([(1, Arc::new(bands))]),
        shots: BTreeMap::new(),
    };
    let mut craft = Craft::new(Arc::new(set), 1).expect("a craft");
    let (mut mixer, mut rng) = (Mixer::new(48_000), Rng::new(1));
    let mut tick = |i: Inputs| {
        craft.tick(
            &mut mixer,
            &mut rng,
            i,
            true,
            Place {
                position: [0.0; 3],
                bus: Bus::Sfx,
            },
            &oag_audio::Listener::at_origin(),
        );
        [ACCEL_PLAIN, ACCEL_SHIFTED].map(|slot| craft.voices[slot].and_then(|id| mixer.pitch(id)))
    };
    tick(inputs(0.0, 0.0));
    assert_eq!(tick(inputs(field(200.0), 100.0)), [Some(1.0), Some(1.0)]);
    let mut leaning = inputs(field(200.0), 100.0);
    leaning.lean = -1.0;
    let semitones = tick(leaning).map(|pitch| pitch.expect("a playing voice").log2() * 12.0);
    for (got, want) in semitones.into_iter().zip([-0.8, -2.4]) {
        assert!((got - want).abs() < 1e-3, "{got} semitones for {want}");
    }
}

#[test]
fn every_alternate_of_a_bag_plays_once_before_any_plays_again() {
    let (mut bag, mut rng) = (Bag::default(), Rng::new(7));
    let rounds: Vec<Vec<usize>> = (0..20)
        .map(|_| (0..7).map(|_| bag.draw(7, &mut rng)).collect())
        .collect();
    for round in &rounds {
        let mut seen = round.clone();
        seen.sort_unstable();
        assert_eq!(seen, [0, 1, 2, 3, 4, 5, 6], "{round:?}");
    }
    assert!(
        rounds.windows(2).any(|w| w[0] != w[1]),
        "the order never changes"
    );
}

#[test]
fn a_craft_plays_every_gear_down_alternate_before_repeating_one() {
    let sound = Arc::new(oag_audio::Sound::new(vec![8000; 2_205], 1, 22_050).expect("a sound"));
    let gear = vec![vec![CueVoice::plain(sound, false)]; 7];
    let set = Set {
        ships: BTreeMap::from([(1, Arc::new(Bands::new()))]),
        shots: BTreeMap::from([(Shot::Gear, gear)]),
    };
    for seed in 1..4 {
        let mut craft = Craft::new(Arc::new(set.clone()), 1).expect("a craft");
        let (mut mixer, mut rng) = (Mixer::new(48_000), Rng::new(seed));
        let mut posted = 0;
        for n in 0..2_000 {
            // At rest first, which puts the box in gear; then the pedal pumped at speed.
            let (speed, pedal) = match n {
                0..10 => (0.0, 0.0),
                n if n % 20 < 10 => (field(200.0), 100.0),
                _ => (field(200.0), 0.0),
            };
            let mut i = inputs(speed, pedal);
            i.player = true;
            let actions = craft.tick(
                &mut mixer,
                &mut rng,
                i,
                true,
                Place {
                    position: [0.0; 3],
                    bus: Bus::Sfx,
                },
                &oag_audio::Listener::at_origin(),
            );
            posted += actions
                .iter()
                .filter(|a| **a == Action::Shot(Shot::Gear))
                .count();
            if posted >= 7 {
                break;
            }
        }
        assert_eq!(posted, 7, "the box posted too few gear-downs");
        let mut played = craft.gear_bag.played.clone();
        played.sort_unstable();
        assert_eq!(played, [0, 1, 2, 3, 4, 5, 6], "seed {seed}");
    }
}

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
        finished: false,
        zone: 0,
        internal: false,
        reversing: false,
        height: 4.0,
        lands: true,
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
fn a_reversing_player_has_its_pedal_read_as_up() {
    let mut machine = Machine::default();
    step(&mut machine, inputs(field(0.0), 0.0));
    let mut i = inputs(field(200.0), 100.0);
    i.player = true;
    i.racing = true;
    assert!(starts(&step(&mut machine, i)).is_some_and(|band| band.accel));

    i.reversing = true;
    let actions = step(&mut machine, i);
    assert!(actions.contains(&Action::StopAccel), "{actions:?}");
    assert!(
        actions.contains(&Action::Shot(Shot::Release)),
        "{actions:?}"
    );
    assert!(
        starts(&actions).is_none_or(|band| !band.accel),
        "{actions:?}"
    );

    // A rival's box has no such cut.
    let mut rival = Machine::default();
    step(&mut rival, inputs(field(0.0), 0.0));
    i.player = false;
    let actions = step(&mut rival, i);
    assert!(
        starts(&actions).is_some_and(|band| band.accel),
        "{actions:?}"
    );
}

/// Runs `height` for one update of the original's, two ticks of ours.
fn at_height(machine: &mut Machine, mut i: Inputs, height: f32) -> Vec<Action> {
    i.height = height;
    let mut actions = step(machine, i);
    actions.extend(step(machine, i));
    actions
}

fn landed(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|a| matches!(a, Action::Shot(Shot::Land | Shot::LandCockpit)))
}

#[test]
fn a_landing_is_the_players_and_picks_the_view() {
    for (player, lands, internal, want) in [
        (true, true, false, Some(Shot::Land)),
        (true, true, true, Some(Shot::LandCockpit)),
        (false, true, false, None),
        (true, false, false, None),
    ] {
        let mut machine = Machine::default();
        let mut i = inputs(field(200.0), 100.0);
        (i.player, i.lands, i.internal) = (player, lands, internal);
        assert!(!landed(&at_height(&mut machine, i, 4.0)));
        assert!(!landed(&at_height(&mut machine, i, 8.0)));
        let actions = at_height(&mut machine, i, 3.4);
        let got = [Shot::Land, Shot::LandCockpit]
            .into_iter()
            .find(|&shot| actions.contains(&Action::Shot(shot)));
        assert_eq!(got, want, "{actions:?}");
    }
}

#[test]
fn only_the_players_gearbox_is_cut_high_over_the_road() {
    for player in [true, false] {
        let mut machine = Machine::default();
        step(&mut machine, inputs(field(0.0), 0.0));
        let mut i = inputs(field(200.0), 100.0);
        i.player = player;
        at_height(&mut machine, i, 4.0);
        at_height(&mut machine, i, 6.0);
        let high = at_height(&mut machine, i, 6.0);
        assert_eq!(high.contains(&Action::StopAll), player, "{high:?}");
    }
}

#[test]
fn a_resumed_box_starts_its_pair_without_the_gear_change_shots_and_only_once() {
    let mut machine = Machine::default();
    step(&mut machine, inputs(field(0.0), 0.0));
    let mut i = inputs(field(200.0), 100.0);
    i.player = true;
    i.internal = true;
    let first = step(&mut machine, i);
    assert!(first.contains(&Action::Shot(Shot::GearChange)), "{first:?}");
    let first = step(&mut machine, i);
    assert_eq!(starts(&first), None, "a pair is playing");

    machine.resume();
    let resumed = step(&mut machine, i);
    assert!(starts(&resumed).is_some(), "the pair is due: {resumed:?}");
    assert!(
        resumed.iter().all(|a| !matches!(a, Action::Shot(_))),
        "{resumed:?}"
    );
    assert_eq!(starts(&step(&mut machine, i)), None);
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
        bands.insert(
            ("Low", true, shifted, 1),
            BandSound {
                sound,
                limits: Default::default(),
                down,
                up: 0,
            },
        );
    }
    for variant in [2, 3] {
        for shifted in [false, true] {
            let copy = bands[&("Low", true, shifted, 1)].clone();
            bands.insert(("Low", true, shifted, variant), copy);
        }
    }
    let set = Set {
        zone: Default::default(),
        gear_ups: &[],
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
                range: None,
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
        zone: Default::default(),
        gear_ups: &[],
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
                    range: None,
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
        let mut played = craft.machine.gear_bag.played.clone();
        played.sort_unstable();
        assert_eq!(played, [0, 1, 2, 3, 4, 5, 6], "seed {seed}");
    }
}

/// A gear shift goes with its craft: it ends when the craft leaves its engine emitter's range.
#[test]
fn a_shot_follows_its_craft_and_ends_out_of_the_engine_range() {
    let sound = Arc::new(oag_audio::Sound::new(vec![8000; 88_200], 1, 22_050).expect("a sound"));
    let set = Set {
        zone: Default::default(),
        gear_ups: &[],
        ships: BTreeMap::from([(1, Arc::new(Bands::new()))]),
        shots: BTreeMap::from([(Shot::Gear, vec![vec![CueVoice::plain(sound, false)]])]),
    };
    let mut craft = Craft::new(Arc::new(set), 1).expect("a craft");
    let (mut mixer, mut rng) = (Mixer::new(48_000), Rng::new(1));
    let range = Range::new(
        oag_title::EmitterRange {
            inner: 35.0,
            outer: 125.0,
        },
        1.0,
    );
    let mut tick = |x: f32, i: Inputs| {
        let place = Place {
            position: [x, 0.0, 0.0],
            bus: Bus::Sfx,
            range: Some(range),
        };
        let ears = oag_audio::Listener::at_origin();
        craft.tick(&mut mixer, &mut rng, i, true, place, &ears);
        mixer.render_tick(60, &mut Vec::new());
        mixer.voices_on(Bus::Sfx)
    };
    let fast = |pedal| Inputs {
        player: true,
        ..inputs(field(200.0), pedal)
    };
    // At rest first, which puts the box in gear; then the pedal pumped until a shot plays.
    (0..10).for_each(|_| assert_eq!(tick(10.0, inputs(0.0, 0.0)), 0));
    let posted = (0..200).find(|n| tick(10.0, fast(if n % 20 < 10 { 100.0 } else { 0.0 })) > 0);
    assert!(posted.is_some(), "the box posted no gear-down");
    assert!(tick(124.0, fast(0.0)) > 0);
    tick(125.0, fast(0.0));
    for _ in 0..30 {
        assert_eq!(tick(130.0, fast(0.0)), 0, "rings on out of range");
    }
}

pub(in crate::sfx) mod pause {
    use super::*;
    use crate::sfx::{Banks, Cue, Loaded, RaceFrame};
    use crate::tests::psp_boot_fixture;

    const TEAM: &str = r"Feisar2048\3";

    fn banks() -> Banks {
        banks_of_lengths([4.0; VARIANTS])
    }

    /// Banks whose alternate `n` plays for `seconds[n - 1]`, so which alternate a pair drew
    /// decides when its gear ends.
    fn banks_of_lengths(seconds: [f32; VARIANTS]) -> Banks {
        let sound =
            Arc::new(oag_audio::Sound::new(vec![1_000; 44_100 * 4], 1, 44_100).expect("a sound"));
        let mut bands = Bands::new();
        for band in BANDS {
            for accel in [true, false] {
                for shifted in [false, true] {
                    for variant in 1..=VARIANTS as u8 {
                        let length = (44_100.0 * seconds[usize::from(variant) - 1]) as usize;
                        let sound = Arc::new(
                            oag_audio::Sound::new(vec![1_000; length], 1, 44_100).expect("a sound"),
                        );
                        let band_sound = BandSound {
                            limits: Default::default(),
                            sound,
                            down: 0,
                            up: 0,
                        };
                        bands.insert((band, accel, shifted, variant), band_sound);
                    }
                }
            }
        }
        let mut set = Set::default();
        set.ships.insert(1, Arc::new(bands));
        Banks {
            // `race_tick` returns early on banks with no sounds.
            sounds: [(
                Cue::LeachAttach,
                Loaded {
                    waveforms: vec![(Arc::clone(&sound), false)],
                    limits: Default::default(),
                },
            )]
            .into_iter()
            .collect(),
            gearbox: Arc::new(set),
            ..Default::default()
        }
    }

    pub(in crate::sfx) fn frame(banks: &Banks, kmh: f32, pedal: f32) -> RaceFrame<'_> {
        let mut craft = [None; oag_gameplay::MAX_SHIPS];
        craft[0] = Some((
            oag_core::math::Vec3::ZERO,
            kmh / oag_core::math::SPEED_TO_KMH,
        ));
        let mut slot_teams = [None; oag_gameplay::MAX_SHIPS];
        slot_teams[0] = Some(TEAM);
        let mut thrusts = [0.0; oag_gameplay::MAX_SHIPS];
        thrusts[0] = pedal;
        let (emitters, announcer, class_announcer) = Default::default();
        RaceFrame {
            banks,
            emitters: Box::leak(Box::new(emitters)),
            announcer: Box::leak(Box::new(announcer)),
            class_announcer: Box::leak(Box::new(class_announcer)),
            cues: Vec::new(),
            mod_sounds: Vec::new(),
            mod_loops: Vec::new(),
            announcements: Vec::new(),
            class_announcements: Vec::new(),
            listener: oag_audio::Listener::at_origin(),
            craft,
            mod_craft: craft,
            slot_teams,
            player_slot: 0,
            local_seats: Default::default(),
            throttle: pedal,
            thrusts,
            leans: Default::default(),
            zones: [0; oag_gameplay::MAX_SHIPS],
            reversing: false,
            ground_heights: [4.0; oag_gameplay::MAX_SHIPS],
            landing_cue: true,
            speed_class: None,
            internal_view: false,
            projectiles: &const { oag_weapons::projectile::Projectiles::new() },
            running: true,
            shielded: Default::default(),
            exploding: false,
            energy: 100.0,
            air_brakes: Default::default(),
            autopilot_active: false,
            thrust_gated: false,
            sight: oag_race::sight::State::Absent,
            quake_points: [None; 2],
            leach_beams: [None; oag_weapons::projectile::leach_beam::POOL_SIZE],
        }
    }

    fn sounding(audio: &crate::Audio) -> usize {
        let voices = audio.sfx.as_ref().expect("a race");
        let craft = voices.gearbox[0].as_ref().expect("a gearbox for slot 0");
        audio.output().with_mixer(|mixer| craft.open_voices(mixer))
    }

    /// The race frame's height reaches the box: a craft far over the road loses its band voices.
    #[test]
    fn a_craft_high_over_the_road_falls_silent_through_the_race_frame() {
        let banks = banks();
        let (mut audio, ..) = psp_boot_fixture();
        audio.race_tick(frame(&banks, 0.0, 0.0));
        for _ in 0..30 {
            audio.race_tick(frame(&banks, 300.0, 100.0));
            audio.tick();
        }
        assert!(sounding(&audio) > 0, "cruising, the box sounds");
        for _ in 0..6 {
            let mut high = frame(&banks, 300.0, 0.0);
            high.ground_heights = [8.0; oag_gameplay::MAX_SHIPS];
            audio.race_tick(high);
            audio.tick();
        }
        let mut cut = frame(&banks, 25.0, 100.0);
        cut.ground_heights = [8.0; oag_gameplay::MAX_SHIPS];
        audio.race_tick(cut);
        assert_eq!(sounding(&audio), 0);
    }

    /// A pause in a lift-off ends the Dec pair, and the resume starts it again: that start is not
    /// a gear change, so `Ship_Gear` stays silent there and plays on the next one.
    #[test]
    fn a_lift_off_resumed_from_a_pause_starts_its_pair_without_ship_gear() {
        let gear = Action::Shot(Shot::Gear);
        let coasting = |decel_over| Inputs {
            player: true,
            internal: true,
            decel_over,
            ..inputs(field(300.0), 0.0)
        };
        let mut machine = Machine::default();
        step(&mut machine, inputs(0.0, 0.0));
        step(&mut machine, inputs(field(300.0), 100.0));
        assert!(step(&mut machine, coasting(false)).contains(&gear));
        machine.gear_bag.played.push(3);

        let set = Set {
            zone: Default::default(),
            gear_ups: &[],
            ships: BTreeMap::from([(1, Arc::new(Bands::new()))]),
            shots: BTreeMap::new(),
        };
        let mut resumed = Craft::new(Arc::new(set), 1)
            .expect("a craft")
            .with_kept(Kept {
                machine,
                playheads: [None; 4],
            })
            .machine;
        assert_eq!(
            resumed.gear_bag.played,
            [3],
            "the alternates played are kept"
        );
        let actions = step(&mut resumed, coasting(false));
        assert!(
            starts(&actions).is_some_and(|band| !band.accel),
            "{actions:?}"
        );
        assert!(
            !actions
                .iter()
                .any(|a| matches!(a, Action::Shot(Shot::Gear | Shot::GearChange))),
            "{actions:?}"
        );
        step(&mut resumed, coasting(true));
        let next = step(&mut resumed, coasting(false));
        assert!(next.contains(&gear), "{next:?}");
    }

    /// A box built from nothing sits in no gear until the craft stands still with the pedal up,
    /// so a craft cruising at speed was silent after a pause: the voices end with the pause and
    /// the box has to come back as it was.
    #[test]
    fn a_craft_cruising_through_a_pause_sounds_again_on_the_resume() {
        let banks = banks();
        let (mut audio, ..) = psp_boot_fixture();
        audio.race_tick(frame(&banks, 0.0, 0.0));
        for _ in 0..30 {
            audio.race_tick(frame(&banks, 300.0, 100.0));
            audio.tick();
        }
        assert!(sounding(&audio) > 0, "cruising, the box sounds");
        let risen = audio.sfx.as_ref().expect("a race").engines[0].intensity();
        assert!(risen > 0.1, "the engine's volume has risen: {risen}");

        audio.park_race_sfx();
        audio.race_tick(frame(&banks, 300.0, 100.0));
        let back = audio.sfx.as_ref().expect("a race").engines[0].intensity();
        assert!(
            back >= risen,
            "the engine comes back at its volume, not from its floor: {back} against {risen}"
        );
        for _ in 0..30 {
            audio.race_tick(frame(&banks, 300.0, 100.0));
            audio.tick();
        }
        assert!(sounding(&audio) > 0, "and the box sounds after the resume");
    }

    /// Each band voice's gain, pitch and how far into its waveform it stands.
    fn band_voices(audio: &crate::Audio) -> [Option<(f32, f32, f64)>; 4] {
        let voices = audio.sfx.as_ref().expect("a race");
        let craft = voices.gearbox[0].as_ref().expect("a gearbox for slot 0");
        audio.output().with_mixer(|mixer| {
            craft.voices.map(|slot| {
                let id = slot?;
                Some((mixer.gain(id)?, mixer.pitch(id)?, mixer.position(id)?))
            })
        })
    }

    /// A pause ends the gearbox's voices and the resume makes them again, so the pair that was
    /// sounding has to start again where it stood and the alternates drawn after it have to be
    /// the ones an unpaused race draws: a pair of another length ends on another tick, and the
    /// gear climb, and with it which waveform sounds, drifts from the race that never paused.
    /// The gains and pitches come from the kept box and agree; the positions are what the
    /// restart has to keep, to 0.1 ms, which is two frames of the shortest bank.
    #[test]
    fn a_craft_sounds_the_same_through_a_pause_as_it_does_unpaused() {
        let banks = banks_of_lengths([1.0, 1.7, 2.9]);
        let (mut control, ..) = psp_boot_fixture();
        let (mut paused, ..) = psp_boot_fixture();
        for audio in [&mut control, &mut paused] {
            audio.race_tick(frame(&banks, 0.0, 0.0));
            for _ in 0..40 {
                audio.race_tick(frame(&banks, 300.0, 100.0));
                audio.tick();
            }
        }
        paused.park_race_sfx();
        let mut restarts = 0;
        let mut was = band_voices(&control)[0].map(|(_, _, at)| at);
        for tick in 0..600 {
            for audio in [&mut control, &mut paused] {
                audio.race_tick(frame(&banks, 300.0, 100.0));
                audio.tick();
            }
            let (a, b) = (band_voices(&control), band_voices(&paused));
            for (slot, (a, b)) in a.into_iter().zip(b).enumerate() {
                match (a, b) {
                    (None, None) => {}
                    (Some(a), Some(b)) => {
                        assert!(
                            (a.0 - b.0).abs() < 1e-6,
                            "tick {tick} voice {slot}: gain {a:?} {b:?}"
                        );
                        assert!(
                            (a.1 - b.1).abs() < 1e-6,
                            "tick {tick} voice {slot}: pitch {a:?} {b:?}"
                        );
                        assert!(
                            (a.2 - b.2).abs() < 1e-4,
                            "tick {tick} voice {slot}: position {a:?} {b:?}"
                        );
                    }
                    _ => panic!("tick {tick} voice {slot}: {a:?} against {b:?}"),
                }
            }
            let now = a[0].map(|(_, _, at)| at);
            if now < was {
                restarts += 1;
            }
            was = now;
        }
        assert!(
            restarts >= 2,
            "the run saw {restarts} pairs end; it must cover the gear climb"
        );
    }

    /// A seek rebuilds the voices from the state, with no box to keep: a box made from nothing sits
    /// in no gear, so a craft cruising at the seek's tick stayed silent until its next stop.
    #[test]
    fn a_craft_cruising_at_a_seek_sounds_at_once() {
        let banks = banks();
        let (mut audio, ..) = psp_boot_fixture();
        audio.rebuild_race_sfx(frame(&banks, 300.0, 100.0), 600);
        audio.tick();
        assert!(
            sounding(&audio) > 0,
            "the box sounds on the seek's own tick"
        );
        let after = audio.sfx.as_ref().expect("a race").gearbox[0]
            .as_ref()
            .expect("a gearbox for slot 0")
            .machine()
            .gear();
        assert_eq!(after, 1);
        for _ in 0..30 {
            audio.race_tick(frame(&banks, 300.0, 100.0));
            audio.tick();
        }
        assert!(sounding(&audio) > 0, "and goes on sounding");
    }
}

/// The band voices' level on a plain bus carries the stand-in for the authored group; on a
/// group bus the group's own gain is the whole of it.
#[test]
fn a_band_voice_on_a_group_is_not_cut_a_second_time() {
    let sound = Arc::new(oag_audio::Sound::new(vec![8000; 88_200], 1, 22_050).expect("a sound"));
    let mut bands = Bands::new();
    for shifted in [false, true] {
        for variant in [1, 2, 3] {
            bands.insert(
                ("Low", true, shifted, variant),
                BandSound {
                    sound: Arc::clone(&sound),
                    limits: Default::default(),
                    down: 0,
                    up: 0,
                },
            );
        }
    }
    let set = Arc::new(Set {
        zone: Default::default(),
        gear_ups: &[],
        ships: BTreeMap::from([(1, Arc::new(bands))]),
        shots: BTreeMap::new(),
    });
    let rms = |bus: Bus| {
        let mut craft = Craft::new(Arc::clone(&set), 1).expect("a craft");
        let (mut mixer, mut rng) = (Mixer::new(48_000), Rng::new(1));
        let mut out = vec![0.0_f32; 2 * 800];
        let mut heard = Vec::new();
        for i in [inputs(0.0, 0.0), inputs(field(200.0), 100.0)]
            .into_iter()
            .chain(std::iter::repeat_n(inputs(field(200.0), 100.0), 60))
        {
            craft.tick(
                &mut mixer,
                &mut rng,
                i,
                true,
                Place {
                    position: [0.0; 3],
                    bus,
                    range: None,
                },
                &oag_audio::Listener::at_origin(),
            );
            mixer.render(&mut out);
            heard.extend_from_slice(&out);
        }
        (heard.iter().map(|s| s * s).sum::<f32>() / heard.len() as f32).sqrt()
    };
    let (plain, grouped) = (rms(Bus::Sfx), rms(Bus::Group(7)));
    assert!(plain > 0.001, "the band voices are silent");
    let ratio = plain / grouped;
    assert!(
        (ratio - ENGINE_BUS_RATIO).abs() < 0.01,
        "a group bus is {ratio} of the plain one"
    );
}

use super::*;

/// The craft's speed field as the sound frame builds it from a speed in km/h.
fn field(kmh: f32) -> f32 {
    kmh * oag_core::math::SPEED_FIELD_GAIN
}

fn inputs(speed_field: f32, pedal: f32) -> Inputs {
    Inputs {
        speed_field,
        pedal,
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
fn the_shifted_voice_rises_as_the_pedal_falls_and_the_plain_one_as_it_rises() {
    let mut machine = Machine::default();
    assert_eq!(machine.gains(), (1.0, 0.0));
    for pedal in [100.0, 80.0, 60.0, 40.0] {
        step(&mut machine, inputs(field(200.0), pedal));
    }
    let (plain, shifted) = machine.gains();
    assert!((plain - 0.85).abs() < 1e-6, "{plain}");
    assert!((shifted - 0.15).abs() < 1e-6, "{shifted}");
    // A pedal held still moves neither.
    step(&mut machine, inputs(field(200.0), 40.0));
    assert_eq!(machine.gains(), (plain, shifted));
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

mod pause {
    use super::*;
    use crate::sfx::{Banks, Cue, Loaded, RaceFrame};
    use crate::tests::psp_boot_fixture;

    const TEAM: &str = r"Feisar2048\3";

    fn banks() -> Banks {
        let sound =
            Arc::new(oag_audio::Sound::new(vec![1_000; 44_100 * 4], 1, 44_100).expect("a sound"));
        let mut bands = Bands::new();
        for band in BANDS {
            for accel in [true, false] {
                for shifted in [false, true] {
                    for variant in 1..=VARIANTS as u8 {
                        bands.insert((band, accel, shifted, variant), Arc::clone(&sound));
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
                },
            )]
            .into_iter()
            .collect(),
            gearbox: Arc::new(set),
            ..Default::default()
        }
    }

    fn frame(banks: &Banks, kmh: f32, pedal: f32) -> RaceFrame<'_> {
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
            throttle: pedal,
            thrusts,
            internal_view: false,
            projectiles: oag_weapons::projectile::Projectiles::new().slots,
            running: true,
            shielded: Default::default(),
            exploding: false,
            autopilot_active: false,
            thrust_gated: false,
            sight: oag_race::sight::State::Absent,
            quake_point: None,
            leach_beams: [None; oag_weapons::projectile::leach_beam::POOL_SIZE],
        }
    }

    fn sounding(audio: &crate::Audio) -> usize {
        let voices = audio.sfx.as_ref().expect("a race");
        let craft = voices.gearbox[0].as_ref().expect("a gearbox for slot 0");
        audio.output().with_mixer(|mixer| craft.open_voices(mixer))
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
}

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

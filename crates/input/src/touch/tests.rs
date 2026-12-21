use super::*;

const SIZE: (f32, f32) = (2400.0, 1080.0);
const STANDARD: Setup = Setup::new(Scheme::Standard, true);
const EASY_OFF: Setup = Setup::new(Scheme::Easy, false);
const EASY_ZONES: Setup = Setup::new(Scheme::Easy, true);

fn centre(control: Control) -> (f32, f32) {
    layout(SIZE)
        .into_iter()
        .find(|(c, _)| *c == control)
        .map(|(_, r)| r.centre())
        .expect("every control has a rectangle")
}

#[test]
fn every_control_sits_inside_the_window_and_none_overlap() {
    let rects = layout(SIZE);
    for (control, r) in rects.iter().copied() {
        assert!(r.x >= 0.0 && r.y >= 0.0, "{control:?} starts off screen");
        assert!(
            r.x + r.w <= SIZE.0 && r.y + r.h <= SIZE.1,
            "{control:?} runs off"
        );
    }
    for (i, (a, ra)) in rects.iter().enumerate() {
        for (b, rb) in &rects[i + 1..] {
            let apart = ra.x + ra.w <= rb.x
                || rb.x + rb.w <= ra.x
                || ra.y + ra.h <= rb.y
                || rb.y + rb.h <= ra.y;
            assert!(apart, "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn a_control_inside_the_stick_zone_is_a_button_not_the_stick() {
    let mut touches = Touches::default();
    touches.down(1, centre(Control::AirbrakeLeft), SIZE);
    assert!(touches.stick().is_none());
    assert_eq!(touches.reading(SIZE).buttons, Button::L.bit());
    touches.down(2, (300.0, 800.0), SIZE);
    assert!(touches.stick().is_some(), "the stick is still free below");
}

#[test]
fn every_control_keeps_to_the_safe_margins() {
    for (control, r) in layout(SIZE) {
        assert!(r.x >= SAFE_X * SIZE.1 - 0.01, "{control:?} left");
        assert!(
            r.x + r.w <= SIZE.0 - SAFE_X * SIZE.1 + 0.01,
            "{control:?} right"
        );
        assert!(r.y >= SAFE_Y * SIZE.1 - 0.01, "{control:?} top");
        assert!(r.y + r.h <= SIZE.1 * (1.0 - SAFE_Y), "{control:?} bottom");
    }
}

#[test]
fn every_control_is_thumb_sized_by_the_window_height() {
    for (control, r) in layout(SIZE) {
        // The thinnest is ABSORB's bar at 0.11 of the height; the slop adds
        // 0.025 on every side, so a thumb has at least 0.16 to land on.
        assert!(
            r.w >= 0.11 * SIZE.1 - 0.01 && r.h >= 0.11 * SIZE.1 - 0.01,
            "{control:?}"
        );
    }
    let tall = go_rect((1000.0, 500.0), STANDARD);
    let wide = go_rect((2000.0, 500.0), STANDARD);
    assert_eq!(tall.w, wide.w, "the size follows the height, not the width");
}

fn go_at(fx: f32, fy: f32) -> (f32, f32) {
    let r = go_rect(SIZE, STANDARD);
    (r.x + r.w * fx, r.y + r.h * fy)
}

fn live() -> Touches {
    let mut touches = Touches::default();
    touches.set_setup(STANDARD, SIZE);
    touches
}

#[test]
fn go_is_thrust_alone_in_its_core_at_any_height() {
    let core = (GO_ZONE_SIDE + 0.01, 1.0 - GO_ZONE_SIDE - 0.01);
    for (fx, fy) in [
        (0.5, 0.95),
        (core.0, 0.3),
        (core.1, 0.3),
        (0.5, 0.1),
        (core.0, 1.0),
    ] {
        let mut touches = live();
        touches.down(1, go_at(fx, fy), SIZE);
        assert_eq!(
            touches.reading(SIZE).buttons,
            Button::Cross.bit(),
            "{fx},{fy}"
        );
    }
}

#[test]
fn go_adds_an_analogue_brake_in_its_side_wings() {
    let mut touches = live();
    touches.down(1, go_at(0.0, 0.5), SIZE);
    let reading = touches.reading(SIZE);
    assert_eq!(reading.buttons, Button::Cross.bit(), "an axis, not a bit");
    assert!((reading.airbrake_left - 1.0).abs() < 1e-4);
    assert_eq!(reading.airbrake_right, 0.0);
    let mut touches = live();
    touches.down(1, go_at(1.0, 0.0), SIZE);
    let reading = touches.reading(SIZE);
    assert!((reading.airbrake_right - 1.0).abs() < 1e-4);
    assert_eq!(reading.airbrake_left, 0.0);
}

#[test]
fn the_brake_is_zero_on_the_wings_inner_edge_and_full_at_the_outer() {
    for zone in [GoZone::Left, GoZone::Right] {
        let (inner, outer) = match zone {
            GoZone::Left => (GO_ZONE_SIDE, 0.0),
            GoZone::Right => (1.0 - GO_ZONE_SIDE, 1.0),
        };
        for fy in [0.0, 0.5, 1.0] {
            assert_eq!(zone.strength((inner, fy)), 0.0, "inner edge");
            assert!(
                (zone.strength((outer, fy)) - 1.0).abs() < 1e-5,
                "outer edge"
            );
        }
    }
}

#[test]
fn the_brake_only_grows_sliding_out_and_ignores_the_height() {
    let steps = [0.0f32, 0.1, 0.25, 0.5, 0.75, 1.0];
    for zone in [GoZone::Left, GoZone::Right] {
        let x_of = |depth: f32| match zone {
            GoZone::Left => GO_ZONE_SIDE * (1.0 - depth),
            GoZone::Right => 1.0 - GO_ZONE_SIDE * (1.0 - depth),
        };
        let mut last = -1.0f32;
        for &depth in &steps {
            let pull = zone.strength((x_of(depth), 0.5));
            assert!(pull >= last, "{zone:?} {depth}");
            for &fy in &steps {
                assert_eq!(zone.strength((x_of(depth), fy)), pull, "{zone:?} {fy}");
            }
            last = pull;
        }
        assert!(zone.strength((x_of(0.5), 0.5)) > 0.0);
        assert!(zone.strength((x_of(0.5), 0.5)) < zone.strength((x_of(1.0), 0.5)));
    }
}

#[test]
fn a_partial_pull_reaches_the_reading_and_thrust_stays_full() {
    let mut touches = live();
    touches.down(1, go_at(GO_ZONE_SIDE / 2.0, 0.5), SIZE);
    let reading = touches.reading(SIZE);
    assert!(reading.airbrake_left > 0.0 && reading.airbrake_left < 1.0);
    assert_eq!(reading.buttons & Button::Cross.bit(), Button::Cross.bit());
    assert_eq!(reading.airbrake_left, touches.zone_strength(GoZone::Left));
}

#[test]
fn sliding_inside_go_changes_the_zone_without_lifting() {
    let mut touches = live();
    touches.down(1, go_at(0.5, 0.5), SIZE);
    touches.moved(1, go_at(0.1, 0.9), SIZE);
    assert!(touches.zone_down(GoZone::Left));
    touches.moved(1, go_at(0.9, 0.9), SIZE);
    assert!(!touches.zone_down(GoZone::Left) && touches.zone_down(GoZone::Right));
    touches.moved(1, go_at(0.5, 0.9), SIZE);
    assert_eq!(touches.reading(SIZE).buttons, Button::Cross.bit());
}

#[test]
fn a_thumb_in_the_slop_beside_go_still_reads_the_wing() {
    let mut touches = live();
    let r = go_rect(SIZE, STANDARD);
    touches.down(1, (r.x - SIZE.1 * SLOP * 0.5, r.y + r.h / 2.0), SIZE);
    assert!(touches.zone_down(GoZone::Left));
}

#[test]
fn the_zones_are_off_when_the_setting_is() {
    let mut touches = Touches::default();
    touches.set_setup(Setup::new(Scheme::Standard, false), SIZE);
    touches.down(1, go_at(0.5, 0.9), SIZE);
    assert_eq!(touches.reading(SIZE).buttons, Button::Cross.bit());
    assert!(!touches.zone_down(GoZone::Left));
    touches.set_setup(STANDARD, SIZE);
    touches.moved(1, go_at(0.05, 0.5), SIZE);
    assert!(touches.zone_down(GoZone::Left), "turned on mid-hold");
}

#[test]
fn steering_and_go_with_a_brake_are_two_fingers_at_once() {
    let mut touches = live();
    touches.down(1, (300.0, 800.0), SIZE);
    touches.down(2, go_at(0.95, 0.95), SIZE);
    touches.moved(1, (300.0 - SIZE.1 * STICK_RADIUS, 800.0), SIZE);
    let reading = touches.reading(SIZE);
    assert!((reading.stick_x + 1.0).abs() < 1e-3);
    assert_eq!(reading.buttons, Button::Cross.bit());
    assert!(reading.airbrake_right > 0.5, "{}", reading.airbrake_right);
    touches.up(2, SIZE);
    assert_eq!(touches.reading(SIZE).buttons, 0);
    assert!(!touches.zone_down(GoZone::Right));
}

#[test]
fn a_zone_does_not_latch_a_tap_and_the_brake_buttons_still_work_with_zones_off() {
    let mut touches = live();
    touches.down(1, go_at(0.1, 0.9), SIZE);
    assert_eq!(touches.take_taps(), vec![Button::Cross]);
    let mut off = Touches::default();
    off.set_setup(Setup::new(Scheme::Standard, false), SIZE);
    off.down(2, centre(Control::AirbrakeRight), SIZE);
    assert!(off.reading(SIZE).buttons & Button::R.bit() != 0);
}

#[test]
fn the_brake_buttons_exist_only_with_zones_off() {
    let has = |zones: bool, control: Control| {
        layout_for(SIZE, Setup::new(Scheme::Standard, zones))
            .iter()
            .any(|(c, _)| *c == control)
    };
    for control in [Control::AirbrakeLeft, Control::AirbrakeRight] {
        assert!(has(false, control) && !has(true, control));
    }
    let mut on = live();
    let spot = centre(Control::AirbrakeRight);
    assert_eq!(
        control_at(spot, SIZE, STANDARD),
        Some(Control::Accelerate),
        "GO's left wing covers it with zones on"
    );
    on.down(1, spot, SIZE);
    assert_eq!(on.reading(SIZE).airbrake_right, 0.0);
    assert_eq!(
        control_at(spot, SIZE, Setup::new(Scheme::Standard, false)),
        Some(Control::AirbrakeRight)
    );
}

#[test]
fn pause_and_view_take_the_top_left_corner_when_the_brakes_are_in_go() {
    let rects = layout_for(SIZE, STANDARD);
    let pause = rects.iter().find(|(c, _)| *c == Control::Pause).unwrap().1;
    assert!((pause.x - SAFE_X * SIZE.1).abs() < 0.01);
    for (i, (_, a)) in rects.iter().enumerate() {
        assert!(a.x >= SAFE_X * SIZE.1 - 0.01 && a.y >= SAFE_Y * SIZE.1);
        for (_, b) in &rects[i + 1..] {
            let x = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let y = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            assert!(x <= 0.0 || y <= 0.0);
        }
    }
}

fn easy(zones: bool) -> Touches {
    let mut touches = Touches::default();
    touches.set_setup(Setup::new(Scheme::Easy, zones), SIZE);
    touches
}

fn spot(setup: Setup, control: Control) -> (f32, f32) {
    layout_for(SIZE, setup)
        .into_iter()
        .find(|(c, _)| *c == control)
        .expect("on screen")
        .1
        .centre()
}

#[test]
fn thrust_latches_to_the_finger_that_began_on_go() {
    let mut touches = live();
    touches.down(1, go_at(0.5, 0.5), SIZE);
    touches.moved(1, spot(STANDARD, Control::Fire), SIZE);
    assert_eq!(
        touches.reading(SIZE).buttons,
        Button::Cross.bit() | Button::Square.bit(),
        "sliding onto FIRE keeps thrust and fires"
    );
    touches.moved(1, spot(STANDARD, Control::Absorb), SIZE);
    assert_eq!(
        touches.reading(SIZE).buttons,
        Button::Cross.bit() | Button::Circle.bit(),
        "ABSORB absorbs and FIRE lets go"
    );
    touches.moved(1, (go_at(0.5, 0.5).0, 5.0), SIZE);
    assert_eq!(
        touches.reading(SIZE).buttons,
        Button::Cross.bit(),
        "off all buttons"
    );
    touches.up(1, SIZE);
    assert_eq!(touches.reading(SIZE).buttons, 0);
}

#[test]
fn a_finger_that_began_on_fire_does_not_latch_until_it_reaches_go() {
    let mut touches = live();
    touches.down(1, spot(STANDARD, Control::Fire), SIZE);
    assert_eq!(touches.reading(SIZE).buttons, Button::Square.bit());
    touches.moved(1, go_at(0.5, 0.5), SIZE);
    touches.moved(1, (go_at(0.5, 0.5).0, 5.0), SIZE);
    assert_eq!(touches.reading(SIZE).buttons, Button::Cross.bit());
}

#[test]
fn the_column_is_fire_go_absorb_top_to_bottom_and_absorb_is_the_thinnest() {
    let at = |c| {
        layout_for(SIZE, STANDARD)
            .into_iter()
            .find(|(k, _)| *k == c)
            .unwrap()
            .1
    };
    let (fire, go, absorb) = (
        at(Control::Fire),
        at(Control::Accelerate),
        at(Control::Absorb),
    );
    assert!(
        fire.y + fire.h <= go.y && go.y + go.h < absorb.y,
        "a gap each side of GO"
    );
    assert!(
        absorb.h < fire.h && absorb.w == fire.w && (absorb.w - GO_CORE_W * SIZE.1).abs() < 0.01
    );
}

#[test]
fn a_finger_in_go_is_not_stolen_by_the_absorb_slop_below_it() {
    let r = go_rect(SIZE, STANDARD);
    let near_bottom = (r.x + r.w / 2.0, r.y + r.h - 1.0);
    assert_eq!(
        control_at(near_bottom, SIZE, STANDARD),
        Some(Control::Accelerate)
    );
}

#[test]
fn the_brake_reads_full_at_85_percent_depth() {
    let mut touches = live();
    touches.down(1, go_at(GO_ZONE_SIDE * (1.0 - GO_FULL_DEPTH), 0.5), SIZE);
    assert!((touches.reading(SIZE).airbrake_left - 1.0).abs() < 1e-4);
    let mut touches = easy(true);
    touches.down(1, go_at(0.5, 1.0 - EASY_BAND * (1.0 - GO_FULL_DEPTH)), SIZE);
    assert!((touches.brake_pull() - 1.0).abs() < 1e-4);
}

#[test]
fn the_easy_curve_steers_to_full_lock_then_brakes_toward_the_rim() {
    let table = [
        (0.0, 0.0, 0.0),
        (0.3, 0.5, 0.0),
        (0.6, 1.0, 0.0),
        (0.8, 1.0, 0.5),
        (1.0, 1.0, 1.0),
        (-0.8, -1.0, 0.5),
        (1.5, 1.0, 1.0),
    ];
    for (u, steer, brake) in table {
        let (s, b) = easy_curve(u);
        assert!(
            (s - steer).abs() < 1e-5 && (b - brake).abs() < 1e-5,
            "{u}: {s} {b}"
        );
    }
}

fn stick_drag(touches: &mut Touches, dx_of_radius: f32) {
    touches.down(9, (300.0, 800.0), SIZE);
    let reach = SIZE.1 * EASY_STICK_RADIUS * dx_of_radius;
    touches.moved(9, (300.0 + reach, 800.0), SIZE);
}

#[test]
fn the_easy_stick_blends_its_rim_into_the_airbrake_on_that_side() {
    let mut touches = easy(true);
    stick_drag(&mut touches, -0.8);
    let reading = touches.reading(SIZE);
    assert!((reading.stick_x + 1.0).abs() < 1e-4);
    assert!((reading.airbrake_left - 0.5).abs() < 1e-4);
    assert_eq!(reading.airbrake_right, 0.0);
    let mut touches = easy(true);
    stick_drag(&mut touches, 0.4);
    let reading = touches.reading(SIZE);
    assert!(reading.stick_x > 0.5 && reading.stick_x < 1.0);
    assert_eq!((reading.airbrake_left, reading.airbrake_right), (0.0, 0.0));
}

#[test]
fn easys_go_band_brakes_the_steered_side_through_novice_airbrakes() {
    let deep = go_at(0.5, 0.97);
    let mut centred = easy(true);
    centred.down(1, deep, SIZE);
    let both = centred.reading(SIZE);
    assert!(both.airbrake_left > 0.5 && both.airbrake_left == both.airbrake_right);
    let mut right = easy(true);
    right.down(1, deep, SIZE);
    stick_drag(&mut right, 0.5);
    let reading = right.reading(SIZE);
    assert_eq!(
        reading.airbrake_left, 0.0,
        "steering right brakes only the right"
    );
    assert!(reading.airbrake_right > 0.5);
    let mut left = easy(true);
    left.down(1, deep, SIZE);
    stick_drag(&mut left, -0.5);
    let reading = left.reading(SIZE);
    assert_eq!(reading.airbrake_right, 0.0);
    assert!(reading.airbrake_left > 0.5);
    assert_eq!(reading.buttons, Button::Cross.bit());
}

#[test]
fn the_rim_and_the_band_combine_by_the_larger_on_each_side() {
    let mut touches = easy(true);
    touches.down(1, go_at(0.5, 0.97), SIZE);
    stick_drag(&mut touches, -1.0);
    let reading = touches.reading(SIZE);
    assert!(
        (reading.airbrake_left - 1.0).abs() < 1e-4,
        "{}",
        reading.airbrake_left
    );
    assert_eq!(reading.airbrake_right, 0.0);
}

#[test]
fn easy_with_the_zone_off_splits_the_bar_into_brake_and_absorb() {
    let rects = layout_for(SIZE, EASY_OFF);
    assert!(
        !rects
            .iter()
            .any(|(c, _)| matches!(c, Control::AirbrakeLeft | Control::AirbrakeRight)),
        "no separate BRAKE L/R buttons"
    );
    let at = |c| rects.iter().find(|(k, _)| *k == c).unwrap().1;
    let (brake, absorb) = (at(Control::Brake), at(Control::Absorb));
    assert!(brake.x + brake.w <= absorb.x && brake.y == absorb.y);
    let go = go_rect(SIZE, EASY_OFF);
    assert!((brake.w - absorb.w).abs() < 1e-3, "equal halves");
    assert!(
        (brake.w + absorb.w - EASY_BAR_W * SIZE.1).abs() < 1e-3,
        "the bar is as wide as its words need, not as wide as the narrower GO"
    );
    assert!(
        (absorb.x + absorb.w - (go.x + go.w)).abs() < 1e-3,
        "right-aligned with GO"
    );
    assert!(brake.x < go.x, "the bar reaches left past GO");
    // GO is thrust alone in the zone-off mode.
    let mut touches = easy(false);
    touches.down(1, go_at(0.5, 0.97), SIZE);
    assert_eq!(touches.reading(SIZE).airbrake_left, 0.0);
    assert_eq!(touches.reading(SIZE).buttons, Button::Cross.bit());
}

#[test]
fn the_bar_brake_is_a_latched_finger_away_and_picks_the_steered_side() {
    let mut touches = easy(false);
    touches.down(1, go_at(0.5, 0.5), SIZE);
    touches.moved(1, spot(EASY_OFF, Control::Brake), SIZE);
    let reading = touches.reading(SIZE);
    assert_eq!(
        reading.buttons,
        Button::Cross.bit(),
        "thrust held, no L or R bit"
    );
    assert_eq!(
        (reading.airbrake_left, reading.airbrake_right),
        (1.0, 1.0),
        "centred: both"
    );
    stick_drag(&mut touches, 0.5);
    let reading = touches.reading(SIZE);
    assert_eq!((reading.airbrake_left, reading.airbrake_right), (0.0, 1.0));
    touches.moved(1, spot(EASY_OFF, Control::Absorb), SIZE);
    assert_eq!(
        touches.reading(SIZE).buttons,
        Button::Cross.bit() | Button::Circle.bit()
    );
    assert_eq!(touches.reading(SIZE).airbrake_right, 0.0);
}

#[test]
fn a_novice_sim_gets_easys_pull_on_the_right_axis_alone() {
    let mut reading = Reading {
        airbrake_left: 0.7,
        ..Reading::default()
    };
    fold_for_novice_sim(&mut reading);
    assert_eq!((reading.airbrake_left, reading.airbrake_right), (0.0, 0.7));
    let sim = oag_gameplay::controls::novice_airbrakes(reading.airbrake_right, -1.0);
    assert_eq!(sim, (0.7, 0.0), "the sim sides it off the steering again");
}

#[test]
fn scheme_tokens_round_trip() {
    for scheme in [Scheme::Standard, Scheme::Easy] {
        assert_eq!(Scheme::parse(scheme.name()), Some(scheme));
    }
    assert_eq!(Scheme::parse("nope"), None);
    assert_eq!(Scheme::default(), Scheme::Standard);
}

fn latched_at(setup: Setup, to: (f32, f32)) -> Touches {
    let mut touches = Touches::default();
    touches.set_setup(setup, SIZE);
    touches.down(1, go_at(0.5, 0.5), SIZE);
    touches.moved(1, to, SIZE);
    touches
}

#[test]
fn the_brake_carries_on_past_gos_edge_like_a_stick_held_past_its_ring() {
    let go = go_rect(SIZE, STANDARD);
    let left_of_go = (go.x - 0.2 * SIZE.1, go.y + go.h * 0.95);
    let reading = latched_at(STANDARD, left_of_go).reading(SIZE);
    assert!(
        (reading.airbrake_left - 1.0).abs() < 1e-4,
        "{}",
        reading.airbrake_left
    );
    assert_eq!(reading.airbrake_right, 0.0);
    assert_eq!(reading.buttons, Button::Cross.bit(), "thrust stays on");
    let above_the_wing = (go.x - 0.02 * SIZE.1, go.y - 0.15 * SIZE.1);
    let reading = latched_at(STANDARD, above_the_wing).reading(SIZE);
    assert!((reading.airbrake_left - 1.0).abs() < 1e-4);
    let right_of_go = (go.x + go.w + 0.2 * SIZE.1, go.y + go.h * 0.95);
    let reading = latched_at(STANDARD, right_of_go).reading(SIZE);
    assert!((reading.airbrake_right - 1.0).abs() < 1e-4);
}

#[test]
fn coming_back_inside_go_returns_the_brake_to_analogue() {
    let go = go_rect(SIZE, STANDARD);
    let mut touches = latched_at(STANDARD, (go.x - 0.2 * SIZE.1, go.y + go.h * 0.95));
    assert!((touches.reading(SIZE).airbrake_left - 1.0).abs() < 1e-4);
    touches.moved(1, go_at(GO_ZONE_SIDE / 2.0, 0.8), SIZE);
    let partial = touches.reading(SIZE).airbrake_left;
    assert!(partial > 0.0 && partial < 1.0, "{partial}");
    touches.moved(1, go_at(0.5, 0.8), SIZE);
    assert_eq!(touches.reading(SIZE).airbrake_left, 0.0, "the dead centre");
}

#[test]
fn a_full_brake_on_either_side_never_reaches_fire_or_absorb() {
    let go = go_rect(SIZE, STANDARD);
    for fy in [0.0, 0.5, 1.0] {
        for (fx, past) in [(0.0, -0.3), (1.0, 0.3)] {
            for to in [
                go_at(fx, fy),
                (go.x + go.w * fx + past * SIZE.1, go.y + go.h * fy),
            ] {
                let touches = latched_at(STANDARD, to);
                let reading = touches.reading(SIZE);
                assert_eq!(reading.buttons, Button::Cross.bit(), "{fx},{fy} {to:?}");
                assert!(reading.airbrake_left.max(reading.airbrake_right) > 0.99);
                assert!(!touches.is_down(Control::Fire) && !touches.is_down(Control::Absorb));
            }
        }
    }
}

#[test]
fn fire_and_absorb_sit_over_gos_core_clear_of_its_wings() {
    let go = go_rect(SIZE, STANDARD);
    let wing = go.w * GO_ZONE_SIDE;
    for control in [Control::Fire, Control::Absorb] {
        let r = layout_for(SIZE, STANDARD)
            .into_iter()
            .find(|(c, _)| *c == control)
            .unwrap()
            .1;
        assert!((r.x - (go.x + wing)).abs() < 0.01, "{control:?}");
        assert!(
            (r.x + r.w - (go.x + go.w - wing)).abs() < 0.01,
            "{control:?}"
        );
    }
}

#[test]
fn a_latched_finger_still_rolls_from_a_wing_onto_absorb() {
    let touches = latched_at(STANDARD, {
        let absorb = layout_for(SIZE, STANDARD)
            .into_iter()
            .find(|(c, _)| *c == Control::Absorb)
            .unwrap()
            .1;
        (absorb.x + 4.0, absorb.centre().1)
    });
    let reading = touches.reading(SIZE);
    assert_eq!(reading.buttons, Button::Cross.bit() | Button::Circle.bit());
    assert_eq!(reading.airbrake_left, 0.0, "ABSORB is under the core");
}

#[test]
fn easys_band_pull_carries_on_past_gos_bottom_and_still_picks_the_steered_side() {
    let go = go_rect(SIZE, STANDARD);
    let mut touches = latched_at(EASY_ZONES, (go.x + go.w * 0.5, go.y + go.h + 0.2 * SIZE.1));
    assert!((touches.brake_pull() - 1.0).abs() < 1e-4);
    stick_drag(&mut touches, -0.5);
    let reading = touches.reading(SIZE);
    assert!((reading.airbrake_left - 1.0).abs() < 1e-4);
    assert_eq!(reading.airbrake_right, 0.0);
    touches.moved(1, go_at(0.5, 0.1), SIZE);
    assert_eq!(touches.brake_pull(), 0.0, "back above the band");
}

fn rect_of(setup: Setup, control: Control) -> Rect {
    layout_for(SIZE, setup)
        .into_iter()
        .find(|(c, _)| *c == control)
        .expect("on screen")
        .1
}

/// The sizes before 2026-10-26: GO a 0.36 square, wings 0.14 each side.
const OLD_GO: f32 = 0.36;

#[test]
fn go_is_30_percent_narrower_and_15_percent_lower_in_every_layout() {
    let setups = [
        STANDARD,
        Setup::new(Scheme::Standard, false),
        EASY_OFF,
        EASY_ZONES,
    ];
    for setup in setups {
        let go = go_rect(SIZE, setup);
        assert!((go.h - GO_CORE_H * SIZE.1).abs() < 0.01, "{setup:?} height");
        let drop = 1.0 - go.h / (OLD_GO * SIZE.1);
        assert!(
            (0.10..=0.20).contains(&drop),
            "{setup:?} height drop {drop}"
        );
    }
    let drop = 1.0 - GO_CORE_W / OLD_GO;
    assert!((0.25..=0.33).contains(&drop), "core width drop {drop}");
    for setup in setups
        .into_iter()
        .filter(|s| !(s.scheme == Scheme::Standard && s.zones))
    {
        let go = go_rect(SIZE, setup);
        assert!((go.w - GO_CORE_W * SIZE.1).abs() < 0.01, "{setup:?} width");
    }
}

#[test]
fn the_brake_wings_keep_their_width_while_the_core_narrows() {
    assert_eq!(
        GO_WING, 0.14,
        "the wing is a thumb's reach, not a share of GO"
    );
    let go = go_rect(SIZE, STANDARD);
    assert!((go.w - (GO_CORE_W + 2.0 * GO_WING) * SIZE.1).abs() < 0.01);
    assert!(
        (go.w * GO_ZONE_SIDE - GO_WING * SIZE.1).abs() < 0.01,
        "a wing is {} px, was {} px",
        go.w * GO_ZONE_SIDE,
        0.14 * SIZE.1
    );
    let wing = GO_WING * SIZE.1;
    let pull = |x: f32| {
        let mut touches = live();
        touches.down(1, (x, go.y + go.h / 2.0), SIZE);
        touches.reading(SIZE).airbrake_left
    };
    assert!(pull(go.x + wing) < 1e-4, "zero at the wing's inner edge");
    assert!((pull(go.x + wing * (1.0 - GO_FULL_DEPTH)) - 1.0).abs() < 1e-4);
    assert!((pull(go.x) - 1.0).abs() < 1e-4);
    let half = pull(go.x + wing * 0.5);
    assert!(half > 0.4 && half < 0.7, "{half}");
}

#[test]
fn go_keeps_its_centre_and_the_column_stays_in_the_window() {
    for setup in [STANDARD, EASY_OFF] {
        let go = go_rect(SIZE, setup);
        assert!((go.centre().1 - 0.52 * SIZE.1).abs() < 0.01, "{setup:?}");
    }
    let fire = rect_of(STANDARD, Control::Fire);
    let absorb = rect_of(STANDARD, Control::Absorb);
    let go = go_rect(SIZE, STANDARD);
    assert!(
        (go.y - (fire.y + fire.h) - 0.02 * SIZE.1).abs() < 0.01,
        "FIRE gap"
    );
    assert!(
        (absorb.y - (go.y + go.h) - 0.03 * SIZE.1).abs() < 0.01,
        "ABSORB gap"
    );
    assert!(
        fire.y >= 0.14 * SIZE.1 && absorb.y + absorb.h <= 0.84 * SIZE.1,
        "the column is no nearer the corner readouts than it was"
    );
}

#[test]
fn the_separate_brake_beside_go_stays_centred_on_it() {
    let off = Setup::new(Scheme::Standard, false);
    let go = go_rect(SIZE, off);
    let brake = rect_of(off, Control::AirbrakeRight);
    assert!((brake.centre().1 - go.centre().1).abs() < 0.01);
    assert!(brake.x + brake.w < go.x, "left of GO");
}

#[test]
fn the_easy_bar_halves_are_thumb_sized_and_clear_of_go() {
    let go = go_rect(SIZE, EASY_OFF);
    for control in [Control::Brake, Control::Absorb] {
        let r = rect_of(EASY_OFF, control);
        assert!(r.w >= 0.16 * SIZE.1 && r.h >= 0.11 * SIZE.1, "{control:?}");
        assert!(r.y >= go.y + go.h, "{control:?} under GO");
        assert!(
            r.x + r.w <= SIZE.0 - SAFE_X * SIZE.1 + 0.01,
            "{control:?} margin"
        );
    }
    let mut touches = easy(false);
    touches.down(1, spot(EASY_OFF, Control::Brake), SIZE);
    assert!(touches.is_down(Control::Brake) && !touches.is_down(Control::Accelerate));
}

#[test]
fn in_a_zone_battle_the_fire_button_is_boost_and_absorb_stays() {
    let zone_battle = STANDARD.with_boost(true);
    let mut touches = Touches::default();
    touches.set_setup(zone_battle, SIZE);
    touches.down(1, spot(zone_battle, Control::Fire), SIZE);
    assert_eq!(touches.reading(SIZE).buttons, Button::Triangle.bit());
    assert_eq!(touches.take_taps(), [Button::Triangle]);
    touches.up(1, SIZE);
    touches.down(2, spot(zone_battle, Control::Absorb), SIZE);
    assert_eq!(touches.reading(SIZE).buttons, Button::Circle.bit());
}

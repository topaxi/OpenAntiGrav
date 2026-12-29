use crate::{Button, Controls, pad};
use oag_core::repeat::{DeviceNav, MenuNav, REPEAT_EVERY, REPEAT_FIRST};
use winit::keyboard::{Key, NamedKey};

const DT: f32 = 1.0 / 60.0;

fn held_pad(held: u32, stick: (f32, f32)) -> pad::PadState {
    pad::PadState {
        held,
        stick_x: stick.0,
        stick_y: stick.1,
        ..pad::PadState::default()
    }
}

/// Ticks of a menu's `Controls` with `state` held, as the presses the front end sees
/// of `button` (one entry per tick).
fn presses(
    controls: &mut Controls,
    state: pad::PadState,
    ticks: usize,
    button: Button,
) -> Vec<bool> {
    (0..ticks)
        .map(|_| {
            controls.merge_one(state);
            controls.buttons().is_pressed(button)
        })
        .collect()
}

fn count(presses: &[bool]) -> usize {
    presses.iter().filter(|&&p| p).count()
}

#[test]
fn a_held_pad_direction_presses_at_once_then_after_the_delay_then_steadily() {
    let mut controls = Controls::without_pad();
    controls.set_menu_nav(true);
    let down = presses(
        &mut controls,
        held_pad(Button::Down.bit(), (0.0, 0.0)),
        60,
        Button::Down,
    );
    let at: Vec<usize> = down
        .iter()
        .enumerate()
        .filter(|(_, p)| **p)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(at[0], 0, "the press itself");
    let first = (REPEAT_FIRST / DT).round() as usize;
    assert!(
        (first - 1..=first + 1).contains(&at[1]),
        "first repeat near {first} ticks, got {at:?}"
    );
    let every = (REPEAT_EVERY / DT).round() as usize;
    for pair in at[1..].windows(2) {
        assert!(
            (every - 1..=every + 1).contains(&(pair[1] - pair[0])),
            "steady {every} ticks, got {at:?}"
        );
    }
    assert!(
        count(&down) >= 4,
        "a second of holding steps several rows: {at:?}"
    );
}

#[test]
fn a_held_direction_outside_a_menu_presses_once() {
    let mut controls = Controls::without_pad();
    let down = presses(
        &mut controls,
        held_pad(Button::Down.bit(), (0.0, 0.0)),
        60,
        Button::Down,
    );
    assert_eq!(count(&down), 1);
}

#[test]
fn a_held_keyboard_direction_gets_no_second_repeat() {
    let mut controls = Controls::without_pad();
    controls.set_menu_nav(true);
    controls.set_key(&Key::Named(NamedKey::ArrowDown), true);
    let down = presses(&mut controls, pad::PadState::default(), 60, Button::Down);
    assert_eq!(
        count(&down),
        1,
        "the operating system repeats a key, not us"
    );
}

#[test]
fn letting_go_restarts_the_delay() {
    let mut controls = Controls::without_pad();
    controls.set_menu_nav(true);
    let held = held_pad(Button::Down.bit(), (0.0, 0.0));
    presses(&mut controls, held, 20, Button::Down);
    presses(&mut controls, pad::PadState::default(), 1, Button::Down);
    let again = presses(&mut controls, held, 20, Button::Down);
    assert_eq!(count(&again), 1, "a new hold waits the first delay again");
}

#[test]
fn a_stick_inside_the_threshold_presses_nothing() {
    let mut controls = Controls::without_pad();
    controls.set_menu_nav(true);
    for stick in [(0.0, -0.49), (0.3, 0.0), (0.49, 0.49), (0.0, 0.0)] {
        let mut all = 0;
        for button in [Button::Up, Button::Down, Button::Left, Button::Right] {
            all += count(&presses(&mut controls, held_pad(0, stick), 90, button));
        }
        assert_eq!(all, 0, "{stick:?} stepped");
    }
}

#[test]
fn a_stick_across_the_threshold_steps_once_then_repeats() {
    let mut controls = Controls::without_pad();
    controls.set_menu_nav(true);
    let down = presses(&mut controls, held_pad(0, (0.0, -0.9)), 60, Button::Down);
    assert!(
        down[0],
        "up is +y, so -y is down, and the cross steps at once"
    );
    assert_eq!(count(&down[1..20]), 0, "then waits the delay");
    assert!(count(&down) >= 4, "and repeats: {down:?}");
    let right = presses(&mut controls, held_pad(0, (0.9, 0.0)), 1, Button::Right);
    assert_eq!(right, [true], "a new direction presses at once");
}

#[test]
fn a_stick_between_the_two_thresholds_neither_presses_nor_lets_go() {
    let mut controls = Controls::without_pad();
    controls.set_menu_nav(true);
    let first = presses(&mut controls, held_pad(0, (0.0, 0.8)), 1, Button::Up);
    assert_eq!(first, [true]);
    let settle = presses(&mut controls, held_pad(0, (0.0, 0.4)), 10, Button::Up);
    assert_eq!(count(&settle), 0, "between the thresholds the press holds");
    let held = controls.buttons().is_held(Button::Up);
    assert!(held, "still pressing");
    presses(&mut controls, held_pad(0, (0.0, 0.3)), 1, Button::Up);
    assert!(
        !controls.buttons().is_held(Button::Up),
        "below the lower threshold lets go"
    );
    let again = presses(&mut controls, held_pad(0, (0.0, 0.4)), 1, Button::Up);
    assert_eq!(again, [false], "and 0.4 no longer presses");
}

#[test]
fn a_diagonal_stick_presses_its_dominant_axis_only() {
    let mut controls = Controls::without_pad();
    controls.set_menu_nav(true);
    let snapshot = controls.merge_one(held_pad(0, (0.7, 0.8)));
    assert!(snapshot.buttons.is_pressed(Button::Up));
    assert!(!snapshot.buttons.is_pressed(Button::Right));
}

#[test]
fn the_stick_presses_nothing_outside_a_menu() {
    let mut controls = Controls::without_pad();
    let snapshot = controls.merge_one(held_pad(0, (0.0, -1.0)));
    assert!(!snapshot.buttons.is_pressed(Button::Down));
    assert_eq!(snapshot.stick_y, -1.0, "and still steers");
}

#[test]
fn a_repeat_is_a_press_edge_and_only_that() {
    let mut nav = MenuNav::default();
    let held = Button::Left.bit();
    let mut fires = Vec::new();
    for _ in 0..40 {
        fires.push(nav.step(DT, held, (0.0, 0.0)).fires);
    }
    assert_eq!(fires[0], 0, "the press is the button's own edge");
    assert!(fires.iter().any(|&f| f == Button::Left.bit()));
    assert!(fires.iter().all(|&f| f & !Button::Left.bit() == 0));
}

/// Two seats' pads: the second's held d-pad repeats, its stick presses once on entry, and a d-pad
/// press is not doubled, the pad's own event being it.
#[test]
fn each_device_repeats_and_takes_the_stick_on_its_own() {
    let mut nav = DeviceNav::<u8>::default();
    let right = Button::Right.bit();
    let down = Button::Down.bit();
    assert_eq!(
        nav.step(0.1, &[(1, 0, (0.0, 0.0)), (2, right, (0.0, 0.0))]),
        []
    );
    let mut fired = Vec::new();
    for _ in 0..6 {
        fired.extend(nav.step(0.1, &[(1, 0, (0.0, 0.0)), (2, right, (0.0, 0.0))]));
    }
    assert_eq!(fired[0], (2, right), "{fired:?}");
    assert!(fired.iter().all(|press| *press == (2, right)), "{fired:?}");
    assert_eq!(nav.step(0.1, &[(2, 0, (0.0, -1.0))]), [(2, down)]);
    assert_eq!(nav.step(0.1, &[(2, 0, (0.0, -1.0))]), []);
}

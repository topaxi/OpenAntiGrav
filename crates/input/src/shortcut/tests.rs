use gilrs::Button as Pad;
use winit::keyboard::KeyCode;

use super::*;

const PAD: Device = Device::Pad(0);

fn bound(entries: &[&str]) -> Tracker {
    let entries: Vec<String> = entries.iter().map(ToString::to_string).collect();
    let mut tracker = Tracker::default();
    tracker.set(Shortcut::from_store(&entries).expect("readable entries"));
    tracker
}

fn pad(tracker: &mut Tracker, button: Pad, down: bool) {
    tracker.pad(PAD, PadControl::Named(button), down);
}

fn key(tracker: &mut Tracker, code: KeyCode, text: &str, down: bool) {
    tracker.key(PhysicalKey::Code(code), &Key::Character(text.into()), down);
}

#[test]
fn unbound_never_fires() {
    let mut tracker = Tracker::default();
    pad(&mut tracker, Pad::Select, true);
    key(&mut tracker, KeyCode::KeyG, "g", true);
    assert!(!tracker.take_fired());
}

#[test]
fn one_button_fires_once_for_each_press() {
    let mut tracker = bound(&["pad:RightThumb"]);
    pad(&mut tracker, Pad::RightThumb, true);
    assert!(tracker.take_fired());
    pad(&mut tracker, Pad::RightThumb, true);
    assert!(!tracker.take_fired(), "still the same press");
    pad(&mut tracker, Pad::RightThumb, false);
    pad(&mut tracker, Pad::RightThumb, true);
    assert!(tracker.take_fired());
}

#[test]
fn a_combination_fires_when_its_last_button_goes_down_in_any_order() {
    for order in [
        [Pad::Select, Pad::RightThumb],
        [Pad::RightThumb, Pad::Select],
    ] {
        let mut tracker = bound(&["pad:Select", "pad:RightThumb"]);
        pad(&mut tracker, order[0], true);
        assert!(!tracker.take_fired(), "half of it");
        pad(&mut tracker, Pad::South, true);
        assert!(!tracker.take_fired(), "another button");
        pad(&mut tracker, order[1], true);
        assert!(tracker.take_fired());
        pad(&mut tracker, Pad::North, true);
        assert!(!tracker.take_fired(), "a further button while it is held");
    }
}

#[test]
fn two_pads_do_not_make_one_combination() {
    let mut tracker = bound(&["pad:Select", "pad:RightThumb"]);
    pad(&mut tracker, Pad::Select, true);
    tracker.pad(Device::Pad(1), PadControl::Named(Pad::RightThumb), true);
    assert!(!tracker.take_fired());
}

#[test]
fn a_reading_takes_what_was_held_together_and_not_the_button_that_opened_it() {
    let mut tracker = Tracker::default();
    pad(&mut tracker, Pad::South, true);
    tracker.begin_reading();
    pad(&mut tracker, Pad::South, false);
    assert_eq!(tracker.take_read(), None);
    pad(&mut tracker, Pad::Select, true);
    pad(&mut tracker, Pad::RightThumb, true);
    assert_eq!(tracker.take_read(), None, "nothing was let go yet");
    pad(&mut tracker, Pad::Select, false);
    let read = tracker.take_read().expect("a combination");
    assert_eq!(read.label().as_deref(), Some("SELECT + R3"));
    assert_eq!(read.store(), ["pad:Select", "pad:RightThumb"]);
    assert_eq!(Shortcut::from_store(&read.store()), Ok(read));
    assert!(!tracker.is_reading());
}

#[test]
fn a_key_that_changes_its_name_while_held_still_comes_up() {
    let mut tracker = bound(&["key:3"]);
    key(&mut tracker, KeyCode::Digit3, "3", true);
    assert!(tracker.take_fired());
    key(&mut tracker, KeyCode::Digit3, "#", false);
    key(&mut tracker, KeyCode::Digit3, "3", true);
    assert!(tracker.take_fired());
}

#[test]
fn losing_the_focus_lets_go_of_every_control() {
    let mut tracker = bound(&["pad:Select", "pad:RightThumb"]);
    pad(&mut tracker, Pad::Select, true);
    tracker.release(None);
    pad(&mut tracker, Pad::RightThumb, true);
    assert!(!tracker.take_fired());
}

#[test]
fn the_keys_that_leave_a_page_and_the_window_key_cannot_be_bound() {
    for named in [NamedKey::Escape, NamedKey::BrowserBack, NamedKey::F11] {
        assert_eq!(Control::of_key(&Key::Named(named)), None);
    }
    assert_eq!(
        Control::of_key(&Key::Named(NamedKey::F9)),
        Some(Control::Key("F9".into()))
    );
}

#[test]
fn an_unreadable_entry_unbinds_the_whole_list() {
    let entries = ["pad:Select".to_string(), "pad:Nonsense".to_string()];
    assert!(Shortcut::from_store(&entries).is_err());
    assert!(Shortcut::from_store(&["F9".to_string()]).is_err());
    assert_eq!(Shortcut::from_store(&[]), Ok(Shortcut::default()));
}

use super::*;
use winit::dpi::PhysicalPosition;

fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
    Touch {
        device_id: winit::event::DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    }
}

#[test]
fn a_click_between_ticks_is_delivered_once_on_the_next() {
    let mut window = Window::default();
    window.cursor_moved(10.0, 20.0);
    window.button(MouseButton::Left, ElementState::Pressed);
    window.button(MouseButton::Left, ElementState::Released);
    let tick = window.take();
    assert_eq!(tick.at, Some((10.0, 20.0)));
    assert!(tick.moved && tick.clicked && !tick.back);
    let next = window.take();
    assert_eq!(next.at, Some((10.0, 20.0)), "the position persists");
    assert!(next.is_idle(), "the click does not: {next:?}");
}

#[test]
fn the_right_button_is_back_and_a_release_alone_is_nothing() {
    let mut window = Window::default();
    window.button(MouseButton::Right, ElementState::Released);
    assert!(window.take().is_idle());
    window.button(MouseButton::Right, ElementState::Pressed);
    assert!(window.take().back);
}

#[test]
fn a_wheel_up_moves_the_cursor_up_and_pixels_accumulate_to_detents() {
    let mut window = Window::default();
    window.wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    assert_eq!(window.take().scroll, -1);
    window.wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
        0.0, -30.0,
    )));
    assert_eq!(window.take().scroll, 0, "not a whole detent yet");
    window.wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
        0.0, -30.0,
    )));
    assert_eq!(window.take().scroll, 1, "the remainder was carried");
}

#[test]
fn a_touch_down_reports_where_the_finger_landed_on_that_tick_only() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 50.0));
    window.touch(touch(1, TouchPhase::Moved, 160.0, 50.0));
    let tick = window.take();
    assert_eq!(tick.press_at, Some((100.0, 50.0)), "not where it moved to");
    assert_eq!(window.take().press_at, None);
}

#[test]
fn a_tap_reports_on_lift_as_a_move_and_a_click_and_then_is_nowhere() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 50.0));
    let tick = window.take();
    assert_eq!(tick.at, None, "nothing is decided at touch-down");
    assert!(tick.pressed && !tick.moved && !tick.clicked, "{tick:?}");
    window.touch(touch(1, TouchPhase::Moved, 104.0, 52.0));
    assert!(window.take().is_idle(), "within the threshold");
    window.touch(touch(1, TouchPhase::Ended, 104.0, 52.0));
    let tick = window.take();
    assert_eq!(tick.at, Some((100.0, 50.0)), "where it landed, not lifted");
    assert!(tick.moved && tick.clicked && tick.released);
    let after = window.take();
    assert_eq!(after.at, None);
    assert!(after.moved && !after.clicked, "{after:?}");
}

#[test]
fn a_drag_past_the_threshold_scrolls_and_never_clicks() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 100.0));
    window.touch(touch(1, TouchPhase::Moved, 100.0, 80.0));
    let tick = window.take();
    assert!(tick.pressed);
    assert_eq!(tick.drag, (0.0, -20.0), "the whole travel, once past it");
    assert_eq!(tick.at, None);
    assert!(!tick.clicked && !tick.moved);
    // Coming back inside the threshold does not turn it into a tap.
    window.touch(touch(1, TouchPhase::Moved, 100.0, 95.0));
    assert_eq!(window.take().drag, (0.0, 15.0));
    window.touch(touch(1, TouchPhase::Ended, 100.0, 98.0));
    let tick = window.take();
    assert!(
        tick.released && !tick.clicked && !tick.moved && tick.at.is_none(),
        "a lifted drag is not a tap: {tick:?}"
    );
    assert_eq!(tick.drag, (0.0, 3.0), "the travel up to the lift counts");
}

#[test]
fn a_cancelled_touch_is_nothing() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 100.0));
    window.take();
    window.touch(touch(1, TouchPhase::Cancelled, 100.0, 100.0));
    let tick = window.take();
    assert!(
        tick.released && !tick.clicked && tick.at.is_none(),
        "{tick:?}"
    );
    assert!(window.take().is_idle());
}

#[test]
fn touch_mode_lasts_until_another_device_speaks() {
    let mut window = Window::default();
    assert!(!window.touch_spoke_last());
    window.touch(touch(1, TouchPhase::Started, 100.0, 50.0));
    window.touch(touch(1, TouchPhase::Ended, 100.0, 50.0));
    window.take();
    assert!(window.touch_spoke_last(), "a lifted finger is still touch");
    window.other_device();
    assert!(!window.touch_spoke_last());
    window.touch(touch(2, TouchPhase::Started, 100.0, 50.0));
    window.cursor_moved(1.0, 2.0);
    assert!(!window.touch_spoke_last(), "the mouse takes it back");
}

#[test]
fn only_the_mouse_draws_a_cursor_and_it_returns_when_the_mouse_moves() {
    let mut window = Window::default();
    assert_eq!(window.cursor_at(), None, "nothing has spoken yet");
    window.cursor_moved(10.0, 20.0);
    assert_eq!(window.cursor_at(), Some((10.0, 20.0)));
    // A finger is its own pointer: the models see it, the arrow does not.
    window.touch(touch(1, TouchPhase::Started, 100.0, 50.0));
    assert_eq!(window.cursor_at(), None);
    window.touch(touch(1, TouchPhase::Ended, 100.0, 50.0));
    assert_eq!(window.take().at, Some((100.0, 50.0)));
    assert_eq!(window.cursor_at(), None);
    window.cursor_moved(12.0, 22.0);
    assert_eq!(window.cursor_at(), Some((12.0, 22.0)));
    // A key or a pad hides it where it is; the position is kept, so the
    // models still know where the mouse is, and a wheel turn or a click
    // brings the arrow back as much as a move does.
    window.other_device();
    assert_eq!(window.cursor_at(), None);
    assert_eq!(window.take().at, Some((12.0, 22.0)));
    window.wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    assert_eq!(window.cursor_at(), Some((12.0, 22.0)));
    window.other_device();
    window.button(MouseButton::Left, ElementState::Pressed);
    assert_eq!(window.cursor_at(), Some((12.0, 22.0)));
}

#[test]
fn a_second_finger_is_ignored_while_the_first_is_down() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 50.0));
    window.take();
    window.touch(touch(2, TouchPhase::Started, 300.0, 200.0));
    window.touch(touch(2, TouchPhase::Moved, 310.0, 200.0));
    let tick = window.take();
    assert!(tick.is_idle(), "{tick:?}");
    window.touch(touch(2, TouchPhase::Ended, 310.0, 200.0));
    assert!(window.take().is_idle(), "the second finger never counted");
    window.touch(touch(1, TouchPhase::Ended, 100.0, 50.0));
    assert_eq!(window.take().at, Some((100.0, 50.0)), "still the first");
}

#[test]
fn losing_focus_drops_the_pending_presses_but_not_the_position() {
    let mut window = Window::default();
    window.cursor_moved(10.0, 20.0);
    window.button(MouseButton::Left, ElementState::Pressed);
    window.wheel(MouseScrollDelta::LineDelta(0.0, 3.0));
    window.release();
    let tick = window.take();
    assert_eq!(tick.at, Some((10.0, 20.0)));
    assert!(!tick.clicked && tick.scroll == 0);
}

/// The live failure this exists for: a flick's lift and a tap that
/// should catch the coast arrived in one tick behind a stalled frame,
/// and read as one gesture whose tap selected.
#[test]
fn a_touch_after_an_untaken_lift_waits_for_the_next_tick() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 100.0));
    window.touch(touch(1, TouchPhase::Moved, 40.0, 100.0));
    window.take();
    window.touch(touch(1, TouchPhase::Ended, 30.0, 100.0));
    window.touch(touch(2, TouchPhase::Started, 200.0, 50.0));
    window.touch(touch(2, TouchPhase::Ended, 200.0, 50.0));
    let lift = window.take();
    assert!(lift.released && !lift.pressed && !lift.clicked, "{lift:?}");
    let tap = window.take();
    assert!(tap.pressed && tap.released && tap.clicked, "{tap:?}");
    assert_eq!(tap.at, Some((200.0, 50.0)));
    assert!(window.take().at.is_none());
}

#[test]
fn losing_focus_with_a_finger_down_lifts_it() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 100.0));
    window.touch(touch(1, TouchPhase::Moved, 100.0, 60.0));
    window.take();
    window.release();
    let tick = window.take();
    assert!(tick.released && !tick.clicked, "{tick:?}");
    assert_eq!(tick.drag, (0.0, 0.0));
}

#[test]
fn a_held_left_button_pans_when_the_screen_asks_and_a_tap_clicks_on_release() {
    let mut window = Window::default();
    window.set_mouse_pans(true);
    window.cursor_moved(100.0, 100.0);
    window.take();
    window.button(MouseButton::Left, ElementState::Pressed);
    let down = window.take();
    assert!(
        down.pressed && !down.clicked,
        "a press alone is not a click: {down:?}"
    );
    window.cursor_moved(140.0, 130.0);
    window.cursor_moved(160.0, 150.0);
    window.button(MouseButton::Left, ElementState::Released);
    let lift = window.take();
    assert_eq!(lift.drag, (60.0, 50.0));
    assert!(lift.released && !lift.clicked && !lift.moved);

    window.button(MouseButton::Left, ElementState::Pressed);
    window.take();
    window.button(MouseButton::Left, ElementState::Released);
    let tap = window.take();
    assert!(tap.clicked && tap.moved && tap.released);
    assert_eq!(
        tap.at,
        Some((160.0, 150.0)),
        "the mouse stays where it clicked"
    );
}

#[test]
fn the_left_button_clicks_on_the_press_when_the_screen_does_not_pan() {
    let mut window = Window::default();
    window.cursor_moved(10.0, 20.0);
    window.take();
    window.button(MouseButton::Left, ElementState::Pressed);
    let down = window.take();
    assert!(down.clicked && !down.pressed);
    window.cursor_moved(80.0, 90.0);
    assert_eq!(window.take().drag, (0.0, 0.0));
}

#[test]
fn a_click_acts_where_it_was_pressed_though_the_mouse_has_moved_on() {
    let mut window = Window::default();
    window.cursor_moved(10.0, 20.0);
    window.take();
    window.button(MouseButton::Left, ElementState::Pressed);
    window.cursor_moved(10.0, 60.0);
    let tick = window.take();
    assert!(tick.clicked);
    assert_eq!(tick.at, Some((10.0, 20.0)));
    let next = window.take();
    assert!(next.moved && !next.clicked, "{next:?}");
    assert_eq!(next.at, Some((10.0, 60.0)));

    window.button(MouseButton::Middle, ElementState::Pressed);
    window.cursor_moved(10.0, 90.0);
    let reset = window.take();
    assert!(reset.reset);
    assert_eq!(reset.at, Some((10.0, 60.0)));
}

/// The taller touch rows wait for the tap that switches to them to be read
/// against the rows it was made on.
#[test]
fn the_layout_holds_while_a_finger_is_down_and_for_its_tap() {
    let mut window = Window::default();
    window.touch(touch(1, TouchPhase::Started, 100.0, 50.0));
    let down = window.take();
    assert!(!window.layout_may_change(&down), "held");
    window.touch(touch(1, TouchPhase::Ended, 100.0, 50.0));
    let tap = window.take();
    assert!(!window.layout_may_change(&tap), "its tap");
    let after = window.take();
    assert!(window.layout_may_change(&after));
}

#[test]
fn a_free_look_drag_reports_its_travel_and_no_click_and_hides_the_cursor() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(100.0, 100.0);
    window.take();
    window.button(MouseButton::Left, ElementState::Pressed);
    assert!(window.take().is_idle(), "a press alone reports nothing");
    // Under the threshold it is still a click waiting to happen.
    window.cursor_moved(102.0, 101.0);
    assert_eq!(window.take().drag, (0.0, 0.0));
    // Past it the drag is on: the travel is the drag's, and the cursor is
    // nowhere - the OS has it locked.
    window.cursor_moved(140.0, 130.0);
    window.cursor_moved(160.0, 150.0);
    let tick = window.take();
    // The crossing move counts from where the cursor last was, not the press.
    assert_eq!(tick.drag, (58.0, 49.0), "{tick:?}");
    assert!(tick.drag_at.is_some());
    assert!(window.drag_lock());
    assert_eq!(window.cursor_at(), None, "hidden while the drag holds");
    window.button(MouseButton::Left, ElementState::Released);
    let lift = window.take();
    assert!(!lift.clicked && !lift.back && !lift.reset, "{lift:?}");
    assert!(!window.drag_lock());
    assert_eq!(
        window.cursor_at(),
        Some((100.0, 100.0)),
        "back where it was pressed"
    );
}

#[test]
fn a_free_look_press_and_release_without_travel_is_a_click_on_release() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(50.0, 60.0);
    window.take();
    // Nothing on the press tick.
    window.button(MouseButton::Left, ElementState::Pressed);
    assert!(window.take().is_idle());
    // A wobble under the threshold still clicks, where it went down.
    window.cursor_moved(53.0, 62.0);
    window.take();
    window.button(MouseButton::Left, ElementState::Released);
    let tick = window.take();
    assert!(tick.clicked);
    assert_eq!(tick.at, Some((50.0, 60.0)));
    assert!(!window.drag_lock());

    // The right button is back on release, the middle reset, as clicks.
    window.button(MouseButton::Right, ElementState::Pressed);
    window.button(MouseButton::Right, ElementState::Released);
    assert!(window.take().back);
    window.button(MouseButton::Middle, ElementState::Pressed);
    window.button(MouseButton::Middle, ElementState::Released);
    let tick = window.take();
    assert!(tick.reset && !tick.clicked);
}

#[test]
fn a_free_look_middle_drag_is_pan_and_never_a_drag_or_a_reset() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(100.0, 100.0);
    window.take();
    window.button(MouseButton::Middle, ElementState::Pressed);
    window.cursor_moved(130.0, 140.0);
    let tick = window.take();
    assert_eq!(tick.pan, (30.0, 40.0), "{tick:?}");
    assert_eq!(tick.drag, (0.0, 0.0));
    window.button(MouseButton::Middle, ElementState::Released);
    let lift = window.take();
    assert!(
        !lift.reset && !lift.clicked,
        "a drag's release is no click: {lift:?}"
    );
    // Pressed and lifted without travel it is the reset click again.
    window.button(MouseButton::Middle, ElementState::Pressed);
    window.button(MouseButton::Middle, ElementState::Released);
    assert!(window.take().reset);
}

#[test]
fn the_wheel_picks_zoom_and_roll_only_while_free_look_holds() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.modifiers(ModifiersState::CONTROL);
    window.wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    let tick = window.take();
    assert_eq!(tick.zoom, -1);
    assert_eq!(tick.scroll, 0);
    window.modifiers(ModifiersState::SHIFT);
    window.wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    let tick = window.take();
    assert_eq!(tick.roll, -1);
    assert_eq!(tick.scroll, 0);
    window.modifiers(ModifiersState::empty());
    window.wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    let tick = window.take();
    assert_eq!(tick.scroll, -1);
    assert_eq!(tick.zoom, 0);
    // Outside photo mode and the viewer a modified wheel is a scroll again.
    window.set_free_look(false);
    window.modifiers(ModifiersState::CONTROL);
    window.wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    let tick = window.take();
    assert_eq!(tick.scroll, -1);
    assert_eq!(tick.zoom, 0);
}

#[test]
fn a_locked_pointer_takes_its_drag_from_raw_motion_alone() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(100.0, 100.0);
    window.take();
    window.button(MouseButton::Left, ElementState::Pressed);
    window.cursor_moved(140.0, 100.0);
    assert!(window.drag_lock());
    window.take();
    window.set_locked(true);
    // Position events are dead under the lock; raw motion feeds the drag.
    window.cursor_moved(500.0, 500.0);
    window.raw_motion(20.0, -5.0);
    let tick = window.take();
    assert_eq!(tick.drag, (20.0, -5.0), "{tick:?}");
    // And without the OS lock raw motion is not a second channel. The first
    // position event after the unlock has no previous position, so it adds
    // nothing; the next one's travel does.
    window.set_locked(false);
    window.raw_motion(20.0, -5.0);
    window.cursor_moved(160.0, 95.0);
    window.cursor_moved(180.0, 90.0);
    let tick = window.take();
    assert_eq!(tick.drag, (20.0, -5.0), "{tick:?}");
}

/// What every menu has: with free look off the press itself acts, as it did
/// before the free lens had a mouse.
#[test]
fn without_free_look_each_button_acts_on_its_press() {
    let mut window = Window::default();
    window.cursor_moved(50.0, 60.0);
    window.take();
    window.button(MouseButton::Right, ElementState::Pressed);
    assert!(window.take().back, "right press backs out at once");
    window.button(MouseButton::Right, ElementState::Released);
    assert!(window.take().is_idle(), "and its release is nothing");
    window.button(MouseButton::Middle, ElementState::Pressed);
    let tick = window.take();
    assert!(tick.reset, "middle press resets at once");
    assert_eq!(tick.at, Some((50.0, 60.0)));
    window.button(MouseButton::Middle, ElementState::Released);
    window.button(MouseButton::Left, ElementState::Pressed);
    assert!(window.take().clicked, "left press clicks at once");
    window.button(MouseButton::Left, ElementState::Released);
    window.take();
    // And again after free look has been on and off.
    window.set_free_look(true);
    window.set_free_look(false);
    window.button(MouseButton::Right, ElementState::Pressed);
    assert!(window.take().back);
}

#[test]
fn in_free_look_a_press_acts_on_nothing_and_a_wobble_keeps_the_cursor() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(50.0, 60.0);
    window.take();
    window.button(MouseButton::Right, ElementState::Pressed);
    assert!(!window.take().back);
    window.cursor_moved(52.0, 61.0);
    assert!(!window.drag_lock());
    assert_eq!(window.cursor_at(), Some((52.0, 61.0)));
}

#[test]
fn losing_focus_ends_a_drag_and_forgets_the_modifiers() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(100.0, 100.0);
    window.button(MouseButton::Left, ElementState::Pressed);
    window.cursor_moved(150.0, 100.0);
    window.set_locked(true);
    window.modifiers(ModifiersState::CONTROL);
    assert!(window.drag_lock());
    window.release();
    assert!(!window.drag_lock(), "no drag survives the focus");
    assert_eq!(window.drag_origin(), None);
    window.wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    let tick = window.take();
    assert_eq!((tick.zoom, tick.scroll), (0, -1), "Ctrl is not held still");
    // The button's release, arriving late, is no click.
    window.button(MouseButton::Left, ElementState::Released);
    assert!(!window.take().clicked);
}

#[test]
fn a_button_pressed_during_a_locked_drag_does_not_click_on_release() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(100.0, 100.0);
    window.button(MouseButton::Left, ElementState::Pressed);
    window.cursor_moved(150.0, 100.0);
    window.set_locked(true);
    window.take();
    window.button(MouseButton::Right, ElementState::Pressed);
    window.raw_motion(40.0, 0.0);
    window.button(MouseButton::Right, ElementState::Released);
    let tick = window.take();
    assert!(!tick.back, "a chorded right button is not a back: {tick:?}");
    window.button(MouseButton::Middle, ElementState::Pressed);
    window.button(MouseButton::Middle, ElementState::Released);
    assert!(!window.take().reset);
    assert!(window.drag_lock(), "the left drag goes on");
}

#[test]
fn a_cancelled_drag_is_over_and_its_release_is_no_click() {
    let mut window = Window::default();
    window.set_free_look(true);
    window.cursor_moved(100.0, 100.0);
    window.button(MouseButton::Left, ElementState::Pressed);
    window.cursor_moved(150.0, 100.0);
    window.cancel_drag();
    window.take();
    window.cursor_moved(200.0, 100.0);
    let tick = window.take();
    assert!(!window.drag_lock());
    assert_eq!(tick.drag_at, None);
    assert_eq!(tick.drag, (0.0, 0.0));
    window.button(MouseButton::Left, ElementState::Released);
    assert!(!window.take().clicked);
}

/// A window of `SIZE` whose grab confines the cursor, as X11's does: the
/// cursor stops at the edges, and a move it does not make reports nothing.
struct Confined {
    cursor: (f32, f32),
}

impl Confined {
    const SIZE: (f32, f32) = (800.0, 600.0);
    const CENTRE: (f32, f32) = (400.0, 300.0);

    fn move_to(&mut self, window: &mut Window, to: (f32, f32)) {
        let to = (
            to.0.clamp(0.0, Self::SIZE.0 - 1.0),
            to.1.clamp(0.0, Self::SIZE.1 - 1.0),
        );
        if to != self.cursor {
            self.cursor = to;
            window.cursor_moved(f64::from(to.0), f64::from(to.1));
        }
    }

    fn hand(&mut self, window: &mut Window, dx: f32) {
        self.move_to(window, (self.cursor.0 + dx, self.cursor.1));
    }
}

/// A drag of `button` pressed near the right edge, with `window` and the
/// platform under it ready for more travel and 20 px of it already spent.
fn confined_drag(button: MouseButton) -> (Window, Confined) {
    let mut window = Window::default();
    window.set_free_look(true);
    let mut platform = Confined { cursor: (0.0, 0.0) };
    platform.move_to(&mut window, (700.0, 300.0));
    window.take();
    window.button(button, ElementState::Pressed);
    platform.hand(&mut window, 20.0);
    assert!(window.drag_lock());
    window.take();
    (window, platform)
}

#[test]
fn a_confined_look_or_pan_keeps_going_past_the_edge() {
    for button in [MouseButton::Left, MouseButton::Middle] {
        let (mut window, mut platform) = confined_drag(button);
        let mut travel = (0.0, 0.0);
        for _ in 0..40 {
            let mut warped = None;
            window.recentre(Confined::CENTRE, |to| {
                warped = Some(to);
                true
            });
            // Motion the platform already had queued when it was asked.
            platform.hand(&mut window, 10.0);
            if let Some(to) = warped {
                platform.move_to(&mut window, to);
            }
            platform.hand(&mut window, 40.0);
            let tick = window.take();
            let (moved, other) = if button == MouseButton::Middle {
                (tick.pan, tick.drag)
            } else {
                (tick.drag, tick.pan)
            };
            assert_eq!(other, (0.0, 0.0), "{button:?}");
            travel = (travel.0 + moved.0, travel.1 + moved.1);
        }
        // Every pixel of the hand's travel, many windows wide, and none of
        // the re-centring's own.
        assert_eq!(travel, (40.0 * 50.0, 0.0), "{button:?}");
    }
}

#[test]
fn a_cursor_is_sent_to_the_middle_of_what_is_on_screen() {
    let screen = Some(((0, 0), (1920, 1080)));
    let at = |window_at| visible_middle((1440, 816), window_at, screen);
    assert_eq!(at(Some((0, 0))), (720.0, 408.0));
    // Off to the right: 620 px of it show.
    assert_eq!(at(Some((1300, 0))), (310.0, 408.0));
    // Off the top left: what shows starts 1000 px and 200 px into it.
    assert_eq!(at(Some((-1000, -200))), (1220.0, 508.0));
    // A second monitor's place is on the desktop, not in the window.
    let right = Some(((1920, 0), (1920, 1080)));
    assert_eq!(
        visible_middle((1440, 816), Some((2000, 100)), right),
        (720.0, 408.0)
    );
    // Nothing to go by.
    assert_eq!(at(None), (720.0, 408.0));
    assert_eq!(at(Some((5000, 0))), (720.0, 408.0));
    assert_eq!(
        visible_middle((1440, 816), Some((1300, 0)), None),
        (720.0, 408.0)
    );
}

#[test]
fn a_re_centring_is_asked_for_only_while_a_confined_drag_is_off_centre() {
    let mut asked = 0;
    let mut ask = |window: &mut Window, taken: bool| {
        window.recentre(Confined::CENTRE, |_| {
            asked += 1;
            taken
        });
        asked
    };
    let mut idle = Window::default();
    idle.set_free_look(true);
    idle.cursor_moved(700.0, 300.0);
    assert_eq!(ask(&mut idle, true), 0, "no drag");

    let (mut window, _) = confined_drag(MouseButton::Left);
    window.set_locked(true);
    assert_eq!(ask(&mut window, true), 0, "locked");

    let (mut window, mut platform) = confined_drag(MouseButton::Left);
    assert_eq!(ask(&mut window, false), 1);
    assert_eq!(ask(&mut window, true), 2, "a refused move is not awaited");
    assert_eq!(ask(&mut window, true), 2, "one move at a time");
    // A drag that ends forgets the move it was waiting for.
    window.button(MouseButton::Left, ElementState::Released);
    window.button(MouseButton::Left, ElementState::Pressed);
    platform.cursor = (720.0, 300.0);
    platform.hand(&mut window, 20.0);
    assert_eq!(ask(&mut window, true), 3);

    let (mut window, mut platform) = confined_drag(MouseButton::Left);
    platform.move_to(&mut window, Confined::CENTRE);
    assert_eq!(ask(&mut window, true), 3, "already there");
}

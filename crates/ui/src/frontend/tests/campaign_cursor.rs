//! The right stick's cursor on the 2048 campaign map.

use super::wipeout2048::{
    boot, pass_event_one, press, reach_the_grid, reach_the_shell, three_events, tick,
};
use super::*;
use crate::frontend::canvas_camera;
use crate::pointer::Pointer;

fn on_the_map() -> (Frontend, Input) {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    pass_event_one(&mut frontend);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    (frontend, input)
}

fn push(frontend: &mut Frontend, input: &mut Input, stick: (f32, f32)) {
    frontend.set_view_stick(stick);
    tick(frontend, input, 0);
}

fn centre_of(frontend: &Frontend, index: usize) -> (f32, f32) {
    let face = frontend.campaign.face_of(index).unwrap();
    (face[0] + face[2] * 0.5, face[1] + face[3] * 0.5)
}

fn selected_name(frontend: &Frontend) -> Option<&str> {
    frontend.selected_event().map(|e| e.name.as_str())
}

#[test]
fn no_cursor_until_the_stick_moves() {
    let (mut frontend, mut input) = on_the_map();
    assert_eq!(frontend.map_cursor(), None);
    push(&mut frontend, &mut input, (0.0, 0.0));
    assert_eq!(frontend.map_cursor(), None);
}

#[test]
fn the_stick_moves_the_cursor_off_the_selected_event_and_clamps_it_to_the_view() {
    let (mut frontend, mut input) = on_the_map();
    let start = centre_of(&frontend, frontend.campaign.selected);
    push(&mut frontend, &mut input, (1.0, 0.0));
    let first = frontend.map_cursor().expect("the cursor is up");
    assert!(first.0 > start.0, "right pushes right: {first:?} {start:?}");
    // Up is positive on the stick, and up the screen is a smaller y.
    push(&mut frontend, &mut input, (0.0, 1.0));
    let up = frontend.map_cursor().unwrap();
    assert!(up.1 < first.1);
    for _ in 0..600 {
        push(&mut frontend, &mut input, (1.0, -1.0));
    }
    let (width, height) = frontend.space().size;
    let end = frontend.map_cursor().unwrap();
    // Held short of the edges by the arrow's own size, never past them.
    assert!(end.0 > width * 0.9 && end.0 < width, "{end:?}");
    assert!(end.1 > height * 0.9 && end.1 < height, "{end:?}");
}

#[test]
fn a_small_push_is_slower_than_a_full_one() {
    let (mut frontend, mut input) = on_the_map();
    push(&mut frontend, &mut input, (0.25, 0.0));
    let small = frontend.map_cursor().unwrap().0;
    let (mut other, mut other_input) = on_the_map();
    push(&mut other, &mut other_input, (1.0, 0.0));
    let full = other.map_cursor().unwrap().0;
    let start = centre_of(&frontend, frontend.campaign.selected).0;
    assert!(small - start > 0.0 && (full - start) > 4.0 * (small - start));
}

#[test]
fn pushing_into_an_edge_scrolls_the_map_within_its_limits() {
    let (mut frontend, mut input) = on_the_map();
    let before = frontend.campaign.scroll();
    for _ in 0..240 {
        push(&mut frontend, &mut input, (1.0, 0.0));
    }
    let after = frontend.campaign.scroll();
    assert!(
        after.0 > before.0,
        "the view moved right: {before:?} {after:?}"
    );
    assert_eq!(after.1, before.1, "and only right");
    let (_, max) = frontend.campaign.limits(0);
    for _ in 0..2400 {
        push(&mut frontend, &mut input, (1.0, 0.0));
    }
    assert!(frontend.campaign.scroll().0 <= max + 0.01);
    for _ in 0..4800 {
        push(&mut frontend, &mut input, (-1.0, 0.0));
    }
    let (min, _) = frontend.campaign.limits(0);
    assert!(frontend.campaign.scroll().0 >= min - 0.01);
}

#[test]
fn confirm_opens_the_event_under_the_cursor_even_one_the_pad_steps_skip() {
    let (mut frontend, mut input) = on_the_map();
    assert_eq!(selected_name(&frontend), Some("2048 - Event 1"));
    // Steer the cursor onto the third event, panning as it goes.
    for _ in 0..3000 {
        let target = centre_of(&frontend, 2);
        let at = frontend
            .campaign
            .cursor
            .at
            .unwrap_or_else(|| centre_of(&frontend, 0));
        let (dx, dy) = (target.0 - at.0, target.1 - at.1);
        let length = dx.hypot(dy).max(1.0);
        if frontend.campaign.hit_at(at) == Some(2) {
            break;
        }
        push(&mut frontend, &mut input, (dx / length, -dy / length));
    }
    frontend.set_view_stick((0.0, 0.0));
    assert_eq!(selected_name(&frontend), Some("2049 - Event 1"));
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.event_card_open());
    assert_eq!(selected_name(&frontend), Some("2049 - Event 1"));
}

#[test]
fn confirm_on_empty_map_with_the_cursor_up_opens_nothing() {
    let (mut frontend, mut input) = on_the_map();
    frontend.campaign.cursor.at = Some((1.0, 1.0));
    press(&mut frontend, &mut input, Button::Cross);
    assert!(!frontend.event_card_open());
}

#[test]
fn a_rank_gated_event_is_never_under_the_cursor() {
    let mut events = three_events();
    events[2].rank_gated = true;
    let mut frontend = boot(0);
    frontend.set_campaign(events);
    pass_event_one(&mut frontend);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert!(frontend.campaign.hidden(2));
    let centre = centre_of(&frontend, 2);
    assert_eq!(frontend.campaign.hit_at(centre), None);
    frontend.campaign.cursor.at = Some(centre);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(!frontend.event_card_open());
    assert_eq!(selected_name(&frontend), Some("2048 - Event 1"));
}

#[test]
fn without_the_cursor_confirm_still_opens_the_selected_event() {
    let (mut frontend, mut input) = on_the_map();
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.event_card_open());
}

#[test]
fn the_cursor_goes_after_a_pause_a_dpad_press_or_a_mouse() {
    let (mut frontend, mut input) = on_the_map();
    push(&mut frontend, &mut input, (1.0, 0.0));
    assert!(frontend.map_cursor().is_some());
    for _ in 0..200 {
        push(&mut frontend, &mut input, (0.0, 0.0));
    }
    assert_eq!(frontend.map_cursor(), None, "three seconds without a push");

    push(&mut frontend, &mut input, (1.0, 0.0));
    push(&mut frontend, &mut input, (0.0, 0.0));
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(frontend.map_cursor(), None);

    push(&mut frontend, &mut input, (1.0, 0.0));
    frontend.set_pad_driving(false);
    assert_eq!(frontend.map_cursor(), None);
}

#[test]
fn the_stick_does_nothing_off_the_campaign_map() {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    let selected = frontend.touch.selected;
    for _ in 0..30 {
        push(&mut frontend, &mut input, (1.0, 1.0));
    }
    assert_eq!(frontend.map_cursor(), None);
    assert_eq!(frontend.campaign.cursor.at, None);
    assert_eq!(frontend.touch.selected, selected);
    assert!(!frontend.wants_mouse_pan());
}

#[test]
fn a_hover_over_any_event_pans_the_map_nowhere() {
    let (mut frontend, mut input) = on_the_map();
    let before = frontend.campaign.scroll();
    for index in 0..frontend.campaign_events().len() {
        let at = centre_of(&frontend, index);
        let (width, height) = frontend.space().size;
        let (view_w, view_h) = canvas_camera::VIEWPORT;
        let at = (at.0 * width / view_w, at.1 * height / view_h);
        assert!(frontend.pointer(&Pointer {
            at: Some(at),
            moved: true,
            ..Pointer::default()
        }));
        for _ in 0..30 {
            tick(&mut frontend, &mut input, 0);
        }
        assert_eq!(frontend.campaign.selected, index, "the hover landed");
        assert_eq!(frontend.campaign.scroll(), before, "event {index}");
    }
}

/// The events that set the original's four bounds, a hidden one and a demo cell
/// with no tile among them, against the bounds read live at the opening view.
#[test]
fn the_scroll_content_is_the_originals() {
    let mut events = three_events();
    for (event, (x, y)) in events
        .iter_mut()
        .zip([(59.0, 27.0), (191.0, 57.0), (139.0, 75.0)])
    {
        (event.x, event.y) = (x, y);
    }
    events[0].rank_gated = true;
    let mut frontend = boot(0);
    frontend.set_campaign(events);
    frontend.set_campaign_unshown(vec![(59.0, 51.0)]);
    let at = (746.615, 2000.56);
    for (axis, live) in [(0, (-28.8, 5197.8)), (1, (1495.3, 4386.1))] {
        let got = frontend.campaign.content(axis, at);
        assert!(
            (got.0 - live.0).abs() < 0.5 && (got.1 - live.1).abs() < 0.5,
            "axis {axis}: {got:?} against {live:?}"
        );
    }
    // The view a tap on `2048 - Event 1` rests on, against that frame's
    // thumbs: down 41..144, across 84..261.
    let tapped = (425.094, 1714.214);
    for (axis, at, view, (start, length)) in [
        (1, tapped.1, canvas_camera::VIEWPORT.1, (41.0, 103.0)),
        (0, tapped.0, canvas_camera::VIEWPORT.0, (84.0, 177.0)),
    ] {
        let (min, max) = frontend.campaign.content(axis, tapped);
        let got = ((at - min) / (max - min) * view, view * view / (max - min));
        assert!(
            (got.0 - start).abs() <= 2.0 && (got.1 - length).abs() <= 2.0,
            "axis {axis}: {got:?} for ({start}, {length})"
        );
    }
    // Centring on any event, hidden or not, stays inside the travel.
    for event in frontend.campaign.events.clone() {
        let centred = canvas_camera::centred_on((event.x, event.y), (0.0, 0.0));
        for (axis, to) in [(0, centred.0), (1, centred.1)] {
            let (min, max) = frontend.campaign.limits(axis);
            assert!(
                min <= to && to <= max,
                "{}: {to} in {min}..{max}",
                event.name
            );
        }
    }
}

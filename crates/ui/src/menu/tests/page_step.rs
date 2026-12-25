//! Which way a page change went, and where the two halves of its zoom stand
//! (`docs/ui/menus-original.md`, "The transition").

use super::*;
use crate::anim::Tween;

fn at(progress: f32) -> Tween {
    let mut tween = Tween::new(1.0);
    tween.advance(progress);
    tween
}

fn poses(progress: f32, step: Step) -> (Pose, Pose) {
    Transition::default().poses(&at(progress), 0.0, step)
}

#[test]
fn popping_a_page_is_a_step_back_once() {
    let mut menu = Menu::new(built_in());
    assert_eq!(menu.take_step(), Step::Forward);
    assert!(menu.push("race"));
    assert_eq!(menu.take_step(), Step::Forward);
    menu.back();
    assert_eq!(menu.take_step(), Step::Back);
    assert_eq!(menu.take_step(), Step::Forward, "taken once");
    // Backing out of the root pops nothing.
    menu.back();
    assert_eq!(menu.take_step(), Step::Forward);
}

#[test]
fn a_back_row_and_the_back_button_step_back_too() {
    let mut menu = Menu::new(fixture());
    press(&mut menu, &[Button::Cross]);
    assert_eq!(menu.take_step(), Step::Forward);
    press(&mut menu, &[Button::Circle]);
    assert_eq!(menu.take_step(), Step::Back);
    // The page's own BACK row, not only the button.
    press(&mut menu, &[Button::Cross]);
    menu.take_step();
    press(&mut menu, &[Button::Up]);
    press(&mut menu, &[Button::Cross]);
    assert_eq!(menu.page().id, "main");
    assert_eq!(menu.take_step(), Step::Back);
}

#[test]
fn a_step_back_runs_the_zoom_the_other_way() {
    let transition = Transition::default();
    let (leaving, arriving) = poses(0.0, Step::Back);
    assert!((leaving.scale - 1.0).abs() < 1e-6, "{leaving:?}");
    assert!((arriving.scale - transition.out_scale).abs() < 1e-6);
    let (leaving, arriving) = poses(1.0, Step::Back);
    assert!((leaving.scale - transition.in_scale).abs() < 1e-6);
    assert!((arriving.scale - 1.0).abs() < 1e-6, "arrives at rest");
    let (forward, _) = poses(0.5, Step::Forward);
    assert!(forward.scale > 1.0, "the page left forward grows");
    let (leaving, arriving) = poses(0.5, Step::Back);
    assert!(leaving.scale < 1.0 && arriving.scale > 1.0);
    // The fade stays with the role.
    assert!((leaving.alpha - 0.75).abs() < 1e-6 && (arriving.alpha - 0.25).abs() < 1e-6);
}

/// Backwards is the forward motion played in reverse, so the arriving page slows as it settles.
#[test]
fn a_step_back_decelerates() {
    let scale = |progress| poses(progress, Step::Back).1.scale;
    let first = scale(0.0) - scale(0.25);
    let last = scale(0.75) - scale(1.0);
    assert!(first > 3.0 * last, "{first} {last}");
    for progress in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let forward = poses(1.0 - progress, Step::Forward).0.scale;
        assert!((scale(progress) - forward).abs() < 1e-6);
    }
}

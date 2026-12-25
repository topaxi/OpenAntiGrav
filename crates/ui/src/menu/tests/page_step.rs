//! Which way a page change went, and where the two halves of its zoom stand
//! (`docs/ui/menus-original.md`, "The transition").

use super::*;
use crate::anim::Tween;
use oag_title::PageZoom;

const MEASURED: PageZoom = PageZoom::Measured {
    leaving: &[1.0, 1.1, 1.3, 2.0],
    arriving_from: 0.5,
};

fn at(progress: f32) -> Tween {
    let mut tween = Tween::new(1.0);
    tween.advance(progress);
    tween
}

fn poses(progress: f32, step: Step) -> (Pose, Pose) {
    Transition::default().poses(&at(progress), 0.0, step, MEASURED)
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
fn a_step_back_plays_the_measured_zoom_in_reverse() {
    for progress in [0.0, 0.25, 0.6, 1.0] {
        let (shallow, deep) = poses(progress, Step::Forward);
        let (left, arriving) = poses(1.0 - progress, Step::Back);
        assert!((left.scale - deep.scale).abs() < 1e-6, "{progress}");
        assert!((arriving.scale - shallow.scale).abs() < 1e-6, "{progress}");
    }
    assert!((poses(0.0, Step::Back).1.scale - 2.0).abs() < 1e-6);
    assert!((poses(1.0, Step::Back).1.scale - 1.0).abs() < 1e-6, "rest");
}

#[test]
fn a_measured_zoom_follows_its_table_and_the_deeper_page_is_linear() {
    let (shallow, deep) = poses(0.375, Step::Forward);
    assert!((shallow.scale - 1.2).abs() < 1e-6, "{shallow:?}");
    assert!((deep.scale - 0.6875).abs() < 1e-6, "{deep:?}");
    // The fade stays with the role.
    let (left, arriving) = poses(0.5, Step::Back);
    assert!((left.alpha - 0.75).abs() < 1e-6 && (arriving.alpha - 0.25).abs() < 1e-6);
}

#[test]
fn an_assumed_zoom_runs_forward_both_ways() {
    let transition = Transition::default();
    let pose = |step| transition.poses(&at(0.5), 0.0, step, PageZoom::Assumed);
    assert_eq!(pose(Step::Back), pose(Step::Forward));
}

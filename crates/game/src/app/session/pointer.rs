//! Where one tick's pointer goes: into the grid the stage on screen is
//! drawn in, and then to whichever model on that stage has something to
//! point at.
//!
//! **Ours** - see `oag_ui::pointer` for the vocabulary and for why a pointer
//! stops at the front end. Every function here is a free function or an
//! associated one taking the stage apart from `self`, for the reason
//! `Session::tick_prompt` gives: the caller in `session::frame` is already
//! inside a `match self.stack.top_mut()`, so the stage arrives borrowed and
//! `self` cannot be.
//!
//! # The order is the pad's order
//!
//! `session::frame` routes a click through the same precedence it routes a
//! button: a selection screen takes the tick whole, then a binding capture
//! freezes the page, then a modal prompt eats the input, and only then do
//! the rows see it. A click reaching the rows behind a scrim is the bug that
//! ordering already prevents for cross, and a pointer that skipped it would
//! reintroduce it for a mouse.
//!
//! # A click on a screen with nothing to point at is a press
//!
//! The boot movies, `PRESS START`, the storage warning and the results table
//! all wait for start or cross and draw no target. There a click is the
//! press, synthesised through `Controls::tap` onto the keyboard's own latch,
//! so the screen reads it exactly as it reads a key - one tick later, which
//! is the latch's own delay and imperceptible. Never in a running race: a
//! click is not thrust, and `frame.rs` does not offer a race the pointer at
//! all until it is paused or over.

use crate::render::to_grid;
use oag_display::space::Space;
use oag_gameplay::input::Button;
use oag_input::Controls;
use oag_ui::menu;
use oag_ui::pointer::Pointer;
use oag_ui_screens::picker;

use crate::app::menu_stage::MenuStage;

/// `pointer`, with its position moved from window pixels into `space`'s
/// grid through the aspect rectangle `rect` every stage draws into.
///
/// `inset` is the scale the stage draws its widgets at about the grid's centre
/// (`Renderer::inset`, `1.0` for a stage drawn as authored): a point is moved back out of it
/// so a click lands on the widget drawn under it, and a drag, being a distance, is divided.
pub(super) fn in_grid(
    pointer: Pointer,
    space: Space,
    rect: (f32, f32, f32, f32),
    inset: f32,
) -> Pointer {
    let out = |at| oag_hud::safe_area::uninset(to_grid(space, rect, at), inset, space);
    // A drag is a distance, so it is the difference of two mapped points
    // rather than a point: the letterbox offset cancels.
    let origin = to_grid(space, rect, (0.0, 0.0));
    let tip = to_grid(space, rect, pointer.drag);
    let pan_tip = to_grid(space, rect, pointer.pan);
    Pointer {
        at: pointer.at.map(out),
        press_at: pointer.press_at.map(out),
        drag: ((tip.0 - origin.0) / inset, (tip.1 - origin.1) / inset),
        pan: (
            (pan_tip.0 - origin.0) / inset,
            (pan_tip.1 - origin.1) / inset,
        ),
        drag_at: pointer.drag_at.map(out),
        ..pointer
    }
}

/// The one pointer the end screens of a multi-window race read this tick, in `space`'s grid:
/// window 1's (`first`, already in the grid) unless it did nothing, else the first further
/// window's that did something. The screens are one menu with one cursor, so one window's
/// pointer drives it per tick; a still mouse in one window cannot hold the others back.
/// **Chosen, not measured.**
pub(super) fn end_screen_pointer(
    first: Pointer,
    space: Space,
    seats: &[super::windows::SeatPointer],
) -> Pointer {
    if !first.is_idle() {
        return first;
    }
    seats
        .iter()
        .map(|&(pointer, rect)| in_grid(pointer, space, rect, 1.0))
        .find(|pointer| !pointer.is_idle())
        .unwrap_or(first)
}

/// A click on a screen that only waits for a button: press start and cross
/// for it, which between them is what every such screen reads.
pub(super) fn press_for_click(controls: &mut Controls, pointer: &Pointer) {
    if pointer.clicked {
        controls.tap(Button::Start);
        controls.tap(Button::Cross);
    }
}

/// The rows of a menu page answering the pointer, plus the one thing the
/// rows cannot do for themselves: a click on a binding row opens the key
/// capture, the way `Session::maybe_begin_binding` does for cross - and
/// releases every key for the reason that function's doc gives.
///
/// Returns the menu's own events, for `Session::handle_menu`.
pub(super) fn menu_pointer(
    stage: &mut MenuStage,
    pointer: &Pointer,
    awaiting_binding: &mut Option<Button>,
    controls: &mut Controls,
) -> Vec<menu::MenuEvent> {
    if pointer.is_idle() {
        return Vec::new();
    }
    // A click is a confirm or a back, which a running page change drops; hover still moves.
    let mut pointer = *pointer;
    if stage.drops_presses() {
        pointer.clicked = false;
        pointer.back = false;
    }
    let pointer = &pointer;
    if pointer.clicked && pointer.at.is_some_and(|at| stage.tap_pause_card(at)) {
        return Vec::new();
    }
    if stage.sync_hub() {
        return super::options_hub::pointer(stage, pointer, awaiting_binding, controls);
    }
    let regions = match (stage.pause_view.as_ref(), stage.pause_screen_on_page()) {
        (Some(view), Some(screen)) => {
            oag_ui_screens::pause::regions(screen, view.table, &stage.menu, &stage.skin)
        }
        _ => menu::pointer::regions(
            &stage.menu,
            &stage.skin,
            &stage.frame,
            &oag_ui_screens::shell::fonts::text_ink(&stage.text_atlas, stage.pens),
        ),
    };
    let hit = pointer
        .at
        .and_then(|at| menu::pointer::hit(&regions, at))
        .is_some();
    let events = stage.menu.pointer(pointer, &regions);
    if pointer.clicked
        && hit
        && awaiting_binding.is_none()
        && let Some(menu::Entry::Binding { button, .. }) =
            stage.menu.page().entries.get(stage.menu.selected())
    {
        *awaiting_binding = Some(*button);
        controls.release_all();
    }
    events
}

/// The first (or only) seat's screen answering the pointer. On a page two people share the
/// secondary button is the first seat's Back wherever it lands: the mouse belongs to the person
/// at the machine, and the second seat's Back does nothing under one of the two button rules
/// (`seat::HeldHalf`). **Chosen, not measured.**
pub(super) fn picker_pointer(
    open: &mut crate::app::screen_stage::Pickers,
    stage: &MenuStage,
    pointer: &Pointer,
) -> Vec<picker::Event> {
    let shared = open.partner.is_some();
    drive_picker(&mut open.picker, &stage.skin, pointer, shared)
}

/// The second seat's half of a shared Ship Select answering the pointer, the
/// same way [`picker_pointer`] does the first's: each half's targets are its own
/// widgets, so a click or a hover lands on one. A secondary click is the first seat's.
pub(super) fn partner_pointer(
    partner: &mut crate::app::picker_stage::PickerStage,
    stage: &MenuStage,
    pointer: &Pointer,
) -> Vec<picker::Event> {
    let mut pointer = *pointer;
    pointer.back = false;
    drive_picker(partner, &stage.skin, &pointer, true)
}

/// Whether the pointer is over one of `picker`'s own targets.
fn over_half(
    picker: &crate::app::picker_stage::PickerStage,
    skin: &oag_ui::menu::Skin,
    pointer: &Pointer,
) -> bool {
    let targets = picker::pointer::targets(&picker.model, &picker.layout, skin, &|src| {
        picker.placed(src)
    });
    pointer.at.is_some_and(|at| {
        targets
            .iter()
            .any(|target| oag_ui::pointer::contains(target.rect, at))
    })
}

/// One selection screen against `pointer`. On a page two people share
/// (`shared`) the wheel steps only the half whose arrows, panel or craft the
/// pointer is over, because a wheel has no position of its own to tell the two
/// lists apart.
fn drive_picker(
    picker: &mut crate::app::picker_stage::PickerStage,
    skin: &oag_ui::menu::Skin,
    pointer: &Pointer,
    shared: bool,
) -> Vec<picker::Event> {
    if pointer.is_idle() {
        return Vec::new();
    }
    let targets = picker::pointer::targets(&picker.model, &picker.layout, skin, &|src| {
        picker.placed(src)
    });
    let mut pointer = *pointer;
    if shared && pointer.scroll != 0 && !over_half(picker, skin, &pointer) {
        pointer.scroll = 0;
    }
    picker.take_craft_pointer(&mut pointer);
    picker.model.pointer(&pointer, &targets)
}

/// `Grid Selection`/`Cell Selection` answering the pointer, against the
/// targets they just drew. See `oag_ui_screens::campaign::pointer`.
///
/// The targets are built off a shared borrow of `campaign` first - its
/// layout and sprite sheet never change while a screen is open, only the
/// model's own selection does - so the mutable borrow `Model::pointer`
/// needs can start only after that borrow ends.
pub(super) fn campaign_pointer(
    campaign: &mut crate::app::campaign_stage::CampaignStage,
    pointer: &Pointer,
) -> Vec<oag_ui_screens::campaign::Event> {
    if pointer.is_idle() {
        return Vec::new();
    }
    // Wipeout HD/Fury draws a completely different screen behind the same
    // two names - see `oag_ui_screens::campaign::hd`'s own module doc - so its
    // pointer targets are built and consumed by that module's own
    // functions, not Pulse's `oag_ui_screens::campaign::pointer`.
    if campaign.is_hd() {
        return match &campaign.screen {
            // The drawn cards' rectangles are the click targets, one per campaign;
            // the same "re-borrow mutably once matched" step `Grid`/`Cell` also
            // take below.
            crate::app::campaign_stage::Screen::Selection(_) => {
                let cards = campaign.selection_card_rects();
                let crate::app::campaign_stage::Screen::Selection(model) = &mut campaign.screen
                else {
                    unreachable!("just matched Screen::Selection above")
                };
                model.pointer(pointer, &cards)
            }
            crate::app::campaign_stage::Screen::Grid(_) => {
                let card = campaign.flyer_card_rect();
                let targets = oag_ui_screens::campaign::hd::hd_grid_targets(
                    campaign.grid_layout(),
                    &|src| campaign.sprites.get(src),
                    card,
                );
                let crate::app::campaign_stage::Screen::Grid(model) = &mut campaign.screen else {
                    unreachable!("just matched Screen::Grid above")
                };
                model.hd_pointer(pointer, &targets)
            }
            crate::app::campaign_stage::Screen::Cell { model, .. } => {
                let targets = crate::campaign::hit::cell_targets(
                    model,
                    campaign.cell_layout(),
                    &campaign.sprites,
                );
                let difficulty_rect = oag_ui_screens::campaign::hd::difficulty_button_rect(
                    &campaign.cell_layout().screen,
                );
                let crate::app::campaign_stage::Screen::Cell { model, .. } = &mut campaign.screen
                else {
                    unreachable!("just matched Screen::Cell above")
                };
                model.hd_pointer(pointer, &targets, difficulty_rect)
            }
        };
    }
    let targets = match &campaign.screen {
        // Never built for a non-HD title - see
        // `crate::app::campaign_stage::Screen::Selection`'s own doc.
        crate::app::campaign_stage::Screen::Selection(_) => Vec::new(),
        crate::app::campaign_stage::Screen::Grid(model) => {
            crate::campaign::hit::grid_targets(model, campaign.grid_layout(), &campaign.sprites)
        }
        crate::app::campaign_stage::Screen::Cell { model, .. } => {
            crate::campaign::hit::cell_targets(model, campaign.cell_layout(), &campaign.sprites)
        }
    };
    let difficulty_rect =
        oag_ui_screens::campaign::pointer::difficulty_button_rect(&campaign.cell_layout().screen);
    match &mut campaign.screen {
        crate::app::campaign_stage::Screen::Selection(_) => Vec::new(),
        crate::app::campaign_stage::Screen::Grid(model) => model.pointer(pointer, &targets),
        crate::app::campaign_stage::Screen::Cell { model, .. } => {
            model.pointer_with_difficulty(pointer, &targets, difficulty_rect)
        }
    }
}

#[cfg(test)]
mod end_screen_tests {
    use super::*;

    const RECT: (f32, f32, f32, f32) = (0.0, 0.0, 480.0, 272.0);

    fn click_at(x: f32, y: f32) -> Pointer {
        Pointer {
            at: Some((x, y)),
            moved: true,
            clicked: true,
            ..Pointer::default()
        }
    }

    /// A click in a further window drives the end screens, in that window's own layout (a window
    /// twice the grid's size halves the pixel), unless window 1 did something this tick. Fails
    /// if the further windows' pointers are dropped, or taken in window 1's pixels.
    #[test]
    fn a_click_in_a_further_window_is_read_in_that_windows_own_layout() {
        let big = (0.0, 0.0, 960.0, 544.0);
        let seats = [(Pointer::default(), RECT), (click_at(480.0, 272.0), big)];
        let read = end_screen_pointer(Pointer::default(), Space::PSP, &seats);
        assert!(read.clicked);
        assert_eq!(read.at, Some((240.0, 136.0)));

        let first = click_at(10.0, 20.0);
        let read = end_screen_pointer(first, Space::PSP, &seats);
        assert_eq!(
            read.at,
            Some((10.0, 20.0)),
            "window 1 did something: it wins"
        );

        let read = end_screen_pointer(Pointer::default(), Space::PSP, &[]);
        assert!(read.is_idle());
    }
}

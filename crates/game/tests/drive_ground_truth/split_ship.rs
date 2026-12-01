//! The buttons of a split race box's Ship Select, per the button Back is on
//! (`docs/ui/selection-screens.md`, "A confirmed half" and "HD's and Omega's split Ship Select,
//! measured"). Seat 0 is the keyboard, `@1` the second seat (`--preseat`).

use super::screens::TO_THE_SEATS;

/// Boots into `image`'s two-seat Ship Select under `controls.menu_back=choice`, then plays `play`.
fn on_the_ship_page(image: &str, tag: &str, choice: &str, play: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let none = oag_testdata::scratch::dir(&format!("{tag}-mods"));
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        tag,
        &format!(
            "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
             press cross; until screen=picker; ticks 30; press cross; \
             until screen.id=ship-select; ticks 30; config controls.menu_back={choice}; \
             ticks 10; {play}"
        ),
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

/// The PS2 original's rule: cross takes a hold back and puts it again, the second seat's Back
/// does nothing, the first seat's leaves held or not. A race starting would leave `ship-select`.
const TRIANGLE_BACK: &str = "press cross; ticks 10; press cross; ticks 10; press cross@1; \
     ticks 30; expect screen.id=ship-select; \
     press triangle@1; ticks 30; press triangle@1; ticks 30; expect screen.id=ship-select; \
     press cross@1; ticks 10; press cross; ticks 30; expect screen.id=ship-select; \
     press triangle; until screen.id=track-select within 600; ticks 30; press cross; \
     until screen.id=ship-select; ticks 30; press cross; ticks 10; press cross@1; \
     until stage!=menu within 4000";

/// The rule derived from HD and Omega: the second seat's Back does nothing with no hold, either
/// seat's Back takes a hold back and stays, cross on a held half does nothing, and the first
/// seat's Back leaves once nothing is held.
const CIRCLE_BACK: &str = "press circle@1; ticks 30; expect screen.id=ship-select; \
     press cross; ticks 10; press circle@1; ticks 30; expect screen.id=ship-select; \
     press cross@1; ticks 30; expect screen.id=ship-select; \
     press circle; ticks 30; expect screen.id=ship-select; \
     press cross; ticks 30; expect screen.id=ship-select; \
     press circle@1; ticks 10; press circle; until screen.id=track-select within 600; \
     ticks 30; press cross; until screen.id=ship-select; ticks 30; \
     press cross; ticks 10; press cross; ticks 10; press cross@1; \
     until stage!=menu within 4000";

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2s_own_back_button_gives_the_shared_page_the_originals_hold_buttons() {
    on_the_ship_page(
        "pulse-ps2-eu.chd",
        "split-ship-ps2-original",
        "original",
        TRIANGLE_BACK,
    );
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn menu_back_triangle_gives_the_shared_page_the_originals_hold_buttons() {
    on_the_ship_page(
        "pulse-ps2-eu.chd",
        "split-ship-ps2-triangle",
        "triangle",
        TRIANGLE_BACK,
    );
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn menu_back_circle_gives_the_shared_page_hds_hold_buttons() {
    on_the_ship_page(
        "pulse-ps2-eu.chd",
        "split-ship-ps2-circle",
        "circle",
        CIRCLE_BACK,
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_psps_own_back_button_gives_the_borrowed_shared_page_hds_hold_buttons() {
    on_the_ship_page(
        "pulse-psp-eu.chd",
        "split-ship-psp-original",
        "original",
        CIRCLE_BACK,
    );
}

/// HD's own flow: the first seat's Back leaves the second seat's page too, as its
/// `Team Selection Player 2` does, and the second seat's buttons do nothing on the first's.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hds_second_seat_page_hears_the_first_seats_back() {
    on_the_ship_page(
        "data/images/hdfury-ps3-eu-dec.iso",
        "split-ship-hd-pages",
        "original",
        "expect title=\"SHIP SELECT - PLAYER 1\"; press cross@1; press circle@1; ticks 30; \
         expect title=\"SHIP SELECT - PLAYER 1\"; press cross; ticks 60; \
         expect title=\"SHIP SELECT - PLAYER 2\"; press cross; ticks 30; \
         expect title=\"SHIP SELECT - PLAYER 2\"; press circle; ticks 60; \
         expect title=\"SHIP SELECT - PLAYER 1\"; press cross; ticks 60; press circle@1; \
         ticks 60; expect title=\"SHIP SELECT - PLAYER 1\"; press circle; \
         until screen.id=track-select within 600",
    );
}

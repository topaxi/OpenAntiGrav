//! The pause page a console draws over a race: Pure's is the disc's authored screen, Pulse's the
//! front end's list.

use n3ds_drive::shell::{self, PauseArt};
use oag_ui::frontend::Draw;

const SUPPORT: &str = include_str!("../menu-support.txt");

/// The words drawn by the pause page of a single race on the disc in `image`.
fn drawn(image: &str, title: &'static oag_title::Title) -> Vec<String> {
    let image = oag_testdata::image(image).expect("the image");
    let mut report = Vec::new();
    let mut shell = shell::load(&image.to_string_lossy(), SUPPORT, title, None, &mut report)
        .expect("the front end loads");
    let mut menu = shell::pause_menu(SUPPORT, &shell.strings, title, "single_race")
        .expect("the pause tree builds");
    let screens = title
        .pause_menu
        .and_then(|table| shell.pause_screens.for_mode(table, "single_race"));
    let rows = shell.atlases[shell::ROWS].take().expect("the rows' face");
    shell::pause_list(
        &mut menu,
        PauseArt {
            title,
            skin: &shell.skin,
            frame: &shell.frame,
            legend: shell.legend.as_ref(),
            rows: &rows,
            pens: shell.pens,
            placed: &shell.placed,
            screens: screens.as_ref(),
        },
    )
    .into_iter()
    .filter_map(|draw| match draw {
        Draw::Text { text, .. } | Draw::FacedText { text, .. } => Some(text),
        _ => None,
    })
    .collect()
}

#[test]
#[ignore = "needs the Pure PSP disc image"]
fn pures_pause_page_is_the_discs_own_screen() {
    let words = drawn("pure-psp-eu.chd", oag_pure::TITLE);
    // The confirm line is a widget of the disc's screen; the front end's list has none.
    assert!(
        words.iter().any(|word| word.ends_with("to Confirm")),
        "{words:?}"
    );
}

#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn pulses_pause_page_is_the_front_ends_list() {
    let words = drawn("pulse-psp-eu.chd", oag_pulse::TITLE);
    assert!(
        !words.iter().any(|word| word.ends_with("to Confirm")),
        "{words:?}"
    );
}

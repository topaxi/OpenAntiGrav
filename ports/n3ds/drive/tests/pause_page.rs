//! The pause page a console draws over a race: Pure's is the disc's authored screen, Pulse's the
//! front end's list.

use n3ds_drive::shell::{self, PauseArt};
use oag_ui::frontend::Draw;

const SUPPORT: &str = include_str!("../menu-support.txt");

/// The words drawn by the pause page of a single race on the disc in `image`, after a change to
/// `language` where one is named.
fn drawn(image: &str, title: &'static oag_title::Title, language: Option<&str>) -> Vec<String> {
    let lit = drawn_at(image, title, language, 0);
    lit.into_iter().map(|(word, _)| word).collect()
}

/// [`drawn`] with the cursor on `row`, and how opaque each word is.
fn drawn_at(
    image: &str,
    title: &'static oag_title::Title,
    language: Option<&str>,
    row: usize,
) -> Vec<(String, f32)> {
    page_at(image, title, language, row, (400, 240))
        .0
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, color, .. } | Draw::FacedText { text, color, .. } => {
                Some((text, color[3]))
            }
            _ => None,
        })
        .collect()
}

/// The pause page's draw list for a screen of `target` pixels, and the grid it is laid on.
fn page_at(
    image: &str,
    title: &'static oag_title::Title,
    language: Option<&str>,
    row: usize,
    target: (u32, u32),
) -> (Vec<Draw>, (f32, f32)) {
    let image = oag_testdata::image(image).expect("the image");
    let mut report = Vec::new();
    let mut shell = shell::load(&image.to_string_lossy(), SUPPORT, title, None, &mut report)
        .expect("the front end loads");
    if let Some(language) = language {
        let from = shell::Worded {
            plugins: &shell.plugins,
            language: &shell.language,
            layout: &shell.layout,
        };
        let words = shell::reword(
            &mut shell.archives,
            SUPPORT,
            title,
            &from,
            Some(language),
            &mut report,
        )
        .expect("the words read")
        .expect("the same faces");
        shell.strings = words.strings;
        shell.pause_screens = words.pause_screens;
    }
    let mut menu = shell::pause_menu(SUPPORT, &shell.strings, title, "single_race")
        .expect("the pause tree builds");
    menu.move_to_row(row);
    let screens = title
        .pause_menu
        .and_then(|table| shell.pause_screens.for_mode(table, "single_race"));
    let rows = shell.atlases[shell::ROWS].take().expect("the rows' face");
    let list = shell::pause_list(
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
            target,
        },
    );
    (list, shell.skin.space().size)
}

/// The dark tint behind the page reaches every edge of the screen it is drawn on, the bars
/// around the fitted page included.
#[test]
#[ignore = "needs the Pulse and Pure PSP disc images"]
fn the_pause_tint_covers_the_whole_screen() {
    for (image, title) in [
        ("pulse-psp-eu.chd", oag_pulse::TITLE),
        ("pure-psp-eu.chd", oag_pure::TITLE),
    ] {
        for target in [(400, 240), (480, 272)] {
            let (list, grid) = page_at(image, title, None, 0, target);
            let rect = list
                .iter()
                .find_map(|draw| match draw {
                    Draw::Fill { rect, .. } => Some(*rect),
                    _ => None,
                })
                .expect("a tint");
            let screen = (target.0 as f32, target.1 as f32);
            let fit = n3ds_drive::painter::Fit::of(grid, screen);
            let at = |x: f32, y: f32| (fit.left + x * fit.scale, fit.top + y * fit.scale);
            let low = at(rect[0], rect[1]);
            let high = at(rect[0] + rect[2], rect[1] + rect[3]);
            assert!(low.0 < 0.01 && low.1 < 0.01, "{image} {target:?}: {low:?}");
            assert!(
                high.0 > screen.0 - 0.01 && high.1 > screen.1 - 0.01,
                "{image} {target:?}: {high:?}"
            );
        }
    }
}

#[test]
#[ignore = "needs the Pure PSP disc image"]
fn pures_pause_page_is_the_discs_own_screen() {
    let words = drawn("pure-psp-eu.chd", oag_pure::TITLE, None);
    // The confirm line is a widget of the disc's screen; the front end's list has none.
    assert!(
        words.iter().any(|word| word.ends_with("to Confirm")),
        "{words:?}"
    );
}

#[test]
#[ignore = "needs the Pure PSP disc image"]
fn the_row_picked_is_the_one_lit_on_pures_pause_page() {
    for row in 0..4 {
        let words = drawn_at("pure-psp-eu.chd", oag_pure::TITLE, None, row);
        let rows: Vec<&(String, f32)> = ["Continue", "Options", "Restart", "Quit"]
            .iter()
            .filter_map(|name| {
                words
                    .iter()
                    .find(|(word, _)| word.eq_ignore_ascii_case(name))
            })
            .collect();
        assert_eq!(rows.len(), 4, "{words:?}");
        for (n, (word, alpha)) in rows.into_iter().enumerate() {
            assert_eq!(
                *alpha > 0.99,
                n == row,
                "{word} at {alpha}, the cursor on row {row}"
            );
        }
    }
}

#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn pulses_pause_page_is_the_front_ends_list() {
    let words = drawn("pulse-psp-eu.chd", oag_pulse::TITLE, None);
    assert!(
        !words.iter().any(|word| word.ends_with("to Confirm")),
        "{words:?}"
    );
}

#[test]
#[ignore = "needs the Pure PSP disc image"]
fn pures_pause_screen_is_worded_again_with_the_language() {
    let english = drawn("pure-psp-eu.chd", oag_pure::TITLE, None);
    let french = drawn("pure-psp-eu.chd", oag_pure::TITLE, Some("French"));
    assert!(
        !french.iter().any(|word| word.ends_with("to Confirm")),
        "{french:?}"
    );
    assert_eq!(english.len(), french.len(), "{french:?}");
}

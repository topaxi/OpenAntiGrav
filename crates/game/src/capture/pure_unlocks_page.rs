//! Wipeout Pure's `Show Unlocks` reveal as a still: `--menu-page pure-unlocks[:N]`, page N
//! (from 0) of a sample reveal of the four kinds of entry a race can open, worded by the disc's
//! own strings. The live reveal is `crate::app::session::endrace::pure`.

use anyhow::{Context, Result};
use oag_tables::pure_ai_stats::PureClass;
use oag_ui_screens::endrace::pure::reveal::{self, Reveal};

use oag_raceplay::campaign::pure_unlocks::{Entry, Kind};

/// The page name that asks for the still.
const PAGE: &str = "pure-unlocks";

/// The page number a `--menu-page` name asks for, `None` for any other page.
#[must_use]
pub(super) fn request(page: &str) -> Option<usize> {
    let rest = page.strip_prefix(PAGE)?;
    match rest.strip_prefix(':') {
        Some(number) => number.parse().ok(),
        None => rest.is_empty().then_some(0),
    }
}

/// The entries the still shows: a league and its circuit as the tenth gold opens them, the
/// liveries and a class.
fn sample() -> Vec<Entry> {
    let named = |kind, name: &str| Entry {
        kind,
        name: name.to_string(),
    };
    vec![
        named(Kind::League, "Classic"),
        named(Kind::Track, "Karbonis"),
        named(Kind::Liveries, ""),
        named(Kind::Class(PureClass::Flash), ""),
    ]
}

/// Draws page `page` of the sample reveal.
///
/// # Errors
///
/// No source is open, the disc has no such screen, or `page` is past the last.
pub(super) fn capture(
    page: usize,
    (race, title, strings): (
        Option<&oag_raceplay::Options>,
        &oag_title::Title,
        &oag_ui::language::StringTable,
    ),
    (font, menu_font, menu_skin): (
        &oag_ui::font::Atlas,
        Option<&oag_ui::font::Atlas>,
        &oag_title::MenuSkin,
    ),
    (space, globals): (
        oag_display::space::Space,
        &std::collections::HashMap<String, String>,
    ),
    sprites: &oag_hud::sprite::Sheet,
) -> Result<Vec<oag_ui::frontend::Draw>> {
    let race = race.context("--menu-page pure-unlocks needs a source open")?;
    let mut archives = super::open_for_previews(race)?;
    let root = title
        .front_end
        .map(|front_end| front_end.root)
        .context("this title names no front end")?;
    let faces = oag_ui_screens::picker::FaceScales {
        default: oag_ui_screens::picker::FaceScales::default_ratio(
            font.line_height,
            menu_font.map(|menu| menu.line_height),
            menu_skin.default_face_is_row_face,
        ),
        ..oag_ui_screens::picker::FaceScales::default()
    };
    let globals: Vec<(&str, &str)> = globals
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let grid = [space.size.0, space.size.1];
    let screen = oag_ui_screens::shell::endrace::pure::load_reveal(
        &mut archives,
        root,
        strings,
        faces,
        grid,
        &globals,
    )?;
    let pages: Vec<String> = sample().iter().map(|entry| entry.words(strings)).collect();
    let count = pages.len();
    let mut reveal = Reveal::new(pages).context("no entries")?;
    anyhow::ensure!(
        page < count,
        "page {page} is past the {count} of the sample"
    );
    for _ in 0..page {
        reveal.confirm();
    }
    Ok(reveal::draw_list(&reveal, &screen, &|src| sprites.get(src)))
}

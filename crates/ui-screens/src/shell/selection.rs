//! The race box's `Track Creation` and `Team Selection` off the disc ([`crate::picker`] draws
//! them): each screen's layout and the sheet it draws from.

use anyhow::{Context, Result};
use oag_hud::sprite::Sheet;
use oag_ui::language::StringTable;
use oag_ui::screen::Screens;

use super::campaign::read_footer;
use super::sprites::read_front_end_texture;
use crate::picker::{FaceScales, Kind, Layout};

/// The screen and its pictures.
#[derive(Debug)]
pub struct Selection {
    pub layout: Layout,
    /// The footer's `Confirm` and `Back`, off the front-end root.
    pub nav_legend: Option<crate::campaign::footer::NavigationLegend>,
    /// Where that root lays its footer line, for a host that types the line of an entry
    /// that cannot be confirmed there.
    pub ticker: Option<crate::campaign::footer::TickerLayout>,
    /// `base` with the screen's own images added.
    pub sprites: Sheet,
    /// The sheet's lines for the caller's loader log.
    pub report: Vec<String>,
}

/// The `kind` screen as `race_box`, the bytes of `title`'s race box definition
/// ([`oag_title::FrontEnd::race_box`]), lays it out. `globals` are the front-end root's, which
/// the file's own `FEGlobals->` references need.
///
/// # Errors
///
/// The file does not expand, or it authors no such screen.
pub fn selection_layout(
    kind: Kind,
    race_box: &[u8],
    title: &oag_title::Title,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    globals: &[(&str, &str)],
) -> Result<Layout> {
    let xml = oag_tables::fexml::text(race_box).context("expanding the race box")?;
    let screens = Screens::from_xml_with_fallback_globals(&xml, globals);
    let mut layout = Layout::read(&screens, kind, strings, faces, grid)
        .with_context(|| format!("{} is not on this screen", screen_name(kind)))?;
    if kind == Kind::Track {
        let labels = title.front_end.map_or(&[][..], |f| f.track_label_overrides);
        layout.override_labels(labels, strings);
    }
    // Pure's own row pitch; no other title sets one.
    layout.entry_pitch = title.campaign.flow.map(|flow| f32::from(flow.row_pitch));
    Ok(layout)
}

/// The screen's own name in the race box.
fn screen_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Track => "Track Creation",
        Kind::Ship => "Team Selection",
    }
}

/// The pictures and the footer of `layout`, [`selection_layout`]'s.
///
/// # Errors
///
/// The title has no front end.
pub fn read_selection(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    layout: Layout,
    strings: &StringTable,
    base: &Sheet,
    globals: &[(&str, &str)],
) -> Result<Selection> {
    let front_end = title.front_end.context("the title has no front end")?;
    let mut blobs: Vec<(String, Vec<u8>)> = Vec::new();
    for image in &layout.screen.images {
        if blobs.iter().any(|(src, _)| *src == image.src) {
            continue;
        }
        match read_front_end_texture(archives, &image.src) {
            Ok((_, blob)) => blobs.push((image.src.clone(), blob)),
            Err(error) => log::warn!("{}: {error:#} - the screen draws without it", image.src),
        }
    }
    let (nav_legend, ticker) = read_footer(archives, front_end.root, strings, globals);
    let mut report = Vec::new();
    let sprites = base.extended(&blobs, &mut report);
    Ok(Selection {
        layout,
        nav_legend,
        ticker,
        sprites,
        report,
    })
}

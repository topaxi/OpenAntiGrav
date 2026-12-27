//! `Team Selection` off the disc ([`crate::picker`] draws it): the screen's layout and the
//! sheet it draws from.

use anyhow::{Context, Result};
use oag_hud::sprite::Sheet;
use oag_ui::language::StringTable;
use oag_ui::screen::Screens;

use super::campaign::read_footer;
use super::sprites::read_front_end_texture;
use crate::picker::{FaceScales, Kind, Layout};

/// The screen and its pictures.
#[derive(Debug)]
pub struct ShipSelect {
    pub layout: Layout,
    /// The footer's `Confirm` and `Back`, off the front-end root.
    pub nav_legend: Option<crate::campaign::footer::NavigationLegend>,
    /// `base` with the screen's own images added.
    pub sprites: Sheet,
    /// The sheet's lines for the caller's loader log.
    pub report: Vec<String>,
}

/// `Team Selection` as `race_box`, the bytes of `title`'s race box definition
/// ([`oag_title::FrontEnd::race_box`]), lays it out. `globals` are the front-end root's, which
/// the file's own `FEGlobals->` references need.
///
/// # Errors
///
/// The file does not expand, or it authors no `Team Selection`.
pub fn ship_select_layout(
    race_box: &[u8],
    title: &oag_title::Title,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    globals: &[(&str, &str)],
) -> Result<Layout> {
    let xml = oag_tables::fexml::text(race_box).context("expanding the race box")?;
    let screens = Screens::from_xml_with_fallback_globals(&xml, globals);
    let mut layout = Layout::read(&screens, Kind::Ship, strings, faces, grid)
        .context("Team Selection is not on this screen")?;
    // Pure's own row pitch; no other title sets one.
    layout.entry_pitch = title.campaign.flow.map(|flow| f32::from(flow.row_pitch));
    Ok(layout)
}

/// The pictures and the footer of `layout`, [`ship_select_layout`]'s.
///
/// # Errors
///
/// The title has no front end.
pub fn read_ship_select(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    layout: Layout,
    strings: &StringTable,
    base: &Sheet,
    globals: &[(&str, &str)],
) -> Result<ShipSelect> {
    let front_end = title.front_end.context("the title has no front end")?;
    let mut blobs: Vec<(String, Vec<u8>)> = Vec::new();
    for image in &layout.screen.images {
        if blobs.iter().any(|(src, _)| *src == image.src) {
            continue;
        }
        match read_front_end_texture(archives, &image.src) {
            Ok((_, blob)) => blobs.push((image.src.clone(), blob)),
            Err(error) => log::warn!("{}: {error:#} - Team Selection draws without it", image.src),
        }
    }
    let (nav_legend, _) = read_footer(archives, front_end.root, strings, globals);
    let mut report = Vec::new();
    let sprites = base.extended(&blobs, &mut report);
    Ok(ShipSelect {
        layout,
        nav_legend,
        sprites,
        report,
    })
}

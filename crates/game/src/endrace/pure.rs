//! Wipeout Pure's race-ending pages, read off an open source - the
//! `oag_title::EndRaceDialect::Pure` half of [`super`]. The model and the drawing are
//! [`oag_ui_screens::endrace::pure`]; this reads the disc.

use anyhow::{Context, Result};
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::Layout;
use oag_ui_screens::endrace::pure::{BOX_AREA, Page};
use oag_ui_screens::picker::FaceScales;

use super::Trophy;

/// What [`load`] reads: the box every page sits in, each page's layout, and the trophies.
#[derive(Debug)]
pub struct PureScreens {
    pub box_area: Layout,
    pub pages: Vec<(Page, Layout)>,
    /// The three trophies' meshes, from `Race End Results`'s `TrophyPanel`; each page places
    /// them by its own `Mode3D` ([`Self::layout`]).
    pub trophies: Vec<Trophy>,
}

impl PureScreens {
    /// The layout of `page`.
    ///
    /// # Panics
    ///
    /// Never for a value [`load`] returned: it reads every page or fails.
    #[must_use]
    pub fn layout(&self, page: Page) -> &Layout {
        self.pages
            .iter()
            .find(|(candidate, _)| *candidate == page)
            .map(|(_, layout)| layout)
            .expect("load reads every page")
    }
}

/// Reads `entry` (the title's [`oag_title::FrontEnd::endrace_entry`]) off `archives`.
/// `fallback_globals` is the front end's own `Skin.xml` colour table.
///
/// # Errors
///
/// A missing or unreadable file, or one without `EndRace BoxArea` or any page.
pub fn load(
    archives: &mut oag_assets::Archives,
    entry: &str,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Result<PureScreens> {
    let blob = archives
        .read_name(entry)
        .with_context(|| format!("reading {entry}"))?;
    let xml = oag_tables::fexml::text(&blob).context("expanding the Pure EndRace screens")?;
    let screens = oag_ui::screen::Screens::from_xml_with_fallback_globals(&xml, fallback_globals);
    let box_area = Layout::read(&screens, BOX_AREA, strings, faces, grid)
        .with_context(|| format!("{BOX_AREA} is not on this screen"))?;
    let mut pages = Vec::new();
    for page in Page::ALL {
        let layout = Layout::read(&screens, page.screen(), strings, faces, grid)
            .with_context(|| format!("{} is not on this screen", page.screen()))?;
        pages.push((page, layout));
    }
    let results = &pages[0].1;
    let trophies = super::load_trophies(archives, results);
    Ok(PureScreens {
        box_area,
        pages,
        trophies,
    })
}

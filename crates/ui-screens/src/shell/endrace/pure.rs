//! Wipeout Pure's race-ending pages off the disc ([`crate::endrace::pure`] models and draws
//! them), the `oag_title::EndRaceDialect::Pure` half of [`super`].

use anyhow::{Context, Result};
use oag_ui::language::StringTable;

use crate::endrace::Layout;
use crate::endrace::pure::reveal;
use crate::endrace::pure::{BOX_AREA, Page};
use crate::picker::FaceScales;

/// What [`load`] reads: the box every page sits in and each page's layout.
#[derive(Debug)]
pub struct PureScreens {
    pub box_area: Layout,
    pub pages: Vec<(Page, Layout)>,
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
    Ok(PureScreens { box_area, pages })
}

/// `Show Unlocks Root`, the screen a race is left through, off the front end's own `Skin.xml`
/// (`root`, the title's [`oag_title::FrontEnd::root`]).
///
/// # Errors
///
/// A missing or unreadable file, or one without the screen.
pub fn load_reveal(
    archives: &mut oag_assets::Archives,
    root: &str,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Result<Layout> {
    let blob = archives
        .read_name(root)
        .with_context(|| format!("reading {root}"))?;
    let xml = oag_tables::fexml::text(&blob).context("expanding the front end's screens")?;
    reveal_layout(&xml, strings, faces, grid, fallback_globals)
}

/// [`load_reveal`] over the root file already read and expanded.
///
/// # Errors
///
/// A file without the screen.
pub fn reveal_layout(
    xml: &str,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Result<Layout> {
    let screens = oag_ui::screen::Screens::from_xml_with_fallback_globals(xml, fallback_globals);
    Layout::read(&screens, reveal::SCREEN, strings, faces, grid)
        .with_context(|| format!("{} is not on this screen", reveal::SCREEN))
}

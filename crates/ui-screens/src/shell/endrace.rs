//! Pulse's end-of-race screens off the disc ([`crate::endrace`] draws them).

pub mod pure;

use anyhow::{Context, Result};
use oag_ui::language::StringTable;
use oag_ui::screen::Screens;

use crate::endrace::Layout;
use crate::picker::FaceScales;

/// Pulse's screen file. See [`oag_hd::endrace::SCREEN_ENTRY`] for Wipeout HD/Fury's own copy,
/// at a different path, a different resolution and an almost entirely different widget
/// vocabulary.
pub const SCREEN_ENTRY: &str = r"Data\Plugins\PI001\GUI\EndRace_Definition.xml";

/// The three screens a single player sees, with the parsed file they came from.
#[derive(Debug)]
pub struct PulseScreens {
    pub screens: Screens,
    pub results: Layout,
    pub rewards: Layout,
    pub menu: Layout,
}

/// Reads [`SCREEN_ENTRY`]. `fallback_globals` are the front-end root's, which the file's own
/// `FEGlobals->` references need.
///
/// # Errors
///
/// A missing or unreadable entry, or a file without one of the three screens.
pub fn read_pulse(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Result<PulseScreens> {
    let blob = archives
        .read_name(SCREEN_ENTRY)
        .with_context(|| format!("reading {SCREEN_ENTRY}"))?;
    let xml = oag_tables::fexml::text(&blob).context("expanding EndRace_Definition.xml")?;
    let screens = Screens::from_xml_with_fallback_globals(&xml, fallback_globals);
    let results = Layout::read(&screens, "EndRace Results", strings, faces, grid)
        .context("EndRace Results is not on this screen")?;
    let rewards = Layout::read(&screens, "EndRace Rewards", strings, faces, grid)
        .context("EndRace Rewards is not on this screen")?;
    let menu = Layout::read(&screens, "EndRace Menu", strings, faces, grid)
        .context("EndRace Menu is not on this screen")?;
    Ok(PulseScreens {
        screens,
        results,
        rewards,
        menu,
    })
}

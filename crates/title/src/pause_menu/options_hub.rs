//! A title's OPTIONS drawn as a page of icon tiles with the chosen tile's settings beside them
//! (Wipeout 2048's, `docs/ui/pause-menu.md`, "2048").
//!
//! The settings themselves are the menu tree's (`assets/ui/menu.toml`): a tile names a page or
//! one setting row of it, never a list of rows, so a row added to the tree appears by itself.

/// The hub one title draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionsHub {
    /// The definition file that authors the chrome and the AUDIO widgets.
    pub definition: &'static str,
    /// The screen with the veil, the heading and the tick.
    pub chrome: &'static str,
    /// The screen with AUDIO's sliders, buttons and song bar.
    pub audio: &'static str,
    /// The tiles, three to a row, left to right and top to bottom.
    pub tiles: &'static [HubTile],
    /// The setting drawn as a row of pictures instead of a list row.
    pub strip: HubStrip,
    /// Rows that open a page of switches and show which are on: `(page id, setting prefix)`.
    pub summaries: &'static [(&'static str, &'static str)],
    /// The row ids no tile shows.
    pub hidden: &'static [&'static str],
    /// Pages a row opens that keep the menu's own look: they draw more than rows.
    pub listed: &'static [&'static str],
    /// The disc's string heading the rows another source hung beside OPTIONS, a page of GAME.
    pub loose_word: &'static str,
    /// The disc's page dot.
    pub dot: &'static str,
}

/// One tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubTile {
    /// The disc's string under the tile; `None` takes the page's or the row's own words.
    pub word: Option<&'static str>,
    /// The disc's icon.
    pub icon: &'static str,
    /// Which settings the tile shows.
    pub source: HubSource,
}

/// What a tile shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubSource {
    /// A page of the menu tree, by id.
    Page(&'static str),
    /// One row of the tree, by its setting key; the tile's page shows it alone and every other
    /// tile leaves it out.
    Setting(&'static str),
}

/// A setting's values as pictures side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubStrip {
    /// The setting key.
    pub setting: &'static str,
    /// `(value, the disc's icon)`, left to right.
    pub choices: &'static [(&'static str, &'static str)],
}

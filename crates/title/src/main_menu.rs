//! A title's own main menu, as its disc authors it: which rows, in what order,
//! which of them this build has something behind, and how a row attached to one
//! of them is drawn. Per-title behaviour as data ([ADR-0058]) and the vanilla
//! half of the menu/mod model ([ADR-0066]).
//!
//! The rows are **read off the disc** (`MainMenu_Definition.xml`'s `<Menu>` or
//! `<HorizMenu>`, `Skin.xml`'s `Main Menu` on Pure, `NEWGUI/Definition.xml`'s
//! `GameModeChoice` on 2048), in the order the file lists them, by the
//! `idstring` the file spells. Each ground-truth test that asserts a list here
//! reads the same file back and compares the whole list, so a row dropped or
//! reordered fails by name.
//!
//! [`OriginalRow::builds`] is ours: which row of
//! `assets/ui/menu.toml`'s `main` page that original row opens. `None` means
//! this build has nothing behind it (Multiplayer, Profile, an online mode, a
//! website) and the row is not drawn; it stays in the list so the list is the
//! disc's, and the report can say what is missing. So is
//! [`MainMenu::added_rows`], a page of ours on a menu whose disc has none.
//!
//! [ADR-0058]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0058-per-title-behaviour-is-title-data-with-provenance.md
//! [ADR-0066]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0066-the-menu-is-the-disc-plus-mods.md

use crate::effects::Origin;

/// One row of the original's main menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginalRow {
    /// The `idstring` the disc spells.
    pub disc_id: &'static str,
    /// The `id` of the `menu.toml` main-page row this opens, or `None` where
    /// this build has nothing behind it.
    pub builds: Option<&'static str>,
    /// The `idstring` of the help line the disc pairs with this row (`FE_HELP_RC`), shown under
    /// the row it builds in place of this project's own subtitle; `None` keeps ours. Read from
    /// the disc's string table by id, never copied.
    pub help: Option<&'static str>,
    /// The row of ours that takes this disc row's place where the title's front end is a
    /// grid of tiles. It changes no menu page: that is [`Self::builds`].
    pub tile: Option<TileRow>,
}

/// A row of ours on a disc tile's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRow {
    /// The `id` of the `menu.toml` main-page row the tile opens.
    pub row: &'static str,
    /// Our own drawing where the disc's glyph does not fit what the row does; `None` keeps
    /// the disc's.
    pub icon: Option<TileIcon>,
}

/// A drawing of this project's own for one touch tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileIcon {
    /// The sheet key its rasters are stored under.
    pub key: &'static str,
    /// The SVG document: white light shapes on a transparent square the size of the tile.
    pub svg: &'static [u8],
}

/// A page of ours offered as one more tile on a screen the disc authors as a grid of tiles:
/// after the screen's own, at their pitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenTile {
    /// The screen's name, as the disc's front end spells it.
    pub screen: &'static str,
    /// The `menu.toml` page id the tile opens; its title is the tile's word.
    pub page: &'static str,
    /// Our own drawing for the tile.
    pub icon: TileIcon,
}

/// The `menu.toml` main-page id of the MULTIPLAYER row, which every title shows.
pub const MULTIPLAYER: &str = "multiplayer";

/// How a row a mod attaches to another is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attached {
    /// Inline in the list, right after its parent. A flat-list front end: Pulse,
    /// Pure, 2048.
    Inline,
    /// Below its parent, shown only while the parent or one of its attached rows
    /// has focus. A horizontal top level with no room for more tabs: HD, Omega.
    /// **Chosen, not measured**: the discs author no second level on the main
    /// menu.
    Revealed,
}

/// A title's main menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainMenu {
    /// The rows, in the disc's order.
    pub rows: &'static [OriginalRow],
    /// How the MULTIPLAYER row reads where the title's own row is worded differently from
    /// this project's (Wipeout Pulse's `FE_MP`, `MULTIPLAYER & SHARING`); `None` keeps the
    /// project's `MULTIPLAYER`. The row itself sits where the disc's own multiplayer entry does
    /// (`OriginalRow::builds` is [`MULTIPLAYER`]), or comes from the built-in extras.
    pub multiplayer: Option<crate::MainRow>,
    /// The list when an update the title ships is mounted, where it differs (2048's
    /// v1.04 patch authors two more `GameModeChoice` tiles). `None` where it does
    /// not change.
    pub updated_rows: Option<&'static [OriginalRow]>,
    /// `menu.toml` main-page ids this title shows after its disc's own rows,
    /// where the disc authors no such row. **Chosen**: the disc's list stays
    /// [`Self::rows`], so a ground truth still reads it back whole.
    pub added_rows: &'static [&'static str],
    /// Pages of ours on the disc's own tile screens. **Chosen**: the disc has no such
    /// entry.
    pub screen_tiles: &'static [ScreenTile],
    /// How attached rows are drawn. **Chosen** for the title; the layout it follows
    /// (a strip or a column) is measured in [`crate::MenuSkin`].
    pub attached: Attached,
    /// Where `rows` was read.
    pub origin: Origin,
}

impl MainMenu {
    /// The rows to use, given whether the title's update is mounted.
    #[must_use]
    pub fn rows_for(&self, updated: bool) -> &'static [OriginalRow] {
        match (updated, self.updated_rows) {
            (true, Some(rows)) => rows,
            _ => self.rows,
        }
    }

    /// The `menu.toml` main-page ids this title shows: the disc's rows that open
    /// one, in the disc's order, then [`Self::added_rows`].
    pub fn built(&self, updated: bool) -> impl Iterator<Item = &'static str> {
        self.rows_for(updated)
            .iter()
            .filter_map(|row| row.builds)
            .chain(self.added_rows.iter().copied())
    }

    /// The disc rows this build has nothing behind.
    pub fn not_built(&self, updated: bool) -> impl Iterator<Item = &'static str> {
        self.rows_for(updated)
            .iter()
            .filter(|row| row.builds.is_none())
            .map(|row| row.disc_id)
    }
}

/// An [`OriginalRow`], for a title package's table.
#[must_use]
pub const fn original(disc_id: &'static str, builds: Option<&'static str>) -> OriginalRow {
    OriginalRow {
        disc_id,
        builds,
        help: None,
        tile: None,
    }
}

/// An [`OriginalRow`] with no menu row behind it, whose grid tile a row of ours takes.
#[must_use]
pub const fn original_tile(
    disc_id: &'static str,
    row: &'static str,
    icon: Option<TileIcon>,
) -> OriginalRow {
    OriginalRow {
        disc_id,
        builds: None,
        help: None,
        tile: Some(TileRow { row, icon }),
    }
}

/// An [`OriginalRow`] whose help line the disc authors under `help`.
#[must_use]
pub const fn original_with_help(
    disc_id: &'static str,
    builds: Option<&'static str>,
    help: &'static str,
) -> OriginalRow {
    OriginalRow {
        disc_id,
        builds,
        help: Some(help),
        tile: None,
    }
}

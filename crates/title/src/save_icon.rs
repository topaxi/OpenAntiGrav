//! Which picture each title's save icon is drawn from, and where (`docs/ui/save-notice.md`,
//! "The icon").

/// A title's save icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveIcon {
    /// The picture.
    pub art: SaveArt,
    /// Where it stands over the menus.
    pub menu: Spot,
    /// Where it stands over a race.
    pub race: Spot,
}

/// A place in the top right corner, on 2048's 960x544 screen: the box's top edge from the top and
/// its right edge in from the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    /// From the top, in 544ths of the height.
    pub top: u16,
    /// From the right, in 960ths of the width.
    pub right: u16,
}

impl Spot {
    /// Where 2048 draws it.
    pub const CORNER: Self = Self { top: 8, right: 96 };

    /// The corner, `top` 544ths down: under what a HUD keeps there.
    #[must_use]
    pub const fn under(top: u16) -> Self {
        Self {
            top,
            ..Self::CORNER
        }
    }
}

/// Where a title's picture comes from. A source that does not read leaves the engine's own
/// drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveArt {
    /// A picture the disc ships, drawn whole.
    Picture(&'static str),
    /// Two cells of a sheet, each `[x, y, width, height]` in its pixels: the profile's and a
    /// ghost's.
    Cells {
        /// The sheet of the HD style.
        sheet: &'static str,
        /// The sheet of the Fury style.
        fury: &'static str,
        /// The cell of a profile being saved.
        profile: [u32; 4],
        /// The cell of a ghost being saved.
        ghost: [u32; 4],
    },
    /// The texture of a HUD model the disc ships, its clear shape drawn white on the engine's
    /// own backing.
    Model(&'static str),
    /// The engine's own drawing.
    Own,
}

impl SaveArt {
    /// HD/Fury's `saveIcons` sheets, 256x128: the profile on the left, the ghost on the right.
    pub const HD_CELLS: Self = Self::Cells {
        sheet: "Data/FE/Images/saveIcons.gtf",
        fury: "Data/FE/Images/saveIcons_fury.gtf",
        profile: [0, 0, 128, 128],
        ghost: [128, 0, 128, 128],
    };
}

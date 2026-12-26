//! Which picture each title's save icon is drawn from (`docs/ui/save-notice.md`, "The icon").

/// Where a title's icon comes from. A source that does not read leaves the engine's own drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveIcon {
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
    /// A HUD model the disc ships, drawn flat on the engine's own backing.
    Model(&'static str),
    /// The engine's own drawing.
    Own,
}

impl SaveIcon {
    /// HD/Fury's `saveIcons` sheets, 256x128: the profile on the left, the ghost on the right.
    pub const HD_CELLS: Self = Self::Cells {
        sheet: "Data/FE/Images/saveIcons.gtf",
        fury: "Data/FE/Images/saveIcons_fury.gtf",
        profile: [0, 0, 128, 128],
        ghost: [128, 0, 128, 128],
    };
}

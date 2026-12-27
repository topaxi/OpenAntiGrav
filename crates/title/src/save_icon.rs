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
    /// How its opacity moves while it is up.
    pub pulse: Pulse,
    /// The icon on the PlayStation 2's pressing, where it differs.
    pub ps2: Option<&'static SaveIcon>,
}

impl SaveIcon {
    /// The icon of the pressing for `platform`.
    #[must_use]
    pub fn on(&self, platform: crate::Platform) -> Self {
        match (platform, self.ps2) {
            (crate::Platform::Ps2, Some(ps2)) => *ps2,
            _ => *self,
        }
    }
}

/// An opacity triangle of 255ths: from 255 down and back, one step each two ticks of 60
/// (`docs/ui/save-notice.md`, "The icon").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    /// What one step takes off.
    pub step: u8,
    /// The steps from full to the turn.
    pub steps: u8,
    /// The lowest it goes.
    pub low: u8,
}

impl Pulse {
    /// 2048's: down to 16 in steps of 5.
    pub const VITA: Self = Self {
        step: 5,
        steps: 48,
        low: 16,
    };
    /// The PSP's two: down to 15 in steps of 20, a cycle of 0.8 s.
    pub const PSP: Self = Self {
        step: 20,
        steps: 12,
        low: 15,
    };

    /// The opacity, `0.0..=1.0`, `ticks` after the icon came up.
    #[must_use]
    pub fn alpha(self, ticks: u32) -> f32 {
        let turn = u32::from(self.steps);
        let at = (ticks / 2) % (2 * turn);
        let down = at.min(2 * turn - at);
        let value = 255_u32.saturating_sub(u32::from(self.step) * down);
        value.max(u32::from(self.low)) as f32 / 255.0
    }
}

/// A picture that exists only inside an original's program, read from the player's own disc
/// (`docs/architecture/adr/0136-pictures-inside-a-program-are-read-from-the-players-disc.md`).
/// A 16-colour RGBA palette, then 4-bit texels swizzled as the PSP stores them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramPicture {
    /// The program on the disc.
    pub path: &'static str,
    /// Where the palette starts in it, one offset for each pressing known.
    pub offsets: &'static [u64],
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// The CRC-32 of the palette and texels together; a read that differs is not used.
    pub crc32: u32,
}

/// Where the PSP's white Memory Stick is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stick {
    /// Out of the program, where the disc ships it nowhere else.
    Program(&'static ProgramPicture),
    /// An entry of the disc's archives.
    Disc(&'static str),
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
    /// Where the PSP's two draw it: 32x32 at (432, 60) of 480x272.
    pub const PSP: Self = Self {
        top: 120,
        right: 32,
    };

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
    /// The PSP's Memory Stick, its white multiplied by the colour the original gives it.
    Stick {
        /// Where the picture is read from.
        from: Stick,
        /// The colour on the notice screen and over the menus.
        menu_tint: [u8; 3],
        /// The colour over a race.
        race_tint: [u8; 3],
    },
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

//! Pure's save icon: a Memory Stick that its disc ships only inside the program
//! (`docs/ui/save-notice.md`, "The icon").

use oag_title::save_icon::{ProgramPicture, Spot};

/// The picture: 64x64, in the white and grey the original tints blue.
pub const PICTURE: ProgramPicture = ProgramPicture {
    path: "PSP_GAME/SYSDIR/BOOT.BIN",
    // Europe, then the USA.
    offsets: &[2_638_352, 2_664_976],
    width: 64,
    height: 64,
    crc32: 0x521c_021c,
    tint: [17, 172, 208],
};

/// Where the original draws it while the card is busy: 32x32 at (432, 60) of 480x272.
pub const SPOT: Spot = Spot {
    top: 120,
    right: 32,
};

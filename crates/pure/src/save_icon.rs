//! Pure's save icon: a Memory Stick that its disc ships only inside the program
//! (`docs/ui/save-notice.md`, "The icon").

use oag_title::save_icon::{ProgramPicture, SaveArt, Stick};

/// The picture: 64x64, white and grey.
pub const PICTURE: ProgramPicture = ProgramPicture {
    path: "PSP_GAME/SYSDIR/BOOT.BIN",
    // Europe, then the USA's 2.00 and 1.04.
    offsets: &[2_638_352, 2_664_976, 2_639_440],
    width: 64,
    height: 64,
    crc32: 0x521c_021c,
};

/// The picture in the blue the original gives it everywhere.
pub const ART: SaveArt = SaveArt::Stick {
    from: Stick::Program(&PICTURE),
    menu_tint: [17, 172, 208],
    race_tint: [17, 172, 208],
};

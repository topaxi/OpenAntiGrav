//! Pulse's save icon (`docs/ui/save-notice.md`, "The icon"): on the PSP the Memory Stick its
//! `Data.wad` ships, on the PlayStation 2 the disc's stick model.

use oag_title::save_icon::{Pulse, SaveArt, SaveIcon, Spot, Stick};

/// The PSP's icon.
pub const ICON: SaveIcon = SaveIcon {
    art: SaveArt::Stick {
        from: Stick::Disc("hash:075EFED6"),
        menu_tint: [51, 166, 185],
        // Read from a video of the original, not from its draw call.
        race_tint: [16, 172, 208],
    },
    menu: Spot::PSP,
    race: Spot::PSP,
    pulse: Pulse::PSP,
    ps2: Some(&PS2),
};

/// The PlayStation 2's, whose disc ships no such picture.
const PS2: SaveIcon = SaveIcon {
    art: SaveArt::Model("Data\\HUD\\memory_stick_anim.vex"),
    menu: Spot::CORNER,
    race: Spot::under(72),
    pulse: Pulse::VITA,
    ps2: None,
};

//! Pure's race load screen (`docs/ghidra/functions/psp-pure-eu/loading-screen.md`).

use oag_title::loading::{Picture, PictureSource};
use oag_title::Loading;

/// The plaintext executable both pressings keep the two pictures in.
const EXECUTABLE: &str = "PSP_GAME/SYSDIR/BOOT.BIN";

/// What Pure's race load draws: the layout file places the frame art and the league mark
/// compiled into the executable, and the disc's own loading word in the chosen language.
pub const LOADING: Loading = Loading {
    wave: None,
    features: &[],
    chrome: &[],
    palette: None,
    caption: None,
    deck: None,
    labels: None,
    progression: None,
    layout: Some(r"Data\XML\LoadingScreen_Pure.toml"),
    game_tips: None,
    demo_still: None,
    pictures: &[
        Picture {
            asset: "frame",
            source: PictureSource::Executable {
                file: EXECUTABLE,
                // 512x256, 4 bpp.
                header: [0x00, 0x02, 0x00, 0x01, 0x04, 0x00, 0x01, 0x03],
            },
        },
        Picture {
            asset: "league",
            source: PictureSource::Executable {
                file: EXECUTABLE,
                // 128x32, 4 bpp.
                header: [0x80, 0x00, 0x20, 0x00, 0x04, 0x00, 0x01, 0x03],
            },
        },
        Picture {
            asset: "word",
            source: PictureSource::Entry(r"Data\Defaults\loading_{language}.mip"),
        },
    ],
};

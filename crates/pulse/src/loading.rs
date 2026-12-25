//! The loading screen's wave, as Pulse authored it.
//!
//! Every number here was read out of `Loading_DrawWave` (`0x0890a8e4`) or the
//! `.rodata` beside it, and is documented at
//! `docs/ghidra/functions/psp-pulse-usa/loading-screen.md`. A table in the
//! [ADR-0022] sense: the algorithm that consumes them is
//! [`oag_render::loading`] and stays there, because it is a mechanism rather
//! than a fact about a release.
//!
//! **The reference space these are written in does not live here.**
//! `oag_render::loading::REF_WIDTH`/`REF_HEIGHT` are the PSP's 480x272, which is
//! a console fact under [ADR-0004] rather than a title one, and the renderer's
//! own deliberate divergence: it computes in that space and maps to the target
//! framebuffer, where the PS2 port kept the PSP's numbers on a 640-wide screen
//! and drew the wave in the wrong place. Copying 480x272 into a title package
//! would plant a second copy of a leak the split is trying to close.
//!
//! [ADR-0004]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0004-asset-pipeline.md
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md

/// Pulse's loading screen: the tip's picture, the wave over it, then the tip's title, body,
/// help line and `MSC_LOADING` (`docs/ghidra/functions/psp-pulse-usa/loading-screen.md`,
/// "The tip screen"). [`TIP_CARD`] is the layout.
pub static LOADING: oag_title::Loading = oag_title::Loading {
    wave: Some(oag_title::loading::Wave {
        tips: TIPS_ENTRY,
        glow_strip: GLOW_STRIP_ENTRY,
        depth: WAVE_DEPTH,
        card: Some(TIP_CARD),
    }),
    // Pulse has no illustrated features and no caption id: its screen is the
    // wave with a tip over it, and the word above them is this build's own
    // heading. See `oag_title::Loading`.
    features: &[],
    chrome: &[],
    palette: None,
    caption: None,
    deck: None,
    labels: None,
    progression: None,
    layout: None,
    game_tips: None,
    demo_still: None,
    pictures: &[],
};

/// The tip's layout, from `Loading_DrawText` (`0x0890a4ec`), `Loading_Show` (`0x0890aed8`) and
/// the `PI_LoadingScreen` parser (`0x088c0aa0`). Positions and wrap defaults read off the live
/// `g_loading_tip` record.
pub const TIP_CARD: oag_title::loading::TipCard = oag_title::loading::TipCard {
    picture: [480.0, 272.0],
    title_at: [240.0, 55.0],
    body_at: [240.0, 80.0],
    wrap: 220.0,
    line_gap: 15.0,
    title_scale: 1.2,
    // `0xfffbf67a`, the PSP's `ABGR` word.
    title_colour: [122.0 / 255.0, 246.0 / 255.0, 251.0 / 255.0, 1.0],
    help: ("MSC_LOAD_HELP", [240.0, 160.0]),
    help_on: &[oag_title::Platform::Psp],
    loading: ("MSC_LOADING", [50.0, 0.0]),
    groups: &[
        (
            "Pickup",
            oag_title::loading::TipRule::WeaponlessOnly("Turbo"),
        ),
        (
            "Gameplay",
            oag_title::loading::TipRule::WeaponlessRefuses("Weapon Pads"),
        ),
        (
            "Gamemode",
            oag_title::loading::TipRule::GameType(["Campaign", "Racebox", "adhoc", "online"]),
        ),
        (
            "Features",
            oag_title::loading::TipRule::NetworkRefuses("Photo Mode"),
        ),
        ("Speedclass", oag_title::loading::TipRule::SpeedClass),
    ],
    // Both point at wipeout-game.com, which is gone.
    own: &[
        oag_title::loading::OwnTip {
            replaces: "MSC_LOAD_SHIPSKIN",
            title: None,
            body: "OAG_TIP_SHIP_SKIN_BODY",
        },
        oag_title::loading::OwnTip {
            replaces: "MSC_LOAD_DOWNLOAD",
            title: Some("OAG_TIP_MODS_TITLE"),
            body: "OAG_TIP_MODS_BODY",
        },
    ],
};

/// Where the wave's three lines stand in stereo 3D: the fast oscillator nearest, the slow one
/// behind it, the calm blend just behind the screen. **Chosen, not measured** (the original
/// has no 3D), and each well inside the race camera's far offset (about 4 % of the width).
pub const WAVE_DEPTH: [f32; BANDS] = [-0.012, -0.006, 0.004];

/// The disc entry holding the **26** `<PI_LoadingScreen>` tips.
///
/// `Data.wad` entry **1126** on the USA pressing and **1125** on the EU one -
/// which is exactly why it is reached by name rather than by index. The count
/// read 30 and the index was written as if both pressings shared it until
/// 2026-08-09; both are measured now.
pub const TIPS_ENTRY: &str = r"Data\Plugins\loading\Definition.xml";

/// The 32x32 cyan strip every column of the wave samples.
///
/// `Data.wad` entry 68, name hash `d857f34b`. The only asset the original's
/// loading screen touches, which is what makes the screen drawable while the
/// thing being loaded does not exist yet.
pub const GLOW_STRIP_ENTRY: &str = r"Data\Defaults\Loading\LoadingPulseOverlay.mip";

/// Columns across the strip.
///
/// The original steps screen X by 2 from 0 to 480. This is the random walk's
/// step count as much as it is a geometry figure - see the module doc comment
/// on why it does not scale with resolution.
pub const COLUMNS: usize = 240;

/// Bands drawn per column: the two oscillator layers, and the slew-limited
/// blend of them.
pub const BANDS: usize = 3;

/// Where the strip sits, in reference pixels from the top.
pub const BASELINE_Y: f32 = 220.0;

/// Quad height, and the glow strip's own size.
pub const STRIP_SIZE: f32 = 32.0;

/// The heartbeat.
///
/// 24 floats straight out of `.rodata` at `0x08a88034`, byte-identical in the
/// EU and PS2 builds. Two peaks of 99 with a shallow trough between them, a
/// decay tail, then six frames of silence. At the loading thread's 30 Hz that
/// is one beat every 0.8 s, and it is why the game is called Pulse.
pub const ENVELOPE: [f32; 24] = [
    0.0, 0.0, 10.0, 40.0, 70.0, 99.0, 70.0, 40.0, 10.0, 40.0, 70.0, 99.0, 70.0, 40.0, 30.0, 20.0,
    10.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
];

/// The envelope's own maximum, which is what it is divided by.
pub const ENVELOPE_PEAK: f32 = 99.0;

/// Amplitude floor. The wave idles at a tenth rather than going fully flat.
pub const ENVELOPE_FLOOR: f32 = 0.1;

/// Tracking rates for the two oscillator layers, from `g_loading_wave_rates`.
pub const LAYER_RATES: [f32; 2] = [0.1, 0.05];

/// Per-column damping applied to each layer's energy.
pub const ENERGY_DAMPING: f32 = 0.985;

/// Full width of the per-column random impulse: uniform in `+/-7.5`.
pub const ENERGY_IMPULSE: f32 = 15.0;

/// Most the slew-limited band moves in one column.
pub const SLEW_STEP: f32 = 0.5;

/// How far the slew-limited band must lag before it moves at all.
pub const SLEW_DEADBAND: f32 = 4.0;

/// Weights blending the two layers into the third band.
pub const BLEND_WEIGHTS: [f32; 2] = [0.7, 0.3];

/// Low bound of the amplitude ramp across X, in reference pixels.
pub const AMPLITUDE_RAMP: (i32, i32) = (30, 286);

/// Low and high bounds of the alpha ramp across X, in reference pixels.
///
/// Tints `0xff000000` to `0xff808080` in the original.
pub const ALPHA_RAMP: (i32, i32) = (10, 350);

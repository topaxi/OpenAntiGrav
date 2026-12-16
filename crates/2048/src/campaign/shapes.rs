//! The button each `M_BUTTONSHAPE` value makes on the campaign map
//! (`TouchCampaign_BuildEventButtons` `0x810f041e`;
//! `docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
//! "The button's shape"). Every number is the executable's.

use oag_title::canvas_shape::{CanvasArt, CanvasIcon, CanvasShape, HEXAGON, Run};

/// The large mode glyphs, by kind (race, speed lap, zone, elimination):
/// `0x817326dc`, `0x817326e4`, `0x817326f4`, `0x817326ec`, `v` 0.0993.
const LARGE_GLYPHS: [[f32; 2]; 4] = [
    [f32::from_bits(0x3cbc_cccc), f32::from_bits(0x3dcb_3333)],
    [f32::from_bits(0x3e54_cccd), f32::from_bits(0x3dcb_3333)],
    [f32::from_bits(0x3f13_8000), f32::from_bits(0x3dcb_3333)],
    [f32::from_bits(0x3ec8_999a), f32::from_bits(0x3dcb_3333)],
];
/// [`LARGE_GLYPHS`] 49.2 atlas pixels higher (`v - 0.024023438`), the
/// triangle's.
const TRIANGLE_GLYPHS: [[f32; 2]; 4] = [
    [LARGE_GLYPHS[0][0], LARGE_GLYPHS[0][1] - 0.024_023_438],
    [LARGE_GLYPHS[1][0], LARGE_GLYPHS[1][1] - 0.024_023_438],
    [LARGE_GLYPHS[2][0], LARGE_GLYPHS[2][1] - 0.024_023_438],
    [LARGE_GLYPHS[3][0], LARGE_GLYPHS[3][1] - 0.024_023_438],
];
/// `0x817326fc`: the season cups' emblem.
const CUP_EMBLEM: [f32; 2] = [f32::from_bits(0x3cbc_cccc), f32::from_bits(0x3e75_3334)];
/// `0x81732704`: the last cup's, larger.
const FINAL_EMBLEM: [f32; 2] = [f32::from_bits(0x3e54_cccd), f32::from_bits(0x3e75_3334)];
/// `0x8173270c`: a clear part of the atlas, so these tiles show no glyph.
const BLANK: [f32; 2] = [f32::from_bits(0x3f3f_4000), f32::from_bits(0x3f4b_0000)];

/// The 24 cells of the big hexagon.
const BIG_CELLS: &[Run] = &[Run(0, 0, 4), Run(1, -1, 5), Run(2, -1, 5), Run(3, 0, 4)];
const BIG_RING: &[Run] = &[
    Run(-1, -1, 5),
    Run(0, -2, -1),
    Run(0, 5, 6),
    Run(1, -3, -2),
    Run(1, 6, 7),
    Run(2, -3, -2),
    Run(2, 6, 7),
    Run(3, -2, -1),
    Run(3, 5, 6),
    Run(4, -1, 5),
];

const fn block(first_column: i8, width: u8, height: u8, art: CanvasArt) -> Option<CanvasIcon> {
    Some(CanvasIcon {
        first_column,
        size: (width, height),
        art,
    })
}

const fn big(name: &'static str, art: CanvasArt) -> CanvasShape {
    CanvasShape {
        name,
        cells: BIG_CELLS,
        ring: BIG_RING,
        centre: (2.0, 1.5),
        wave_radius: 8.0,
        icon: block(-1, 7, 4, art),
        stand_in: false,
    }
}

/// Values 1 and 2.
pub static TROPHY: CanvasShape = big("trophy", CanvasArt::ByKind(LARGE_GLYPHS));
/// Values 9 and 10: the 2048 and 2049 cups.
pub static CUP: CanvasShape = big("cup", CanvasArt::Fixed(CUP_EMBLEM));

/// Value 3: an apex-up triangle of side four.
pub static TRIANGLE: CanvasShape = CanvasShape {
    name: "triangle",
    cells: &[Run(0, 2, 2), Run(1, 1, 3), Run(2, 0, 4), Run(3, -1, 5)],
    ring: &[
        Run(-2, 2, 2),
        Run(-1, 1, 3),
        Run(0, 0, 1),
        Run(0, 3, 4),
        Run(1, -1, 0),
        Run(1, 4, 5),
        Run(2, -2, -1),
        Run(2, 5, 6),
        Run(3, -3, -2),
        Run(3, 6, 7),
        Run(4, -4, 8),
    ],
    centre: (2.0, 2.0),
    wave_radius: 8.0,
    icon: block(-1, 7, 4, CanvasArt::ByKind(TRIANGLE_GLYPHS)),
    stand_in: false,
};

/// Value 4, a prototype ship challenge: an apex-up triangle of side two.
pub static SHIP_CHALLENGE: CanvasShape = CanvasShape {
    name: "ship-challenge",
    cells: &[Run(0, 0, 0), Run(1, -1, 1)],
    ring: &[],
    centre: (0.0, 1.0),
    wave_radius: 5.5,
    icon: block(-2, 2, 2, CanvasArt::Fixed(BLANK)),
    stand_in: false,
};

/// Value 5, a speed lap: the event's cell and the one to its right.
pub static SPEED_LAP_RIGHT: CanvasShape = CanvasShape {
    name: "speed-lap-right",
    cells: &[Run(0, 0, 1)],
    ring: &[Run(-1, -1, 3), Run(0, -2, -1), Run(0, 2, 3), Run(1, -2, 2)],
    centre: (0.0, 0.0),
    wave_radius: 5.0,
    icon: block(0, 2, 1, CanvasArt::Fixed(BLANK)),
    stand_in: false,
};

/// Value 6, a speed lap: the event's cell and the one to its left, the mirror
/// of [`SPEED_LAP_RIGHT`].
pub static SPEED_LAP_LEFT: CanvasShape = CanvasShape {
    name: "speed-lap-left",
    cells: &[Run(0, -1, 0)],
    ring: &[Run(-1, -3, 1), Run(0, -3, -2), Run(0, 1, 2), Run(1, -2, 2)],
    centre: (0.0, 0.0),
    wave_radius: 5.0,
    icon: block(-1, 2, 1, CanvasArt::Fixed(BLANK)),
    stand_in: false,
};

/// Value 8, a phantom challenge: four cells in a parallelogram.
pub static PHANTOM_CHALLENGE: CanvasShape = CanvasShape {
    name: "phantom-challenge",
    cells: &[Run(0, -1, 0), Run(1, -1, 0)],
    ring: &[],
    centre: (0.0, 0.0),
    wave_radius: 5.0,
    icon: block(-1, 2, 2, CanvasArt::Fixed(BLANK)),
    stand_in: false,
};

/// Value 11, the final cup: 54 cells.
pub static FINAL_CUP: CanvasShape = CanvasShape {
    name: "final-cup",
    cells: &[
        Run(0, 2, 8),
        Run(1, 1, 9),
        Run(2, 0, 10),
        Run(3, 0, 10),
        Run(4, 1, 9),
        Run(5, 2, 8),
    ],
    ring: &[
        Run(-1, 1, 9),
        Run(0, 0, 1),
        Run(0, 9, 10),
        Run(1, -1, 0),
        Run(1, 10, 11),
        Run(2, -2, -1),
        Run(2, 11, 12),
        Run(3, -2, -1),
        Run(3, 11, 12),
        Run(4, -1, 0),
        Run(4, 10, 11),
        Run(5, 0, 1),
        Run(5, 9, 10),
        Run(6, 1, 9),
    ],
    centre: (5.0, 2.5),
    wave_radius: 10.0,
    icon: block(0, 11, 6, CanvasArt::Fixed(FINAL_EMBLEM)),
    stand_in: false,
};

/// Every shape, for the loader to bake.
pub static ALL: [&CanvasShape; 9] = [
    &HEXAGON,
    &TROPHY,
    &CUP,
    &TRIANGLE,
    &SHIP_CHALLENGE,
    &SPEED_LAP_RIGHT,
    &SPEED_LAP_LEFT,
    &PHANTOM_CHALLENGE,
    &FINAL_CUP,
];

/// The button of an event authoring `M_BUTTONSHAPE` `button_shape`; the
/// builder's default is the hexagon.
#[must_use]
pub fn of(button_shape: Option<i64>) -> &'static CanvasShape {
    match button_shape {
        Some(1 | 2) => &TROPHY,
        Some(3) => &TRIANGLE,
        Some(4) => &SHIP_CHALLENGE,
        Some(5) => &SPEED_LAP_RIGHT,
        Some(6) => &SPEED_LAP_LEFT,
        Some(8) => &PHANTOM_CHALLENGE,
        Some(9 | 10) => &CUP,
        Some(11) => &FINAL_CUP,
        _ => &HEXAGON,
    }
}

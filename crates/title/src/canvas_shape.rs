//! The button a campaign event is on a canvas map: which lattice cells it
//! covers, what rings them and what its face shows. Data only; the front end
//! draws it (`docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
//! "The button's shape").

/// A run of cells on one row, `(row, first column, last column)`, both ends
/// included, from the event's own cell (`column + row` even there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run(pub i8, pub i8, pub i8);

/// The block of cells the icon writer (`0x81072702`) shifts onto the atlas.
/// Only the block's cells that the shape owns are written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasIcon {
    /// The block's first column, from the event's cell; it starts on the
    /// event's row.
    pub first_column: i8,
    /// Columns and rows of the block.
    pub size: (u8, u8),
    pub art: CanvasArt,
}

/// Where the block's crop of the atlas starts, `(u, v)` as atlas fractions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CanvasArt {
    /// One crop whatever the event.
    Fixed([f32; 2]),
    /// One crop by the event's kind: race, speed lap, zone, elimination.
    ByKind([[f32; 2]; 4]),
}

/// One button shape.
#[derive(Debug, PartialEq)]
pub struct CanvasShape {
    /// Unique among a title's shapes: it keys the baked pictures.
    pub name: &'static str,
    /// The cells the button owns: painted, raised and hit.
    pub cells: &'static [Run],
    /// The cells its ring mode is written into; empty for a button with none.
    pub ring: &'static [Run],
    /// The button's centre, `(columns, rows)` from the event's cell: where the
    /// wave around it starts.
    pub centre: (f32, f32),
    /// The wave's radius in lattice units while the button is the current one.
    pub wave_radius: f32,
    pub icon: Option<CanvasIcon>,
    /// The button's footprint and crop were not read: it is drawn as a hexagon
    /// at its block's centre under the disc's own mode icon, and hit by that
    /// hexagon's box.
    pub stand_in: bool,
}

impl Run {
    /// The runs' cells as `(column, row)` offsets.
    pub fn offsets(runs: &'static [Run]) -> impl Iterator<Item = (i32, i32)> {
        runs.iter().flat_map(|&Run(row, first, last)| {
            (i32::from(first)..=i32::from(last)).map(move |column| (column, i32::from(row)))
        })
    }
}

impl CanvasShape {
    /// The cells of the button of the event at `first`.
    pub fn cells_at(&self, first: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
        Run::offsets(self.cells).map(move |(column, row)| (first.0 + column, first.1 + row))
    }

    /// The ring cells of the button of the event at `first`.
    pub fn ring_at(&self, first: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
        Run::offsets(self.ring).map(move |(column, row)| (first.0 + column, first.1 + row))
    }
}

/// The icon crop origins of the small mode glyphs, by kind (race, speed lap,
/// zone, elimination): `0x817326bc`, `0x817326c4`, `0x817326d4`, `0x817326cc`, written by
/// `0x81072a32`.
const SMALL_GLYPHS: [[f32; 2]; 4] = [
    [f32::from_bits(0x3ed4_999a), 0.0],
    [f32::from_bits(0x3f01_e666), 0.0],
    [f32::from_bits(0x3f31_199a), 0.0],
    [f32::from_bits(0x3f19_8000), 0.0],
];

/// The six cells of an ordinary event, `m_buttonShape` 0 and every value the
/// builder does not single out (vtable `0x8150abb8`).
pub static HEXAGON: CanvasShape = CanvasShape {
    name: "hexagon",
    cells: &[Run(0, 0, 2), Run(1, 0, 2)],
    ring: &[
        Run(-1, -1, 3),
        Run(0, -2, -1),
        Run(0, 3, 4),
        Run(1, -2, -1),
        Run(1, 3, 4),
        Run(2, -1, 3),
    ],
    centre: (1.0, 0.5),
    wave_radius: 7.0,
    icon: Some(CanvasIcon {
        first_column: 0,
        size: (3, 2),
        art: CanvasArt::ByKind(SMALL_GLYPHS),
    }),
    stand_in: false,
};

/// The downloadable campaigns' buttons. **Chosen, not measured**: their block
/// is half the time of odd parity, where six cells are not the hexagon around a
/// lattice vertex, and their classes' footprint and crop were not read.
pub static TIER_STAND_IN: CanvasShape = CanvasShape {
    name: "hexagon",
    cells: HEXAGON.cells,
    ring: HEXAGON.ring,
    centre: HEXAGON.centre,
    wave_radius: HEXAGON.wave_radius,
    icon: None,
    stand_in: true,
};

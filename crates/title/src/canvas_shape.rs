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
};

/// The mode glyphs a downloadable campaign's buttons carry: one per `+0x114`
/// value the tier painter switches on (`0x810f7d68`, its Fury twin
/// `0x810f4bec`), `docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
/// "The downloadable campaigns' nodes".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TierGlyph {
    SingleRace,
    Tournament,
    TimeTrial,
    SpeedLap,
    Zone,
    Elimination,
    ZoneBattle,
    Detonator,
}

impl TierGlyph {
    pub const ALL: [Self; 8] = [
        Self::SingleRace,
        Self::Tournament,
        Self::TimeTrial,
        Self::SpeedLap,
        Self::Zone,
        Self::Elimination,
        Self::ZoneBattle,
        Self::Detonator,
    ];
}

/// The medal a node was earned with: its grade (`0` gold, `1` silver, `2`
/// bronze, `0x810bca2a`) and the difficulty rung it was earned at (`0` easy to
/// `2` hard, `0x810bcc06`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TierMedal {
    pub grade: u8,
    pub rung: u8,
}

/// How a downloadable campaign's map paints its nodes. Every node is a raised
/// [`HEXAGON`] in the state colour, with the ring cells of [`Self::ring`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TierMap {
    /// The atlas crop of each [`TierGlyph`], in [`TierGlyph::ALL`]'s order, on
    /// the campaign's own canvas atlas, as the `f32` bits of the fractions.
    pub glyphs: [[u32; 2]; 8],
    /// The ring fill every node's button takes.
    pub ring: u8,
    /// The atlas crop of a medalled node's hexagon, `[grade][rung]` with grade
    /// gold, silver, bronze and rung easy, medium, hard, as the `f32` bits.
    pub medals: [[[u32; 2]; 3]; 3],
    /// The team and class emblems of the craft the campaign flies, as the map's
    /// badge strip shows them.
    pub emblems: [&'static str; 2],
}

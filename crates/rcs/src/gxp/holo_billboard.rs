//! The scroll rates of 2048's holographic billboard, `nr_billboardholographicscanlines` and
//! `wes_billboardholographicscanlines`, whose programs are HD's
//! (`docs/formats/2048-material-params.md`, "The holographic billboard runs HD's program").
//!
//! The Vita's USSE operands are only listed in Python (`scripts/vita-usse.py`), so this reads
//! the literal records at the word indices the programs were disassembled to use: word 2 of
//! the vertex programs is the `cellTile` scroll per second, subtracted from `v`; words 6, 7
//! and 8 of the unlit fragment programs are the overlay's threshold `0.5`, its gain `(2, 2)`
//! and the scanline drift per second. The second shape carries no rate literal: its programs
//! declare `TimeConstant1` (the drift), `scanlineSpeed` (added to the layer's `v`) and
//! `scanlineuvscale`, which are material parameters.

use super::{Program, programs};

const SCROLL: u32 = 2;
const THRESHOLD: u32 = 6;
const GAIN: u32 = 7;
const DRIFT: u32 = 8;
/// Two half floats of `2.0`.
const GAIN_TWO: u32 = 0x4000_4000;
/// The half float `0.5`.
const HALF_THRESHOLD: u32 = 0x3800;

/// The rates of one file, texture coordinate units per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BillboardRates {
    /// Added to both of the scanline tap's coordinates.
    pub drift: f32,
    /// Added to the second layer's `v`.
    pub layer_scroll: f32,
}

/// What one file's programs author.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Billboard {
    /// The programs' own literals.
    Literal(BillboardRates),
    /// The material's `TimeConstant1`, `scanlineSpeed` and `scanlineuvscale`.
    Parameters,
}

fn literal(program: &Program, word: u32) -> Option<u32> {
    program
        .literals
        .iter()
        .find(|&&(at, _)| at == word)
        .map(|&(_, bits)| bits)
}

fn declares(program: &Program, names: &[&str]) -> bool {
    names.iter().all(|n| program.parameter(n).is_some())
}

/// Whether a fragment program has the billboard's shape.
fn combines(program: &Program) -> bool {
    program.is_fragment()
        && declares(
            program,
            &[
                "BillboardDiffuseImage",
                "cellTileTexture",
                "smokeTexture",
                "time",
            ],
        )
        && literal(program, THRESHOLD) == Some(HALF_THRESHOLD)
        && literal(program, GAIN) == Some(GAIN_TWO)
}

/// The drift of a fragment program that carries it as a literal.
fn drift(program: &Program) -> Option<f32> {
    (combines(program) && program.parameter("TimeConstant1").is_none()).then_some(())?;
    literal(program, DRIFT).map(f32::from_bits)
}

/// The scroll of a vertex program that writes the billboard's coordinates.
fn scroll(program: &Program) -> Option<f32> {
    let shaped = !program.is_fragment()
        && declares(program, &["cellTileUVs_diffuseUVs", "smokeUVs", "time"]);
    shaped.then_some(())?;
    literal(program, SCROLL).map(f32::from_bits)
}

/// What a `.rcsmaterial` file's programs of the shape author, where they agree; `None` for a
/// file with none, or whose programs differ.
#[must_use]
pub fn billboard_rates(file: &[u8]) -> Option<Billboard> {
    let programs: Vec<Program> = programs(file)
        .into_iter()
        .filter_map(|(_, p)| p.ok())
        .collect();
    let parameters = |p: &Program| combines(p) && p.parameter("TimeConstant1").is_some();
    let scaled = |p: &Program| {
        !p.is_fragment()
            && declares(
                p,
                &[
                    "scanlineSpeed",
                    "scanlineuvscale",
                    "cellTileUVs_diffuseUVs",
                ],
            )
    };
    if programs.iter().any(parameters) {
        return programs.iter().any(scaled).then_some(Billboard::Parameters);
    }
    let one = |all: Vec<f32>| {
        let first = *all.first()?;
        all.iter()
            .all(|v| v.to_bits() == first.to_bits())
            .then_some(first)
    };
    Some(Billboard::Literal(BillboardRates {
        drift: one(programs.iter().filter_map(drift).collect())?,
        layer_scroll: -one(programs.iter().filter_map(scroll).collect())?,
    }))
}

//! The two scroll rates of 2048's holographic billboard, `nr_billboardholographicscanlines`,
//! whose programs are HD's (`docs/formats/2048-material-params.md`, "The holographic
//! billboard runs HD's program").
//!
//! The Vita's USSE operands are only listed in Python (`scripts/vita-usse.py`), so this reads
//! the literal records at the word indices the programs were disassembled to use: word 2 of
//! the vertex programs is the `cellTile` scroll per second, subtracted from `v`; words 6, 7
//! and 8 of the unlit fragment programs are the overlay's threshold `0.5`, its gain `(2, 2)`
//! and the scanline drift per second.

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

/// The drift of a fragment program of the billboard's shape.
fn drift(program: &Program) -> Option<f32> {
    let shaped = program.is_fragment()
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
        && literal(program, GAIN) == Some(GAIN_TWO);
    shaped.then_some(())?;
    literal(program, DRIFT).map(f32::from_bits)
}

/// The scroll of a vertex program that writes the billboard's coordinates.
fn scroll(program: &Program) -> Option<f32> {
    let shaped = !program.is_fragment()
        && declares(program, &["cellTileUVs_diffuseUVs", "smokeUVs", "time"]);
    shaped.then_some(())?;
    literal(program, SCROLL).map(f32::from_bits)
}

/// The rates of a `.rcsmaterial` file whose programs of the shape all agree; `None` for a
/// file with none, or whose programs differ.
#[must_use]
pub fn billboard_rates(file: &[u8]) -> Option<BillboardRates> {
    let mut drifts = Vec::new();
    let mut scrolls = Vec::new();
    for (_, program) in programs(file) {
        let Ok(program) = program else {
            continue;
        };
        drifts.extend(drift(&program));
        scrolls.extend(scroll(&program));
    }
    let one = |all: &[f32]| {
        let first = *all.first()?;
        all.iter()
            .all(|v| v.to_bits() == first.to_bits())
            .then_some(first)
    };
    Some(BillboardRates {
        drift: one(&drifts)?,
        layer_scroll: -one(&scrolls)?,
    })
}

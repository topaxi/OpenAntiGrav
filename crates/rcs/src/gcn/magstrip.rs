//! Omega's magstrip wave: which of the two divisor floors a `.rcsmaterial`'s programs hold.
//!
//! The pixel programs that sample `Emiss_Mask` and `Wave` compute `e / d` with
//! `d = max(1 - m * Colour, k * e, 0.0001)`, `m = mix(e, w, e.a)`, neither picture squared. `k` is
//! `0.75` in most compiles and absent in one circuit's (`docs/formats/2048-material-params.md`,
//! "The magstrip wave").

use super::{Instruction, Operand, Program, Stage};

/// The divisor floor's share of the emissive sample where a compile has it.
const FLOOR: f32 = 0.75;
/// The smallest divisor both compiles hold.
const EPSILON: f32 = 0.000_100_016_594;

fn vgpr(operand: Option<Operand>) -> Option<u8> {
    match operand {
        Some(Operand::Vgpr { first, .. }) => Some(first),
        _ => None,
    }
}

fn holds(i: &Instruction, literal: f32) -> bool {
    i.literal().is_some_and(|bits| bits == literal.to_bits())
}

/// Whether the program's divisor is floored at `0.75 * e`; `None` for a program that is not the
/// dodge.
fn floored(program: &Program) -> Option<bool> {
    if program.stage != Stage::Pixel {
        return None;
    }
    let reflection = program.reflection.as_ref().ok()?;
    let samples = |name: &str| reflection.samplers.iter().any(|s| s.name == name);
    (samples("WaveSampler") && samples("Emiss_MaskSampler")).then_some(())?;
    let code = &program.instructions;
    code.iter().any(|i| holds(i, EPSILON)).then_some(())?;
    Some(code.iter().enumerate().any(|(at, i)| {
        i.name == Some("v_mul_f32")
            && holds(i, FLOOR)
            && vgpr(i.dst[0]).is_some_and(|scaled| {
                code[at + 1..].iter().any(|next| {
                    next.name == Some("v_max3_f32")
                        && next.src.iter().any(|s| vgpr(*s) == Some(scaled))
                })
            })
    }))
}

/// The floor every dodge program of `file` agrees on: `0.75`, or `0.0` where the compile has none.
/// `None` when the file has no such program or its programs disagree.
#[must_use]
pub fn magstrip_floor(file: &[u8]) -> Option<f32> {
    let mut found = None;
    for (_, program) in super::scan(file).iter() {
        let Some(here) = program.as_ref().ok().and_then(floored) else {
            continue;
        };
        if found.is_some_and(|seen| seen != here) {
            return None;
        }
        found = Some(here);
    }
    found.map(|floored| if floored { FLOOR } else { 0.0 })
}

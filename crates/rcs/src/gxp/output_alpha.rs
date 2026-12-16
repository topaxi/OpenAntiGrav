//! Where a Vita material's fragment programs take the output alpha from: the coverage a blended
//! surface is drawn with.
//!
//! The Vita blends on whatever alpha the program leaves in its output register. A lit or unlit
//! permutation computes its colour and then ends with `pck.f16.f16 pa<o>.---w, pa<s>.---w`, the
//! fourth lane of a texel the fragment input records fetched; one permutation per file ends with
//! `mov.f16 pa0.xyzw, pa0.wwww`, the same lane copied to all four. Where that register is the
//! first sampler's texel, the picture's alpha is the surface's coverage
//! (`docs/formats/2048-material-params.md`, "A blended surface covers by its own output alpha").
//!
//! Anything else (a constant, a vertex alpha, a product, a second picture) is not this.

use super::operands::{Bank, doubled, dst_bank, field, src12_bank, texels};
use super::usse::{self, Class};
use super::{Category, Program, programs};

/// `pck`'s format code for `f16`.
const PCK_F16: u32 = 5;
/// `mov`'s type code for `f16`.
const MOV_F16: u32 = 4;
/// The `w` lane alone, as a write mask.
const W_MASK: u32 = 0b1000;
/// The `swz` code of `wwww` in the `vec4` swizzle table.
const WWWW: u32 = 3;

/// The primary register word whose `.w` lane `word` copies into an output alpha, where `word` is
/// `pck.f16.f16 pa<o>.---w, pa<s>.---w`.
fn copied_from(word: u64) -> Option<u32> {
    let bank = src12_bank(field(word, 30, 2), field(word, 49, 1));
    // The fourth destination lane's selector names the source lane it reads.
    (usse::classify(word) == Some(Class::Pck)
        && field(word, 41, 3) == PCK_F16
        && field(word, 38, 3) == PCK_F16
        && field(word, 34, 4) == W_MASK
        && field(word, 19, 2) == 3
        && bank == Bank::Primary)
        .then(|| doubled(bank, field(word, 8, 6)))?
}

/// Whether `word` is `mov.f16 pa0.xyzw, pa0.wwww`, the whole body of the one permutation per file
/// that shows a fetched texel's alpha as its picture (the lightmap's). It draws no surface.
fn shows_alpha(word: u64) -> bool {
    usse::classify(word) == Some(Class::Mov)
        && field(word, 40, 3) == MOV_F16
        && field(word, 46, 2) == 0
        && field(word, 35, 4) == WWWW
        && dst_bank(field(word, 32, 2), field(word, 51, 1)) == Bank::Primary
        && field(word, 18, 6) == 0
}

/// Whether `word` writes the `.w` lane of the `vec4` that starts at primary register `register`.
/// Reads the destination of the classes that write a vector there (`nmad`, `mad2`, `mov`, `pck`).
fn writes_w(word: u64, register: u32) -> bool {
    let Some(class) = usse::classify(word) else {
        return false;
    };
    // `(destination word, whether the mask reaches the fourth lane)`.
    let (bank, num, reaches) = match class {
        Class::Nmad16 | Class::Nmad32 | Class::Mad2 => {
            let ext = if class == Class::Mad2 {
                0
            } else {
                field(word, 51, 1)
            };
            let bank = dst_bank(field(word, 32, 2), ext);
            // The mask bit that reaches the fourth 16-bit lane: `nmad16` masks lanes, `mad2`
            // masks pairs, and a 32-bit write's second lane is the same word.
            let reach = match class {
                Class::Nmad16 => W_MASK,
                Class::Mad2 if field(word, 58, 1) == 1 => 0b0100,
                _ => 0b0010,
            };
            (
                bank,
                doubled(bank, field(word, 22, 6)),
                field(word, 39, 4) & reach != 0,
            )
        }
        Class::Mov => {
            let bank = dst_bank(field(word, 32, 2), field(word, 51, 1));
            (
                bank,
                doubled(bank, field(word, 18, 6)),
                field(word, 24, 4) & 0b0100 != 0,
            )
        }
        Class::Pck => {
            let bank = dst_bank(field(word, 32, 2), field(word, 51, 1));
            (
                bank,
                Some(field(word, 21, 7)),
                field(word, 34, 4) & W_MASK != 0,
            )
        }
        _ => return false,
    };
    bank == Bank::Primary && num == Some(register) && reaches
}

/// The body of a fragment program, `nop` and `phase` words left out.
fn body(b: &[u8], p: &Program) -> Vec<u64> {
    usse::words(b, &p.primary)
        .filter(|&w| !matches!(usse::classify(w), Some(Class::Nop | Class::Phase)))
        .collect()
}

/// Whether one fragment program, `b` its own bytes and `words` its body, leaves the first
/// sampler's texel alpha in its output alpha.
fn outputs_first_alpha(b: &[u8], words: &[u64]) -> bool {
    let Some(texels) = texels(b) else {
        return false;
    };
    let Some((&last, before)) = words.split_last() else {
        return false;
    };
    copied_from(last).is_some_and(|register| {
        texels.iter().any(|t| t.word == register && t.resource == 0)
            && !before.iter().any(|&w| writes_w(w, register))
    })
}

/// The name of the sampler at resource 0 where every fragment program of `data`, a whole
/// `.rcsmaterial`, outputs that texel's alpha. `None` for a file with no such program, one this
/// cannot read, or one whose programs disagree on the name. The permutation that only shows a
/// texel's alpha ([`shows_alpha`]) is not counted.
#[must_use]
pub fn output_alpha_sampler(data: &[u8]) -> Option<String> {
    let mut name: Option<String> = None;
    for (start, program) in programs(data) {
        let program = program.ok()?;
        if !program.is_fragment() {
            continue;
        }
        let own = &data[start..start + program.size];
        let words = body(own, &program);
        if matches!(words[..], [only] if shows_alpha(only)) {
            continue;
        }
        if !outputs_first_alpha(own, &words) {
            return None;
        }
        let sampler = program
            .parameters
            .iter()
            .find(|p| p.category == Category::Sampler && p.resource == 0)?;
        if name.as_deref().is_some_and(|n| n != sampler.name) {
            return None;
        }
        name = Some(sampler.name.clone());
    }
    name
}

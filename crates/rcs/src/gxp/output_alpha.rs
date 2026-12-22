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
//! A program that reads its picture through coordinates it computes (the flipbook's cell) has no
//! prefetched texel: it `smp`s the picture itself and copies that result's fourth lane the same
//! way. [`output_alpha_sampler_dependent`] reads that form, and is a separate reader so that only a
//! caller that measured a family opts into it.
//!
//! Anything else (a constant, a vertex alpha, a product, a second picture) is not this.

use super::operands::{Bank, Word, doubled, dst_bank, field, sample, src12_bank, tables, texels};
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

/// The register whose `.w` lane `word` copies into an output alpha, where `word` is
/// `pck.f16.f16 pa<o>.---w, <s>.---w`.
fn copied_from(word: u64) -> Option<Word> {
    let bank = src12_bank(field(word, 30, 2), field(word, 49, 1));
    // The fourth destination lane's selector names the source lane it reads.
    (usse::classify(word) == Some(Class::Pck)
        && field(word, 41, 3) == PCK_F16
        && field(word, 38, 3) == PCK_F16
        && field(word, 34, 4) == W_MASK
        && field(word, 19, 2) == 3
        && matches!(bank, Bank::Primary | Bank::Temp))
    .then(|| doubled(bank, field(word, 8, 6)).map(|n| Word(bank, n)))?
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

/// `mul.f16 pa0.xyzw, pa0.000w, 1`, the whole body of the permutation that draws a caster into the
/// ship shadow map: black, covering by the first texel's alpha
/// (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`).
const CASTER: u64 = 0x10a5_178a_9012_000f;

/// Whether `word` writes the `.w` lane of the `vec4` that starts at `register`. Reads the
/// destination of the classes that write a vector there (`nmad`, `mad2`, `mov`, `pck`).
fn writes_w(word: u64, register: Word) -> bool {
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
    bank == register.0 && num == Some(register.1) && reaches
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
        register.0 == Bank::Primary
            && texels
                .iter()
                .any(|t| t.word == register.1 && t.resource == 0)
            && !before.iter().any(|&w| writes_w(w, register))
    })
}

/// The resource of the dependent sampler whose `smp` result's alpha one fragment program leaves in
/// its output alpha: the last write to the copied register is that `smp`.
fn dependent_alpha_resource(b: &[u8], words: &[u64]) -> Option<u32> {
    let t = tables(b)?;
    let (&last, before) = words.split_last()?;
    let register = copied_from(last)?;
    for &w in before.iter().rev() {
        if let Some((dst, _, state)) = sample(w)
            && dst == register
        {
            return t
                .samplers
                .iter()
                .find(|&&(_, sa)| t.base + sa == state)
                .map(|&(resource, _)| resource);
        }
        if writes_w(w, register) {
            return None;
        }
    }
    None
}

/// The sampler name every fragment program of `data` agrees on, `resource_of` naming the
/// resource one program outputs the alpha of. `None` for a file with no such program, one this
/// cannot read, or one whose programs disagree on the name. The permutation that only shows a
/// texel's alpha ([`shows_alpha`]) is not counted.
fn agreed_sampler(
    data: &[u8],
    draws_no_surface: impl Fn(u64) -> bool,
    resource_of: impl Fn(&[u8], &[u64]) -> Option<u32>,
) -> Option<String> {
    let mut name: Option<String> = None;
    for (start, program) in programs(data) {
        let program = program.ok()?;
        if !program.is_fragment() {
            continue;
        }
        let own = &data[start..start + program.size];
        let words = body(own, &program);
        if matches!(words[..], [only] if draws_no_surface(only)) {
            continue;
        }
        let resource = resource_of(own, &words)?;
        let sampler = program
            .parameters
            .iter()
            .find(|p| p.category == Category::Sampler && p.resource == resource)?;
        if name.as_deref().is_some_and(|n| n != sampler.name) {
            return None;
        }
        name = Some(sampler.name.clone());
    }
    name
}

/// The name of the sampler at resource 0 where every fragment program of `data`, a whole
/// `.rcsmaterial`, outputs the alpha of that sampler's prefetched texel.
#[must_use]
pub fn output_alpha_sampler(data: &[u8]) -> Option<String> {
    agreed_sampler(data, shows_alpha, |own, words| {
        outputs_first_alpha(own, words).then_some(0)
    })
}

/// [`output_alpha_sampler`] for a file that also holds the ship shadow map's caster permutation,
/// which is not counted. A separate reader so that only a caller that measured a family opts in.
#[must_use]
pub fn output_alpha_sampler_with_caster(data: &[u8]) -> Option<String> {
    agreed_sampler(
        data,
        |word| shows_alpha(word) || word == CASTER,
        |own, words| outputs_first_alpha(own, words).then_some(0),
    )
}

/// The name of the sampler where every fragment program of `data` outputs the alpha of its own
/// `smp` of it.
#[must_use]
pub fn output_alpha_sampler_dependent(data: &[u8]) -> Option<String> {
    agreed_sampler(data, shows_alpha, dependent_alpha_resource)
}

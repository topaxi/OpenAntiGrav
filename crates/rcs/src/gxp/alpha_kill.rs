//! Whether a Vita material's fragment programs discard on the first picture's alpha: the alpha
//! test of a cut-out surface.
//!
//! The Vita has no fixed-function alpha test; a program tests the texel's alpha against a
//! constant and `kill`s. The test is `tst.sub.f16 p1, pa<n>.---w, sa<m>.---x` (the fourth lane of
//! primary register `n`, minus a secondary-attribute word) followed by the predicated `kill`,
//! and `pa<n>` is a texel the fragment input records fetch from the first sampler. That is what
//! makes the picture's alpha, and not its red lane, the surface's coverage
//! (`docs/formats/2048-material-params.md`, "The alpha test reads the diffuse alpha").
//!
//! A program that tests another register (the crowd sprites' and the heat haze's vertex alpha)
//! or none (the `fc06_lambert_alpha` copies that Queens Mall, Metro Park, Square and Subway keep
//! in their own `materials` folders: an alpha-test state word and no `kill` in any program) is
//! not this; the `objectlibrary` copy the rest of the circuits share is.

use super::operands::{Bank, doubled, field, src12_bank, texels};
use super::usse::{self, Class};
use super::{Program, programs};

/// `tst`'s `family` for the vector (f16/f32) operations, and its `fn` for `sub`.
const VECTOR_FAMILY: u32 = 0;
const SUB: u32 = 14;
/// The `tst` channel selector for the `w` lane alone.
const W_ONLY: u32 = 3;
/// How far after the `tst` its `kill` may sit (the compiler puts a `nop` between).
const KILL_WITHIN: usize = 2;

/// Whether one fragment program, `b` its own bytes, tests the first sampler's texel alpha and
/// kills on it.
fn kills(b: &[u8], p: &Program) -> bool {
    let Some(texels) = texels(b) else {
        return false;
    };
    let words: Vec<u64> = usse::words(b, &p.primary).collect();
    words.iter().enumerate().any(|(at, &word)| {
        let bank = src12_bank(field(word, 30, 2), field(word, 49, 1));
        usse::classify(word) == Some(Class::Tst)
            && field(word, 18, 2) == VECTOR_FAMILY
            && field(word, 14, 4) == SUB
            && field(word, 36, 3) == W_ONLY
            && bank == Bank::Primary
            && doubled(bank, field(word, 7, 7)).is_some_and(|register| {
                texels.iter().any(|t| t.word == register && t.resource == 0)
            })
            && words
                .iter()
                .skip(at + 1)
                .take(KILL_WITHIN)
                .any(|&w| usse::classify(w) == Some(Class::Kill))
    })
}

/// Whether any fragment program of `data`, a whole `.rcsmaterial`, discards on the first
/// picture's alpha.
#[must_use]
pub fn kills_on_diffuse_alpha(data: &[u8]) -> bool {
    programs(data).into_iter().any(|(start, program)| {
        program.is_ok_and(|p| p.is_fragment() && kills(&data[start..start + p.size], &p))
    })
}

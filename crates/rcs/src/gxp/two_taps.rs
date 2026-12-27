//! Which samplers a Vita material's fragment programs tap, in code order, the shape gate of the
//! scrolled two-picture families (`docs/formats/rcsmaterial.md`, "The waterfall").

use super::operands::{sample, tables};
use super::{Category, Program, programs, usse};

/// The sampler names one program's `smp`s read, in code order; `None` for a sample whose state
/// register names no dependent sampler.
pub(super) fn tapped(own: &[u8], program: &Program) -> Option<Vec<String>> {
    let t = tables(own)?;
    usse::words(own, &program.primary)
        .filter_map(|w| sample(w).map(|(.., state)| state))
        .map(|state| {
            let resource = t.samplers.iter().find(|&&(_, sa)| t.base + sa == state)?.0;
            program
                .parameters
                .iter()
                .find(|p| p.category == Category::Sampler && p.resource == resource)
                .map(|p| p.name.clone())
        })
        .collect()
}

/// Whether every fragment program of `data` that taps all of `samplers` taps them in that order (a
/// Zone permutation taps its own lookups too), at least one does, and the programs declare every one of `uniforms`.
#[must_use]
pub fn taps_in_order(data: &[u8], samplers: &[&str], uniforms: &[&str]) -> bool {
    let mut declared: Vec<String> = Vec::new();
    let mut matched = 0;
    for (start, program) in programs(data) {
        let Ok(program) = program else {
            return false;
        };
        declared.extend(
            program
                .parameters
                .iter()
                .filter(|p| p.category == Category::Uniform)
                .map(|p| p.name.clone()),
        );
        if !program.is_fragment() {
            continue;
        }
        let Some(own) = data.get(start..start + program.size) else {
            return false;
        };
        let Some(names) = tapped(own, &program) else {
            return false;
        };
        let ours: Vec<&str> = names
            .iter()
            .map(String::as_str)
            .filter(|n| samplers.contains(n))
            .collect();
        if samplers.iter().all(|s| ours.contains(s)) {
            if ours != samplers {
                return false;
            }
            matched += 1;
        }
    }
    matched > 0 && uniforms.iter().all(|u| declared.iter().any(|d| d == u))
}

/// `f16` literals of the curved banners' lit programs (`docs/formats/rcsmaterial.md`, "The curved
/// banners"): the `0.333` of the art's sum, the `2.998` of the grazing mix, and the specular power
/// `300`.
const SUM_THIRD: u32 = 0x3554;
const GRAZING: [u32; 2] = [0x41ff, 0xc1ff];
const POWER_300: u32 = 0x5cb0;

/// Where a lit banner program's specular power comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CellPower {
    /// The program declares no sun specular.
    None,
    /// The material's own `Constant1`.
    Constant1,
    /// A literal in the program.
    Literal(f32),
}

/// The law one file's lit banner programs share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellMix {
    /// The mix weight is `sat(2.998 (1 - N.V))`; otherwise `N.V` itself.
    pub grazing: bool,
    /// The specular power.
    pub power: CellPower,
}

/// The law every lit fragment program of `data` that declares `cells` shares, or `None` when they
/// differ, one is not of the shape, or there is none. These programs fetch their pictures through
/// fragment inputs, not `smp`, so [`taps_in_order`] cannot read them.
#[must_use]
pub fn cell_mix(data: &[u8], cells: &str) -> Option<CellMix> {
    let mut found: Option<CellMix> = None;
    for (_, program) in programs(data) {
        let program = program.ok()?;
        let has_uniform = |name: &str| {
            program
                .parameters
                .iter()
                .any(|p| p.category == Category::Uniform && p.name == name)
        };
        let declares = program
            .parameters
            .iter()
            .any(|p| p.category == Category::Sampler && p.name == cells);
        if !program.is_fragment() || !declares || !has_uniform("liveLighting0direction") {
            continue;
        }
        let has = |want: u32| program.literals.iter().any(|&(_, v)| v == want);
        if !has(SUM_THIRD) {
            return None;
        }
        let power = match (has_uniform("liveLighting0specular"), has(POWER_300)) {
            (false, _) => CellPower::None,
            (true, true) => CellPower::Literal(300.0),
            (true, false) if has_uniform("Constant1") => CellPower::Constant1,
            _ => return None,
        };
        let law = CellMix {
            grazing: GRAZING.iter().all(|&l| has(l)),
            power,
        };
        if found.is_some_and(|f| f != law) {
            return None;
        }
        found = Some(law);
    }
    found
}

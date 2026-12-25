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

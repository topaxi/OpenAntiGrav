//! Whether a material's GCN programs sample two named textures and combine the two taps.
//!
//! The shape gate of Omega's scrolled two-picture families (`docs/formats/rcsmaterial.md`,
//! "The light strips", "The waterfall" and "The second hologram"): a pixel program that samples
//! the two samplers (a Zone variant taps a third lookup too), then one arithmetic instruction with a source from each tap, and the
//! rates declared by the constant buffers of the file's programs.

use super::isa::{Encoding, Operand};
use super::{Program, Stage};

/// What a file's programs must read.
#[derive(Clone, Copy, Debug)]
pub struct TwoTaps<'a> {
    /// The two sampler names, without the `Sampler` suffix a program's resource carries as
    /// `Texture`.
    pub samplers: [&'a str; 2],
    /// The instruction that combines them, `v_mul_f32` or `v_add_f32`.
    pub combine: &'a str,
    /// Constants every file variant must declare between its programs.
    pub constants: &'a [&'a str],
}

/// The register range an `image_sample` writes, with the sampler name it reads.
fn taps<'p>(program: &'p Program, k: usize) -> Option<(std::ops::Range<u8>, &'p str)> {
    let i = &program.instructions[k];
    if i.encoding != Encoding::Mimg || !i.name.is_some_and(|n| n.contains("sample")) {
        return None;
    }
    let (Some(Operand::Vgpr { first, count }), Some(Operand::Sgpr { first: t, .. })) =
        (i.dst[0], i.src[1])
    else {
        return None;
    };
    let slot = program.texture_slot(k, t)?;
    let reflection = program.reflection.as_ref().ok()?;
    let name = reflection
        .resources
        .iter()
        .find(|r| r.size == 0 && r.slot == u32::from(slot))?
        .name
        .trim_end_matches("Texture");
    Some((first..first + count, name))
}

/// Whether the pixel program combines the two samplers' taps as `wanted` says; `None` for a
/// program that does not sample both.
fn combines(program: &Program, wanted: &TwoTaps<'_>) -> Option<bool> {
    if program.stage != Stage::Pixel {
        return None;
    }
    let found: Vec<(std::ops::Range<u8>, &str)> = (0..program.instructions.len())
        .filter_map(|k| taps(program, k))
        .collect();
    let range = |name: &str| {
        found
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(r, _)| r.clone())
    };
    let (a, b) = (range(wanted.samplers[0])?, range(wanted.samplers[1])?);
    let from = |operand: Option<Operand>, r: &std::ops::Range<u8>| matches!(operand, Some(Operand::Vgpr { first, .. }) if r.contains(&first));
    Some(program.instructions.iter().any(|i| {
        i.name == Some(wanted.combine)
            && ((from(i.src[0], &a) && from(i.src[1], &b))
                || (from(i.src[0], &b) && from(i.src[1], &a)))
    }))
}

/// Whether every program of `file` that samples both textures combines them as `wanted` says,
/// with at least one such program, and `wanted`'s constants are declared by the file's programs.
#[must_use]
pub fn two_taps(file: &[u8], wanted: &TwoTaps<'_>) -> bool {
    let scanned = super::scan(file);
    let programs: Vec<&Program> = scanned
        .iter()
        .filter_map(|(_, p)| p.as_ref().ok())
        .collect();
    let shapes: Vec<bool> = programs
        .iter()
        .filter_map(|p| combines(p, wanted))
        .collect();
    let declared = |name: &str| {
        programs.iter().any(|p| {
            p.reflection
                .as_ref()
                .is_ok_and(|r| r.constants.iter().any(|c| c.name == name))
        })
    };
    !shapes.is_empty() && shapes.iter().all(|&s| s) && wanted.constants.iter().all(|c| declared(c))
}

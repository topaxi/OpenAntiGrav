//! Two readings of a material's own microcode that decide how a hull's light
//! is combined, split out of [`super::roles`] for its length.
//!
//! # `VertexColour1` is a factor on the light, on the programs that say so
//!
//! `diffuse_vcol` (HD's ship hull, block `@0x32e0`) ends on
//!
//! ```text
//! @0x0e  MUL H2.xyz, f[TC0], H0      ; VertexColour1 * (ambient + sun * N.L)
//! @0x11  TEX H1.xyz, f[TC3] unit0
//! @0x12  MAD R1.xyz, H1, H2, -fog    ; albedo * that
//! ```
//!
//! and its `SVC1` twin (`@0x7c90`) puts the SPU light *inside* the same
//! multiply (`H2 = f[TC0] * (f[TC1] + ambient + sun * N.L)`). The track's
//! `colorSet1` is the opposite shape - `ADD`ed into the light sum - and is what
//! `mesh.wesl` models as a baked light. [`colour_factor`] separates the two off
//! the program: the vertex block routes `VertexColour1` into `o[TCn]` and the
//! fragment block only ever `MOV`s or `MUL`s `f[TCn]`.
//!
//! # No half-vector power, no specular
//!
//! A program with no `LG2` that reads a dot product has no `pow(N.H, e)`: its other
//! `LG2`s raise a texture sample (the lightmap curve) to a power. Such a material
//! draws no specular at all ([`crate::mesh::NO_SPECULAR`] as its exponent), whether
//! it is a hull or a track surface (`Program::has_dot_power`). The shared stand-in
//! exponent stays for a program whose chain is present and whose literal the
//! decoder could not read, and for a material whose blocks do not resolve.

use oag_rcs::rcsmaterial::{self, fragment::Program, vertex};

use crate::mesh::rcs::Report;

/// `~crc32("VertexColour1")`.
const VERTEX_COLOUR_1: u32 = 0x7493_d450;

/// Whether this material's program takes `VertexColour1` as a factor on its
/// light - see the module doc. `false` for any material whose blocks do not
/// resolve, which is the direction that leaves the additive reading alone.
pub(super) fn colour_factor(
    variant: Option<rcsmaterial::Variant>,
    blob: Option<&[u8]>,
    program: Option<&Program>,
) -> bool {
    let (Some(variant), Some(blob), Some(program)) = (variant, blob, program) else {
        return false;
    };
    let Some(vertex) = vertex::Program::of(blob, variant.vertex) else {
        return false;
    };
    let fed = vertex.texcoords_fed_by(VERTEX_COLOUR_1);
    !fed.is_empty() && fed.iter().all(|&n| program.input_is_only_a_factor(n))
}

/// The parameters read as an exponent where they patch the exponent's own `MUL`.
const EXPONENT_PARAMETERS: [u32; 3] = [
    rcsmaterial::SPECULAR_POWER,
    rcsmaterial::SPEC_EXPONENT,
    rcsmaterial::CARBON_EXPONENT,
];

/// The exponent this material's specular term is drawn with: its own chain's
/// literal, [`crate::mesh::NO_SPECULAR`] for a program with no `LG2` reading a dot
/// product, else the shared stand-in.
pub(super) fn specular_exponent(
    program: Option<&Program>,
    material: &oag_rcs::rcsmodel::Material,
    report: &mut Report,
) -> f32 {
    // **A resolved `0.0` is the engine's own patch, not a shininess.** `pow(x, 0) = 1` is
    // not a plausible authored exponent, and the code slot of that chain's `MUL` is one
    // the engine overwrites at draw time with a parameter of the material instance
    // (`Program::specular_exponent_parameter` names it): `SpecularPower` on most
    // materials, `SPEC_EXPONENT` (`0x4232e459`) on a hull's
    // `diffuse_with_specular_from_alpha_*` (300 on Harimau, 160 on `feisar_c1`'s paint, read
    // off the live program's patch table on Sebenco Climb and Anulpha Pass), and
    // `CARBON_EXPONENT` on `carbonfibre`. Asking for `SpecularPower` alone left
    // every hull on the shared 32 and its highlights a broad white wash. A `0.0` whose
    // slot nothing patches, or a material with no authored value for it, still falls
    // back to `DEFAULT_SPECULAR_EXPONENT`; every other resolved value is wired as read.
    let resolved = program.and_then(|program| {
        if let Some(value) = super::super::spec_mult::exponent(material)
            && program.has_dot_power()
        {
            return Some(value);
        }
        let value = program.specular_exponent()?;
        if value != 0.0 {
            return Some(value);
        }
        let hash = program
            .specular_exponent_parameter()
            .filter(|hash| EXPONENT_PARAMETERS.contains(hash))?;
        material
            .parameters
            .iter()
            .find(|p| p.hash == hash)
            .map(|p| p.value[0])
            .filter(|value| *value != 0.0)
    });
    if let Some(value) = resolved {
        return value;
    }
    if program.is_some_and(|p| !p.has_dot_power()) {
        return crate::mesh::NO_SPECULAR;
    }
    report.specular_exponent_unresolved += 1;
    crate::mesh::DEFAULT_SPECULAR_EXPONENT
}

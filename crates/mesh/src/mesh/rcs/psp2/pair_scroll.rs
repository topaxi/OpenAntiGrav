//! The 2048 families whose vertex program moves one coordinate pair of a two-picture material:
//! which picture lies where, the rate and axis, and what weighs the moving picture
//! (`docs/formats/2048-material-params.md`, "The second-pair clocks", confidence 85).
//!
//! The lit picture stays on the first binding and the other rides the third, read at the second
//! coordinate set. The table is read off Vita programs; on a PS4 model only the entries
//! [`read_on_ps4`] names and those `super::two_taps` admits from the GCN programs are taken.

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::material::Material;

use crate::mesh::material::{AddKind, GlowWeight, Surface};

/// A rate per second along one axis.
#[derive(Clone, Copy)]
enum Rate {
    /// The axis does not move.
    Still,
    /// A literal of the vertex program.
    Literal(f32),
    /// An authored uniform.
    Of(&'static str),
}

/// What the fragment program does with the moving picture.
#[derive(Clone, Copy)]
enum Combine {
    /// `lit + D.a * E^2`, `E` moving.
    Glow(GlowWeight),
    /// `D^2 * E^2`, unlit, `E` moving.
    Multiply,
}

/// The moving pair's fixed offset, `rate * clock` of two authored uniforms.
struct Phase {
    rate: &'static str,
    clock: &'static str,
}

struct Family {
    stems: &'static [&'static str],
    /// The sampler on the first binding.
    base: &'static str,
    /// The sampler on the third binding, the one the clock moves.
    moving: &'static str,
    /// Whether the moving picture takes the attribute's first pair and the base the second.
    swapped: bool,
    u: Rate,
    v: Rate,
    /// An offset of the moving pair's `v` that does not move.
    phase: Option<Phase>,
    /// The uniform that tints the moving picture, outside its square.
    tint: Option<&'static str>,
    combine: Combine,
}

const FAMILIES: &[Family] = &[
    Family {
        stems: &[
            "cf_laserrail_cap",
            "cf_blimplights_anim",
            "jd_landinglights",
        ],
        base: "Texture1",
        moving: "Texture2",
        swapped: false,
        u: Rate::Still,
        v: Rate::Literal(1.0),
        phase: None,
        tint: None,
        combine: Combine::Glow(GlowWeight::DiffuseAlpha),
    },
    Family {
        stems: &["cf_offset_animated_lights"],
        base: "Texture1",
        moving: "Texture2",
        swapped: false,
        u: Rate::Still,
        v: Rate::Of("loops_per_sec"),
        phase: None,
        tint: None,
        combine: Combine::Glow(GlowWeight::DiffuseAlpha),
    },
    Family {
        stems: &["mr_2nduvanimdiffuseemissive"],
        base: "DiffuseTexture",
        moving: "EmissiveTexture",
        swapped: false,
        u: Rate::Of("U_offest_per_second1"),
        v: Rate::Still,
        phase: None,
        tint: None,
        combine: Combine::Glow(GlowWeight::BothAlphas),
    },
    Family {
        stems: &["animlights"],
        base: "Texture1",
        moving: "TextureGradient",
        swapped: false,
        u: Rate::Of("Speed"),
        v: Rate::Still,
        phase: None,
        tint: None,
        combine: Combine::Multiply,
    },
    // `emissivetx` on the second pair, `GlowTint` outside its square. Its clock is `time1`, a
    // name the engine writes nothing to, so the authored value stands
    // (`docs/formats/2048-material-params.md`, "The offset light blocks").
    Family {
        stems: &["2uv_offset_lights"],
        base: "DiffuseTexture",
        moving: "emissivetx",
        swapped: false,
        u: Rate::Still,
        v: Rate::Still,
        phase: Some(Phase {
            rate: "loops_per_sec1",
            clock: "time1",
        }),
        tint: Some("GlowTint"),
        combine: Combine::Glow(GlowWeight::DiffuseAlpha),
    },
    // `Texture1` moves on the first pair, `VertexColour1` tints it, and the lit surface is
    // `Texture2` on the second.
    Family {
        stems: &["cf_chenghou_sign_2uv", "sign_emissive_glow2uv"],
        base: "Texture2",
        moving: "Texture1",
        swapped: true,
        u: Rate::Still,
        v: Rate::Literal(0.2),
        phase: None,
        tint: None,
        combine: Combine::Glow(GlowWeight::VertexColour),
    },
];

/// One material's reading.
pub(super) struct Reading<'a> {
    pub base: &'a str,
    pub moving: &'a str,
    pub swapped: bool,
    pub surface: Surface,
    /// Whether the program writes the base picture's alpha out as the surface's own.
    pub alpha_out: bool,
    pub weight: Option<GlowWeight>,
    /// Added to the second coordinate set's `v`.
    pub phase: f32,
}

/// Whether Omega's own program takes the family's row: `sign_emissive_glow2uv`'s is
/// `Texture1 * VertexColour1` scrolled by `time * 0.2` beside the lit `Texture2`
/// (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`, "The two-pair sign").
pub(super) fn read_on_ps4(material: &Material) -> bool {
    material
        .name
        .rsplit(['/', '\\'])
        .next()
        .is_some_and(|file| file.eq_ignore_ascii_case("sign_emissive_glow2uv.rcsmaterial"))
}

/// The reading `material` takes, or `None` for a family not in the table, a sampler or uniform
/// the material does not author, or a rate of zero.
pub(super) fn of(material: &Material) -> Option<Reading<'_>> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    let stem = stem.trim_suffix(".rcsmaterial");
    let family = FAMILIES
        .iter()
        .find(|f| f.stems.iter().any(|s| stem.eq_ignore_ascii_case(s)))?;
    let sampler = |name| material.sampler(name_hash(name)).filter(|p| !p.is_empty());
    let axis = |rate: Rate| match rate {
        Rate::Still => Some(0.0),
        Rate::Literal(r) => Some(r),
        Rate::Of(name) => material.param(name_hash(name))?.first().copied(),
    };
    let rate = [axis(family.u)?, axis(family.v)?];
    let phase = match family.phase {
        Some(Phase { rate, clock }) => {
            material.param(name_hash(rate))?.first()? * material.param(name_hash(clock))?.first()?
        }
        None => 0.0,
    };
    let tint = match family.tint {
        Some(name) => {
            let t = material.param(name_hash(name)).filter(|v| v.len() >= 3)?;
            [t[0], t[1], t[2]]
        }
        None => [1.0; 3],
    };
    if !rate.iter().all(|r| r.is_finite())
        || !phase.is_finite()
        || (rate == [0.0, 0.0] && family.phase.is_none())
    {
        return None;
    }
    let (surface, alpha_out, weight) = match family.combine {
        Combine::Glow(weight) => (
            Surface::CapScroll { rate, weight, tint },
            false,
            Some(weight),
        ),
        Combine::Multiply => (
            Surface::EmissiveAdd {
                kind: AddKind::GradientCell,
                tint: [1.0; 3],
                scroll: rate[0],
            },
            true,
            None,
        ),
    };
    Some(Reading {
        base: sampler(family.base)?,
        moving: sampler(family.moving)?,
        swapped: family.swapped,
        surface,
        alpha_out,
        weight,
        phase,
    })
}

#[cfg(test)]
mod tests;

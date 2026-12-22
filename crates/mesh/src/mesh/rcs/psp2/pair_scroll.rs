//! The 2048 families whose vertex program moves one coordinate pair of a two-picture material:
//! which picture lies where, the rate and axis, and what weighs the moving picture
//! (`docs/formats/2048-material-params.md`, "The second-pair clocks", confidence 85).
//!
//! The lit picture stays on the first binding and the other rides the third, read at the second
//! coordinate set. Vita only: Omega ships the same names as GCN programs this reader does not list.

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
        combine: Combine::Glow(GlowWeight::DiffuseAlpha),
    },
    Family {
        stems: &["cf_offset_animated_lights"],
        base: "Texture1",
        moving: "Texture2",
        swapped: false,
        u: Rate::Still,
        v: Rate::Of("loops_per_sec"),
        combine: Combine::Glow(GlowWeight::DiffuseAlpha),
    },
    Family {
        stems: &["mr_2nduvanimdiffuseemissive"],
        base: "DiffuseTexture",
        moving: "EmissiveTexture",
        swapped: false,
        u: Rate::Of("U_offest_per_second1"),
        v: Rate::Still,
        combine: Combine::Glow(GlowWeight::BothAlphas),
    },
    Family {
        stems: &["animlights"],
        base: "Texture1",
        moving: "TextureGradient",
        swapped: false,
        u: Rate::Of("Speed"),
        v: Rate::Still,
        combine: Combine::Multiply,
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
    if !rate.iter().all(|r| r.is_finite()) || rate == [0.0, 0.0] {
        return None;
    }
    let (surface, alpha_out, weight) = match family.combine {
        Combine::Glow(weight) => (Surface::CapScroll { rate, weight }, false, Some(weight)),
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
    })
}

#[cfg(test)]
mod tests;

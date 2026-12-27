//! 2048's curved banners: `nr_greyscale2colour`, the team art greyed and patterned by a cell
//! picture. Each circuit ships its own compiled copy and they differ, so the law is read from the
//! file (`docs/formats/rcsmaterial.md`, "The curved banners").
//!
//! ```text
//! w    = N.V                     (Sol 2)
//! w    = sat(2.998 (1 - N.V))    (Metropia, Tech De Ra)
//! a    = mix(art^2, cells^2 * (r^2 + g^2 + b^2) * 0.333, w)
//! out  = fog((ambient + sun * sat(N.sun)) * a + spec)
//! spec = sun_specular * sat(R.L)^p * (1 - cells^2): p = Constant1 (Sol 2), 300 (Tech De Ra),
//!        no spec (Metropia)
//! ```
//!
//! The art is at `cellUV_diffuseUV.zw`, the cells at `.xy`. Vita only: Omega's program is
//! another binary.

use oag_rcs::gxp;
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{Model, material::Material};

use super::pair_scroll::Reading;
use crate::mesh::material::{Surface, VitaCells};
use crate::mesh::rcs::Textures;

const FAMILY: &str = "nr_greyscale2colour";
/// The samplers in the order the programs tap them.
const TAPS: [&str; 2] = ["DiffuseTexture", "CellTexture"];

/// The reading material `index` of a Vita model takes, or `None` for another family, a program of
/// another shape, a missing sampler or a submesh without both coordinate pairs.
pub(super) fn of<'m>(
    decoded: &Model,
    index: usize,
    material: &'m Material,
    textures: Textures<'_>,
) -> Option<Reading<'m>> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    if !stem
        .trim_suffix(".rcsmaterial")
        .eq_ignore_ascii_case(FAMILY)
    {
        return None;
    }
    let paired = decoded
        .submeshes
        .iter()
        .filter(|s| s.material == Some(index))
        .all(|s| !s.positions.is_empty() && s.packed_texcoords.len() == s.positions.len());
    let file = textures(&material.name)?;
    if !paired {
        return None;
    }
    let law = gxp::cell_mix(&file, TAPS[1])?;
    let power = match law.power {
        gxp::CellPower::None => 0.0,
        gxp::CellPower::Literal(p) => p,
        gxp::CellPower::Constant1 => *material.param(name_hash("Constant1"))?.first()?,
    };
    let sampler = |name: &str| material.sampler(name_hash(name)).filter(|p| !p.is_empty());
    Some(Reading {
        base: sampler(TAPS[0])?,
        moving: sampler(TAPS[1])?,
        swapped: true,
        surface: Surface::GreyscaleColour {
            vita: Some(VitaCells {
                grazing: law.grazing,
                power,
            }),
        },
        alpha_out: false,
        weight: None,
        phase: 0.0,
    })
}

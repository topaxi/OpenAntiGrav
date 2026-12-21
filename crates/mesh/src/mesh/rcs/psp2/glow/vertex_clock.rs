//! The 2048 families whose **vertex** programs add `time` to a diffuse coordinate, and nothing
//! else: the rate per axis each one's listing gives, as `uv + time * rate`
//! (`docs/formats/2048-material-params.md`, "The vertex clocks", confidence 85).
//!
//! A rate is either a literal of the program or a uniform the material authors, so the table
//! names the term and the value is the file's own. Only where the file's programs can be listed
//! and a vertex program declares `time`: Omega's GCN files are not listed, so none switch on.

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::material::Material;

use crate::mesh::rcs::Textures;

/// One axis's rate per second, as the program computes it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rate {
    /// The axis does not move.
    Still,
    /// A literal of the program.
    One,
    /// An authored uniform.
    Of(&'static str),
}

/// One family: the file stems that share the law and the axes' rates.
struct Law {
    stems: &'static [&'static str],
    u: Rate,
    v: Rate,
}

const LAWS: &[Law] = &[
    Law {
        stems: &[
            "fc01_effects_vscroll_emissive_alpha",
            "fc01_effects_vscroll_emissive_alpha_glow",
        ],
        u: Rate::Still,
        v: Rate::One,
    },
    Law {
        stems: &["fc02_effects_vscroll_colour_emissive_alpha"],
        u: Rate::Still,
        v: Rate::Of("TimeScaler"),
    },
    Law {
        stems: &["mr_uvanim_em_alpha"],
        u: Rate::Of("U_offest_per_second"),
        v: Rate::Of("V_offest_per_second"),
    },
];

/// The scroll `material`'s vertex programs apply, in texture units per second.
pub(super) fn rate(material: &Material, textures: Textures<'_>) -> Option<[f32; 2]> {
    let rate = authored_rate(material)?;
    let blob = textures(&material.name)?;
    oag_rcs::gxp::programs(&blob)
        .into_iter()
        .filter_map(|(_, p)| p.ok())
        .any(|p| !p.is_fragment() && p.parameter("time").is_some())
        .then_some(rate)
}

/// The table's rate for `material`, with its uniforms read. `None` for a family not in the
/// table, a uniform the material does not author, a rate of zero, or a `v` scale other than one
/// (`fc02`'s program multiplies `v` by `Emissive_UV_Scale`, which a scroll track does not carry).
fn authored_rate(material: &Material) -> Option<[f32; 2]> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    let stem = stem.trim_suffix(".rcsmaterial");
    let law = LAWS
        .iter()
        .find(|l| l.stems.iter().any(|s| stem.eq_ignore_ascii_case(s)))?;
    let scalar = |name: &str| material.param(name_hash(name))?.first().copied();
    if scalar("Emissive_UV_Scale").is_some_and(|s| s != 1.0) {
        return None;
    }
    let axis = |rate: Rate| match rate {
        Rate::Still => Some(0.0),
        Rate::One => Some(1.0),
        Rate::Of(name) => scalar(name),
    };
    let out = [axis(law.u)?, axis(law.v)?];
    (out.iter().all(|r| r.is_finite()) && out != [0.0, 0.0]).then_some(out)
}

#[cfg(test)]
mod tests;

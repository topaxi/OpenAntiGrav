//! The 2048 families whose **vertex** programs add `time` to a diffuse coordinate, and nothing
//! else: the rate per axis each one's listing gives, as `uv + time * rate`
//! (`docs/formats/2048-material-params.md`, "The vertex clocks", confidence 85).
//!
//! A program that scales `v` before adding the clock (`Emissive_UV_Scale`) takes a
//! [`AnimTrack::ScaledScroll`].
//!
//! A rate is either a literal of the program or a uniform the material authors, so the table
//! names the term and the value is the file's own. Only where the file's programs can be listed
//! and a vertex program declares `time`: Omega's GCN files are not listed, so none switch on.

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::material::Material;

use crate::mesh::AnimTrack;
use crate::mesh::rcs::Textures;

/// One axis's rate per second, as the program computes it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rate {
    /// The axis does not move.
    Still,
    /// A literal of the program.
    One,
    /// The sign programs' literal, `0.2`.
    Fifth,
    /// An authored uniform.
    Of(&'static str),
    /// An authored uniform, negated.
    Against(&'static str),
}

/// One family: the file stems that share the law, the axes' rates, and whether the program
/// multiplies `v` by `Emissive_UV_Scale`.
struct Law {
    stems: &'static [&'static str],
    u: Rate,
    v: Rate,
    scaled: bool,
}

const U_OFFSET: &str = "U_offest_per_second";
const V_OFFSET: &str = "V_offest_per_second";

const fn law(stems: &'static [&'static str], u: Rate, v: Rate) -> Law {
    Law {
        stems,
        u,
        v,
        scaled: false,
    }
}

const LAWS: &[Law] = &[
    law(
        &[
            "fc01_effects_vscroll_emissive_alpha",
            "fc01_effects_vscroll_emissive_alpha_glow",
            "cf_startbeam_glow",
        ],
        Rate::Still,
        Rate::One,
    ),
    law(&["fc01_emissive_simple_uscroll"], Rate::One, Rate::Still),
    law(&["cf_chenghou_sign"], Rate::Still, Rate::Fifth),
    law(
        &[
            "mr_uvanim_em_alpha",
            "mr_uvanim_em_glow",
            "jd_uvanim_emissivealphamultiply",
        ],
        Rate::Of(U_OFFSET),
        Rate::Of(V_OFFSET),
    ),
    law(
        &["mr_uvanimdiffusealphaemissive", "mr_waterfall"],
        Rate::Of("Diffuse_U_offest_per_second"),
        Rate::Of("Diffuse_V_offest_per_second"),
    ),
    law(
        &[
            "animating_traffic_cheaper",
            "outerstripeseffect",
            "scanlinetext",
            "aimi_text",
        ],
        Rate::Of("Time_Mult"),
        Rate::Still,
    ),
    law(&["dc_hologramsigns"], Rate::Of("TymeConstant"), Rate::Still),
    law(
        &["dc_hologramstars"],
        Rate::Still,
        Rate::Against("TymeConstant"),
    ),
    law(
        &["fc02_effects_vscroll_emissive_alpha_vertexcol"],
        Rate::Still,
        Rate::Of("Speed"),
    ),
    Law {
        stems: &["fc02_effects_vscroll_colour_emissive_alpha"],
        u: Rate::Still,
        v: Rate::Of("TimeScaler"),
        scaled: true,
    },
    Law {
        stems: &["fc02_effects_uscroll_vscroll_colour_emissive_alpha"],
        u: Rate::Of("TimeScaler"),
        v: Rate::Of("TimeScaler"),
        scaled: true,
    },
];

/// The scroll `material`'s vertex programs apply.
pub(super) fn track(material: &Material, textures: Textures<'_>) -> Option<AnimTrack> {
    let (rate, v_scale) = authored_rate(material)?;
    let blob = textures(&material.name)?;
    oag_rcs::gxp::programs(&blob)
        .into_iter()
        .filter_map(|(_, p)| p.ok())
        .any(|p| !p.is_fragment() && p.parameter("time").is_some())
        .then_some(if v_scale == 1.0 {
            AnimTrack::Scroll(rate)
        } else {
            AnimTrack::ScaledScroll { v_scale, rate }
        })
}

/// The table's rate per second and `v` scale for `material`, with its uniforms read. `None`
/// for a family not in the table, a uniform the material does not author, or a rate of zero.
fn authored_rate(material: &Material) -> Option<([f32; 2], f32)> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    let stem = stem.trim_suffix(".rcsmaterial");
    let law = LAWS
        .iter()
        .find(|l| l.stems.iter().any(|s| stem.eq_ignore_ascii_case(s)))?;
    let scalar = |name: &str| material.param(name_hash(name))?.first().copied();
    let v_scale = match scalar("Emissive_UV_Scale") {
        Some(s) if law.scaled => s,
        _ => 1.0,
    };
    let axis = |rate: Rate| match rate {
        Rate::Still => Some(0.0),
        Rate::One => Some(1.0),
        Rate::Fifth => Some(0.2),
        Rate::Of(name) => scalar(name),
        Rate::Against(name) => scalar(name).map(|v| -v),
    };
    let out = [axis(law.u)?, axis(law.v)?];
    (out.iter().all(|r| r.is_finite()) && v_scale.is_finite() && out != [0.0, 0.0])
        .then_some((out, v_scale))
}

#[cfg(test)]
mod tests;

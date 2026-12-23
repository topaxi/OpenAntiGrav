//! The 2048 lineage's scrolled two-picture materials whose own programs read HD's laws: Omega's
//! `animlights`, `dc_hologramwithstatic2` and `cf_waterfall`, and 2048's DLC `cf_waterfall` (`docs/formats/rcsmaterial.md`, "The light
//! strips", "The second hologram" and "The waterfall").
//!
//! ```text
//! animlights              D(uv1) * G(uv2.x + Speed t, uv2.y)          alpha D.a
//! dc_hologramwithstatic2  D(u + Speed t, v) + G(u, v + Speed2 t)
//! cf_waterfall            F(u, v + t)                  alpha F.a * S.a(u, v + R t)
//! ```
//!
//! None has a `/2`; Omega squares no tap and 2048 squares the colour one, its own decode. The
//! rates are the material's own parameters, except the waterfall's foam, whose literal `1` the
//! program adds as `time + v`. A material is admitted only where its file's programs have that
//! shape.

use oag_rcs::gcn::{self, TwoTaps};
use oag_rcs::gxp;
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::material::Material;

use super::pair_scroll::{self, Reading};
use crate::mesh::material::Surface;
use crate::mesh::rcs::Textures;

/// The reading a `material` takes on a PS4 model (`ps4`) or a Vita one, or `None` for another family, a program of another shape,
/// or a picture or rate the material does not author.
pub(super) fn of<'m>(
    material: &'m Material,
    ps4: bool,
    textures: Textures<'_>,
) -> Option<Reading<'m>> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    let stem = stem.trim_suffix(".rcsmaterial").to_ascii_lowercase();
    let wanted = match stem.as_str() {
        "animlights" => TwoTaps {
            samplers: ["Texture1", "TextureGradient"],
            combine: "v_mul_f32",
            constants: &["time", "Speed"],
        },
        "dc_hologramwithstatic2" => TwoTaps {
            samplers: ["Texture1", "TextureGradient"],
            combine: "v_add_f32",
            constants: &["time", "Speed", "Speed2"],
        },
        "cf_waterfall" => TwoTaps {
            samplers: ["Texture1diffuse1", "Texture1diffuse"],
            combine: "v_mul_f32",
            constants: &["time", "V_offest_per_second"],
        },
        _ => return None,
    };
    // 2048's strips are `pair_scroll`'s own, and it ships no second hologram.
    if !ps4 && stem != "cf_waterfall" {
        return None;
    }
    let file = textures(&material.name)?;
    let shaped = if ps4 {
        gcn::two_taps(&file, &wanted)
    } else {
        gxp::taps_in_order(&file, wanted.samplers, wanted.constants)
    };
    if !shaped {
        return None;
    }
    if stem == "animlights" {
        return pair_scroll::of(material);
    }
    let sampler = |name: &str| material.sampler(name_hash(name)).filter(|p| !p.is_empty());
    let rate = |name: &str| {
        let r = material.param(name_hash(name))?.first().copied()?;
        (r.is_finite() && r != 0.0).then_some(r)
    };
    let (base, moving) = (sampler(wanted.samplers[0])?, sampler(wanted.samplers[1])?);
    let (surface, alpha_out) = if stem == "cf_waterfall" {
        (
            Surface::TwoScroll {
                first: [0.0, 1.0],
                second: [0.0, rate("V_offest_per_second")?],
                sum: false,
            },
            true,
        )
    } else {
        (
            Surface::TwoScroll {
                first: [rate("Speed")?, 0.0],
                second: [0.0, rate("Speed2")?],
                sum: true,
            },
            false,
        )
    };
    Some(Reading {
        base,
        moving,
        swapped: false,
        surface,
        alpha_out,
        weight: None,
        phase: 0.0,
    })
}

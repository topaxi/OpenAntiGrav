//! 2048's and Omega's tunnel glass: a surface that reads the refraction target.
//!
//! `mt_tunnelrefraction` declares the engine-bound sampler `screenSpaceRefractionTex`
//! (`0x88a0df95`) and the record names no texture for it, exactly as HD's does
//! (`mesh::rcs::refraction`). Its Vita fragment program (both cached permutations, SHA-256 of
//! the GXP container under Vita3K's SPIR-V cache, walked symbolically; the formulas are
//! written by hand) ends on
//!
//! ```text
//! out = mix(fogColour, W * 2.0039 * D.a * G^2 + spec + lit * D^2, fog visibility)
//! ```
//!
//! where `W` is the record's `0x78575769` (`[0.2, 0.6, 0.6]`, HD's value), `D` the diffuse
//! picture, `G` the target texel and `lit` the lighting every material of the family shares.
//! HD's program is `fog(C + grab * W)` with `W = D.a * weight`: the same law, plus the doubled
//! factor (the Vita's `2.0039`, half-float `0x4002`; HD's is `1.0`) and the square of the target's
//! linear texel, which `refraction.wesl` takes on 2048's scene alone. The entry is HD's with
//! [`PICTURE_SCALE`]. The sample point is HD's law too, the surface pushed one unit and projected
//! through the target's matrix, but along the normal `mt_tunnelrefraction`'s A/G map bends, which
//! its light takes as well ([`Plan::normal_sampler`]). Evidence:
//! `docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`.
//!
//! **Omega:** the `mt_tunnelrefraction` record is 2048's exactly, and its GCN program is
//! `2 * W * D.a * G + lit * D + spec`, with no square
//! (`docs/ghidra/functions/ps4-omega-eu/refraction-pass.md`). Omega's `cl_tunnelrefraction` has no
//! 2048 counterpart and takes HD's picture-less law (lit term tinted by `DiffuseColour`, the grab
//! doubled).

use oag_rcs::rcsmodel::psp2::material::Material;

use super::Report;
use crate::mesh::material::{Material as Described, Surface};
#[cfg(test)]
use crate::mesh::rcs::refraction::SCREEN_GRAB;
use crate::mesh::rcs::refraction::{DIFFUSE, DIFFUSE_COLOUR, WEIGHT, layer, table_index};
use crate::mesh::slots;

/// `Constant1`, the colour `rt_icetunnel`'s program multiplies its grab by.
const CONSTANT1: u32 = 0x7611_a2d8;
/// `Refraction`, how far along the normal `rt_icetunnel`'s program pushes its sample point.
const REFRACTION: u32 = 0x2c1d_4018;

/// The sampler the `mt_` program reads its tangent-space normal from: `x` in alpha, `y` in
/// green, `z` rebuilt.
const NORMAL_AND_SPECULAR: &str = "NormalAndSpecular";

/// The factor the Vita program multiplies a picture-weighted grab by.
pub const PICTURE_SCALE: f32 = 2.003_906_3;

/// Per material, the glow-table index and the look that make its submeshes the glass.
#[derive(Default)]
pub(super) struct Plan {
    roles: Vec<u32>,
    /// Per material, the glass's own surface, which its submeshes' look takes (`Model::looks`).
    surfaces: Vec<Option<Surface>>,
    /// Per material, whether it is `rt_icetunnel`, whose weight `a` rides each vertex's
    /// `colour.a` (the baked colour's red).
    ice: Vec<bool>,
    /// Per material, whether its grab is weighted by the diffuse picture's alpha (`D.a`).
    picture_alpha: Vec<bool>,
    /// Per material, the hash of the normal map that bends its sample point, `None` for glass
    /// whose program bends nothing or has not been read.
    normal: Vec<Option<u32>>,
}

impl Plan {
    /// Whether the material is `rt_icetunnel` and bound: its vertices carry `a` in `colour.a`.
    pub fn is_ice(&self, material: Option<usize>) -> bool {
        material
            .and_then(|m| self.ice.get(m))
            .copied()
            .unwrap_or(false)
    }

    /// Whether the material is bound glass whose grab the diffuse picture's alpha weights: its
    /// submeshes need the picture's alpha as their own ([`slots::DEFAULT`]), which a Vita
    /// submesh does not carry unless asked (`vita_slots::vita_alpha_lane_slots`).
    pub fn reads_picture_alpha(&self, material: Option<usize>) -> bool {
        material
            .and_then(|m| self.picture_alpha.get(m))
            .copied()
            .unwrap_or(false)
    }

    /// The sampler of the normal map a bound glass material's program bends its sample point
    /// and its light by, `None` for any other material.
    pub fn normal_sampler(&self, material: Option<usize>) -> Option<u32> {
        material.and_then(|m| self.normal.get(m).copied().flatten())
    }

    /// The vertex bits for one material, `0` for any other.
    pub fn role(&self, material: Option<usize>) -> u32 {
        material
            .and_then(|m| self.roles.get(m))
            .copied()
            .unwrap_or(0)
    }

    /// The surface a submesh's look takes: the glass's own for a bound glass material, plain
    /// lit for any other.
    pub fn surface(&self, material: Option<usize>) -> Surface {
        material
            .and_then(|m| self.surfaces.get(m).copied().flatten())
            .unwrap_or(Surface::Lit)
    }
}

/// Whether the material is one of the family: a record that carries the grab's weight and
/// whose file stem is `mt_` or `cl_tunnelrefraction`.
fn is_glass(material: &Material) -> bool {
    let stem = file_stem(material);
    stem.eq_ignore_ascii_case("mt_tunnelrefraction")
        || stem.eq_ignore_ascii_case("cl_tunnelrefraction")
}

/// The material's file stem: its `.rcsmaterial` name without directory or extension.
pub(super) fn file_stem(material: &Material) -> &str {
    let stem = material
        .name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&material.name);
    stem.trim_suffix(".rcsmaterial")
}

/// Whether the material is Omega's `rt_icetunnel` (Sebenco Climb's ice tunnel). Its GCN pixel
/// program reads `screenSpaceRefractionTex`; see [`ice_glass`].
fn is_ice(material: &Material) -> bool {
    file_stem(material).eq_ignore_ascii_case("rt_icetunnel")
}

/// The glass's own glow-table entry: `2 * Constant1 * a * grab` (see [`ice_glass`]).
fn ice_layer(constant1: [f32; 3], refraction: f32) -> Described {
    Described::of(Surface::IceGlass {
        constant1,
        refraction,
    })
}

/// Whether the material is glass whose program samples no diffuse picture
/// (`cl_tunnelrefraction`: its one sampler is a specular map). HD's picture-less program takes
/// the lit term untextured, tinted by `DiffuseColour`, so the builder binds no picture for it.
pub(super) fn is_pictureless(material: &Material) -> bool {
    is_glass(material) && material.sampler(DIFFUSE).is_none_or(str::is_empty)
}

/// Takes the glass back to the generic reading: its looks become plain lit and its vertices lose
/// the table index. A circuit without a target (Zone mode, where nothing is left out of the main
/// view) has nothing for the glass to sample.
pub fn clear(model: &mut crate::mesh::Model) {
    let glass = |look: &Described| {
        matches!(
            look.surface,
            Surface::Refraction { .. } | Surface::IceGlass { .. }
        )
    };
    let crate::mesh::Model {
        vertices,
        draws,
        alpha_tested_draws,
        transparent_draws,
        looks,
        ..
    } = model;
    let lists = [&*draws, &*alpha_tested_draws, &*transparent_draws];
    for draw in lists.into_iter().flatten() {
        let index = usize::from(draw.look.index);
        if index
            .checked_sub(1)
            .and_then(|k| looks.get(k))
            .is_some_and(glass)
        {
            let span = draw.look.vertices.start as usize..draw.look.vertices.end as usize;
            for vertex in vertices.get_mut(span).unwrap_or_default() {
                vertex.slots &= !(0x7f << slots::MATERIAL_SHIFT);
                // The bound map is in the glass program's A/G layout, which the generic
                // reading would take for RGB.
                vertex.tangent = 0;
            }
        }
    }
    for look in looks.iter_mut().filter(|look| glass(look)) {
        look.surface = Surface::Lit;
    }
}

/// Admits each glass material, writing its glow-table entry into `emissive`.
pub(super) fn plan(
    materials: &[Material],
    emissive: &mut Vec<Described>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan::default();
    for material in materials {
        out.roles.push(0);
        out.surfaces.push(None);
        out.ice.push(false);
        out.picture_alpha.push(false);
        out.normal.push(None);
        let at = out.roles.len() - 1;
        if is_ice(material) {
            let constant1 = material.param(CONSTANT1).filter(|c| c.len() >= 3);
            let refraction = material.param(REFRACTION).and_then(|v| v.first().copied());
            let (Some(c), Some(refraction)) = (constant1, refraction) else {
                crate::mesh::rcs::census::claim(
                    at,
                    "refraction",
                    crate::mesh::rcs::census::Outcome::NotDrawn,
                );
                report.refraction_unread += 1;
                continue;
            };
            let entry = ice_layer([c[0], c[1], c[2]], refraction);
            let index = table_index(emissive, entry).and_then(|i| u32::try_from(i + 1).ok());
            let Some(index) = index else {
                crate::mesh::rcs::census::claim(
                    at,
                    "refraction",
                    crate::mesh::rcs::census::Outcome::NotDrawn,
                );
                report.refraction_unread += 1;
                continue;
            };
            out.roles[at] = index << slots::MATERIAL_SHIFT;
            out.surfaces[at] = Some(entry.surface);
            out.ice[at] = true;
            crate::mesh::rcs::census::claim(
                at,
                "refraction",
                crate::mesh::rcs::census::Outcome::Drawn,
            );
            report.refraction_bound += 1;
            continue;
        }
        if !is_glass(material) {
            continue;
        }
        let weight = material.param(WEIGHT).filter(|w| w.len() >= 3);
        let Some(weight) = weight else {
            crate::mesh::rcs::census::claim(
                at,
                "refraction",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            report.refraction_unread += 1;
            continue;
        };
        let picture = material.sampler(DIFFUSE).is_some_and(|p| !p.is_empty());
        let diffuse_colour = material
            .param(DIFFUSE_COLOUR)
            .and_then(|v| v.first().copied());
        // `cl_tunnelrefraction`'s program is unread, so it keeps the vertex normal.
        let normal = Some(oag_rcs::rcsmaterial::name_hash(NORMAL_AND_SPECULAR)).filter(|&hash| {
            file_stem(material).eq_ignore_ascii_case("mt_tunnelrefraction")
                && material.sampler(hash).is_some_and(|p| !p.is_empty())
        });
        let entry = layer(
            [weight[0], weight[1], weight[2]],
            picture,
            diffuse_colour,
            if picture { PICTURE_SCALE } else { 2.0 },
            normal.is_some(),
        );
        let index = table_index(emissive, entry).and_then(|i| u32::try_from(i + 1).ok());
        let Some(index) = index else {
            crate::mesh::rcs::census::claim(
                at,
                "refraction",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            report.refraction_unread += 1;
            continue;
        };
        out.roles[at] = index << slots::MATERIAL_SHIFT;
        out.surfaces[at] = Some(entry.surface);
        out.picture_alpha[at] = picture;
        out.normal[at] = normal;
        crate::mesh::rcs::census::claim(at, "refraction", crate::mesh::rcs::census::Outcome::Drawn);
        report.refraction_bound += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_rcs::rcsmaterial::name_hash;

    #[test]
    fn the_hash_is_the_grab_samplers_name() {
        assert_eq!(name_hash("screenSpaceRefractionTex"), SCREEN_GRAB);
    }
}

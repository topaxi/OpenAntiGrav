//! 2048's track-surface decal family (`fc17_Blend_TrackSurface_Decal_Lerp[_Alpha]`,
//! `fc18_Blend_TrackSurface_Decal_Lerp`, `fc20_Blend_TrackSurface_Decal`): a road picture with a
//! decal atlas laid over it by the atlas's own alpha.
//!
//! Read off the vertex and pixel programs (`docs/formats/2048-material-params.md`, "The track
//! surface's decal pair"): the vertex program takes one four-half attribute, `uv1_uv2`, and
//! passes its `.xy` to the `DiffuseAlphaMap` and its `.zw` to the `DecalMap`; the pixel program
//! lerps `DiffuseAlphaMap` to `DecalMap` by `DecalMap.a`.
//!
//! That is the tarmac roads' combine with no dirt layer (`psp2::tarmac`, mode
//! `Program::Tarmac`, dirt weight 0), so the family rides that plan's bindings: the decal atlas
//! on the fifth, its pair on `texcoord2`. The diffuse pair is the packed attribute's first half,
//! not the `uv1` entry the declaration lists at the second half's offset, which is what the
//! generic reading takes. Admitted per material by its `DecalMap` sampler, and only where every
//! submesh carries the packed attribute.

use std::sync::Arc;

use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2;

use super::{Report, picture_memo, tarmac};
use crate::mesh::ModelTexture;
use crate::mesh::material::{Material as Described, Surface};
use crate::mesh::rcs::Textures;

/// `~crc32("DecalMap")`.
const DECAL_MAP: u32 = 0xe1e7_d138;

/// `SpecPower` where the file is the one whose sun highlight is read: the plain
/// `fc17_blend_tracksurface_decal_lerp`, `0` otherwise (the `_alpha`, `fc18` and `fc20` files
/// gloss differently).
fn specular_power(material: &psp2::material::Material) -> f32 {
    let stem = material.name.rsplit(['/', '\\']).next().unwrap_or("");
    if !stem.eq_ignore_ascii_case("fc17_blend_tracksurface_decal_lerp.rcsmaterial") {
        return 0.0;
    }
    material
        .param(name_hash("SpecPower"))
        .and_then(|v| v.first().copied())
        .filter(|p| p.is_finite() && *p > 0.0)
        .unwrap_or(0.0)
}

/// Admits each decal-family material not already claimed, writing its glow-table entry into
/// `emissive` and its atlas into `layers`.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    layers: &mut tarmac::Plan,
    emissive: &mut Vec<Described>,
    textures: Textures<'_>,
    report: &mut Report,
) {
    // Omega ships the same four files re-cooked (cathedral and bridge draw them); its GCN
    // programs are unread, so its decals stay with the generic reading.
    if ps4 {
        return;
    }
    let mut cache: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        std::collections::HashMap::new();
    for (index, material) in decoded.materials.iter().enumerate() {
        let Some(path) = material.sampler(DECAL_MAP).filter(|p| !p.is_empty()) else {
            continue;
        };
        if layers.of(Some(index)).is_some() {
            continue;
        }
        let packed = decoded
            .submeshes
            .iter()
            .filter(|s| s.material == Some(index))
            .all(|s| !s.positions.is_empty() && s.packed_texcoords.len() == s.positions.len());
        let atlas = packed.then(|| {
            cache
                .entry(path.to_string())
                .or_insert_with(|| picture_memo::picture(path, textures, report))
                .clone()
        });
        let entry = Described::of(Surface::Tarmac {
            emissive_picture: false,
            dirt_weight: 0.0,
            specular_power: specular_power(material),
        });
        let slot = emissive
            .iter()
            .position(|e| *e == entry)
            .or_else(|| {
                (emissive.len() + 1 < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                    emissive.push(entry);
                    emissive.len() - 1
                })
            })
            .and_then(|at| u32::try_from(at + 1).ok());
        let (Some(Some(atlas)), Some(slot)) = (atlas, slot) else {
            crate::mesh::rcs::census::claim(
                index,
                "decal_lerp",
                crate::mesh::rcs::census::Outcome::NotDrawn,
            );
            report.decal_lerp_unread += 1;
            continue;
        };
        layers.layers[index] = Some(tarmac::Layers {
            slot,
            fifth: Some(atlas),
            sixth: None,
            emissive: None,
            packed_pair: true,
        });
        crate::mesh::rcs::census::claim(
            index,
            "decal_lerp",
            crate::mesh::rcs::census::Outcome::Drawn,
        );
        report.decal_lerp_materials += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sampler_constant_is_the_hash_of_its_name() {
        assert_eq!(DECAL_MAP, name_hash("DecalMap"));
    }
}

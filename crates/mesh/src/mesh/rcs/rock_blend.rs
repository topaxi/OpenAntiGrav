//! HD's Tech De Ra rock: `tech_de_ra_rocks` (sand and rock mixed by the vertex) and
//! `tech_de_ra_rock_floor` (one picture tinted by the vertex).
//!
//! # What the programs do
//!
//! `scripts/ps3-microcode.py fp-file`/`vp-file` on each material
//! (`docs/formats/rcsmaterial.md`, "Tech de Ra's rock is a vertex-weighted blend"). The vertex
//! program of every rock variant reads `VertexColour1.x` into an interpolator, and no variant
//! reads the other colour set. `VertexColour1` is therefore never light:
//!
//! ```text
//! w   = VertexColour1.x
//! n   = lerp((0.2195, 0.2195, 1), 2 tex(normal, uv) - 1, w)
//! d   = lerp(tex(sand, uv).rgb 0xc6f8b4a7, tex(rock, uv).rgb 0x35c6685c, w)
//! out = fog(d (lightmap or ambient + sun) + w normal.a 0x2eb5fc2a (N.H)^0x2a2dc10b sun) / 2
//! ```
//!
//! The floor's vertex program moves `VertexColour1.rgb` to the fragment program, which multiplies
//! it into the picture with `0xaf3f1e2e`, and reads the colour set `0x1aaf7631` as the baked
//! light. It has no specular.

use std::sync::Arc;

use oag_rcs::{rcsmaterial, rcsmodel};

use crate::mesh::material::{Material, Surface};
use crate::mesh::{ModelTexture, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::{Report, Textures};

const SAND: u32 = 0xc7aa_b177;
const ROCK: u32 = 0x6884_eb63;
const NORMAL: u32 = 0x0cdd_ca48;
const SAND_TINT: u32 = 0xc6f8_b4a7;
const ROCK_TINT: u32 = 0x35c6_685c;
const SPECULAR: u32 = 0x2eb5_fc2a;
const EXPONENT: u32 = 0x2a2d_c10b;
/// The floor's one picture and the constant it is scaled by.
const FLOOR_PICTURE: u32 = 0xcfb8_3e06;
const FLOOR_TINT: u32 = 0xaf3f_1e2e;
/// `VertexColour1`: the blend weight, or the floor's tint.
const VERTEX_COLOUR: u32 = 0x7493_d450;
/// The floor's baked light.
const BAKED_LIGHT: u32 = 0x1aaf_7631;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Blend,
    Floor,
}

/// Which of the two programs a resolved block is, by what it declares.
fn kind(declared: &rcsmaterial::Declared) -> Option<Kind> {
    let sampler = |h: u32| declared.samplers.iter().any(|&(s, _)| s == h);
    let parameter = |h: u32| declared.parameters.contains(&h);
    if [SAND, ROCK, NORMAL].into_iter().all(sampler)
        && [SAND_TINT, ROCK_TINT, SPECULAR, EXPONENT]
            .into_iter()
            .all(parameter)
    {
        Some(Kind::Blend)
    } else if sampler(FLOOR_PICTURE) && parameter(FLOOR_TINT) {
        Some(Kind::Floor)
    } else {
        None
    }
}

/// What [`rock_blend`] binds per material slot: the third (normal map) and fifth (rock) pictures,
/// and whether the slot's chunks carry their tangent.
pub(super) struct Bound {
    pub(super) normal: TextureSlots,
    pub(super) rock: TextureSlots,
    pub(super) tangent: Vec<bool>,
}

/// Binds each rock material's pictures and writes its glow-table entries. A blend slot takes
/// `[sand tint, exponent]`, the rock's tint and the specular colour; a floor slot its one tint.
/// A blend slot with no lightmap takes the constant ambient: its block adds the constant ambient where
/// the generic reading, seeing the other colour set, would take a baked light.
pub(super) fn rock_blend(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    (packed, looks): (&mut [u32], &mut [Material]),
    skins: &mut TextureSlots,
    table: &mut Vec<Material>,
    report: &mut Report,
) -> Bound {
    let count = model.materials.len();
    let mut bound = Bound {
        normal: vec![None; count],
        rock: vec![None; count],
        tangent: vec![false; count],
    };
    let mut decoded: std::collections::HashMap<String, Option<Arc<ModelTexture>>> =
        Default::default();
    for (slot, material) in model.materials.iter().enumerate() {
        let Some(variant) = variants.get(slot).copied().flatten() else {
            continue;
        };
        let Some(blob) = textures(&format!("/{}", material.name)) else {
            continue;
        };
        let Some(declared) = rcsmaterial::Declared::parse(&blob, variant.fragment.offset) else {
            continue;
        };
        let Some(kind) = kind(&declared) else {
            continue;
        };
        let Some(word) = packed.get_mut(slot) else {
            continue;
        };
        let mut picture = |hash: u32| {
            let path = material
                .samplers
                .iter()
                .find(|(h, p)| *h == hash && p.is_some())
                .and_then(|(_, p)| p.clone())?;
            decoded
                .entry(path.clone())
                .or_insert_with(|| {
                    textures(&format!("/{path}"))
                        .and_then(|bytes| decode_texture(&path, &bytes))
                        .map(Arc::new)
                })
                .clone()
        };
        let value = |hash: u32| {
            material
                .parameters
                .iter()
                .find(|p| p.hash == hash)
                .map(|p| p.value)
        };
        let constants = |v: [f32; 4]| {
            Material::of(Surface::Constants {
                tint: [v[0], v[1], v[2]],
                offset: 0.0,
                scale: 0.0,
            })
        };
        let row = |tint: [f32; 4], spec_power: f32, floor: bool| {
            Material::of(Surface::RockBlend {
                tint: [tint[0], tint[1], tint[2]],
                spec_power,
                floor,
            })
        };
        let entries = match kind {
            Kind::Floor => value(FLOOR_TINT).map(|tint| vec![row(tint, 0.0, true)]),
            Kind::Blend => {
                let pictures = (picture(SAND), picture(ROCK), picture(NORMAL));
                match (
                    pictures,
                    value(SAND_TINT),
                    value(ROCK_TINT),
                    value(SPECULAR),
                    value(EXPONENT),
                ) {
                    (
                        (Some(sand), Some(rock), Some(normal)),
                        Some(sand_tint),
                        Some(rock_tint),
                        Some(specular),
                        Some(exponent),
                    ) => {
                        // The tint diagnostic keeps its flat colour.
                        if !super::isolate::tinting() {
                            skins[slot] = Some(sand);
                        }
                        bound.rock[slot] = Some(rock);
                        bound.normal[slot] = Some(normal);
                        bound.tangent[slot] = true;
                        Some(vec![
                            row(sand_tint, exponent[0], false),
                            constants(rock_tint),
                            constants(specular),
                        ])
                    }
                    _ => None,
                }
            }
        };
        let first = entries.and_then(|entries| {
            table
                .windows(entries.len())
                .position(|w| w == entries.as_slice())
                .or_else(|| {
                    (table.len() + entries.len() < EMISSIVE_LIMIT).then(|| {
                        let at = table.len();
                        table.extend(entries);
                        at
                    })
                })
        });
        let Some(first) = first else {
            super::census::claim(slot, "rock_blend", super::census::Outcome::NotDrawn);
            report.rock_blend_unread += 1;
            continue;
        };
        if kind == Kind::Blend
            && *word & slots::SECOND_IS_LIGHTMAP == 0
            && let Some(look) = looks.get_mut(slot)
        {
            look.lighting.ambient = true;
        }
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= u32::try_from(first + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "rock_blend", super::census::Outcome::Drawn);
        report.rock_blend_bound += 1;
    }
    bound
}

/// The per-vertex lanes of a chunk drawn through one of the two programs, `None` for any other.
pub(super) struct Lanes {
    pub(super) lightmap: Vec<[f32; 2]>,
    pub(super) second: Vec<[f32; 2]>,
    pub(super) light: Option<Vec<[f32; 4]>>,
}

/// A blend chunk carries its weight in the second pair and no vertex light. A floor chunk
/// carries its tint's red and green in the second pair and its blue in the first (it has no
/// lightmap), and its baked light in the colour lane.
pub(super) fn route(
    roles: u32,
    table: &[Material],
    (mesh, model_blob, submesh, stride): (&rcsmodel::Mesh, &[u8], &rcsmodel::SubMesh, usize),
    lightmap: Option<&[[f32; 2]]>,
) -> Option<Lanes> {
    let entry = slots::material_index(roles)
        .checked_sub(1)
        .and_then(|i| table.get(i as usize))?;
    let Surface::RockBlend { floor, .. } = entry.surface else {
        return None;
    };
    let colour = bytes(mesh, model_blob, submesh, stride, VERTEX_COLOUR)?;
    let second = colour
        .iter()
        .map(|c| [c[0], if floor { c[1] } else { 0.0 }]);
    if floor {
        Some(Lanes {
            lightmap: colour.iter().map(|c| [c[2], 0.0]).collect(),
            second: second.collect(),
            light: bytes(mesh, model_blob, submesh, stride, BAKED_LIGHT),
        })
    } else {
        Some(Lanes {
            lightmap: lightmap.map_or_else(|| vec![[0.0; 2]; colour.len()], <[_]>::to_vec),
            second: second.collect(),
            light: None,
        })
    }
}

/// One submesh's normalised four-byte attribute named `hash`.
fn bytes(
    mesh: &rcsmodel::Mesh,
    model_blob: &[u8],
    submesh: &rcsmodel::SubMesh,
    stride: usize,
    hash: u32,
) -> Option<Vec<[f32; 4]>> {
    let offset = mesh
        .decl
        .as_ref()?
        .attributes
        .iter()
        .find(|a| a.name_hash == hash)?
        .offset;
    (0..submesh.vertex_count)
        .map(|k| {
            let at = submesh.vertex_offset + k * stride + usize::from(offset);
            let b = model_blob.get(at..at + 4)?;
            Some([0, 1, 2, 3].map(|c| f32::from(b[c]) / 255.0))
        })
        .collect()
}

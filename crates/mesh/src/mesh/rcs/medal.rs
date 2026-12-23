//! HD's Detonator medals (`medal.rcsmaterial`): a lit sum over a normal map plus a reflection of
//! the medal probe, the three tiers differing only in the model's own parameters.
//!
//! Read off the material's own microcode (`ps3-microcode.py fp-file`, block 0;
//! `docs/ghidra/functions/ps3-hdfury-eu/detonator-hud.md`, "The medals' program"):
//!
//! ```text
//! N      = normalize(n.x T + n.y B + n.z N0), n = 2 tex0 - 1
//! base   = diffuse (sat(N.L) sunColour + ambient) + diffuse k
//! spec   = pow(sat(N.H), exponent) sat(8 N.L) sunColour specColour
//! probe  = tex1(uv(R)), R = V reflected about N
//! rgb    = base + spec + 0.399902 probe
//! a      = 0
//! ```
//!
//! `diffuse`, `k`, `specColour` and `exponent` are the model's parameters; the rig is the
//! medal's own `.envsettings`, written into the entries by [`light`]; the probe is [`PROBE`],
//! which the engine binds on unit 1. Matched by what the program reads, never by the
//! model's name. The normal map is bound third and the probe first.

use crate::mesh::material::{Material, Surface};
use oag_rcs::rcsmaterial::{self, fragment::Program};
use oag_rcs::rcsmodel;

use std::sync::Arc;

use crate::mesh::{TangentFrame, TextureSlots, slots};

use super::Report;
use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;

/// The picture the original binds as the medal's probe. Two archives hold this name; the one the
/// live draw matches byte for byte is the last of them in search order (`DATA06`), which
/// [`probe`] puts in place of the first.
pub const PROBE: &str = "data/fe/images/feenvmap.gtf";

/// `~crc32("paraboloidReflectionTex")`.
const PROBE_SAMPLER: u32 = 0x9edd_3243;
/// `~crc32("NormalMap")`.
const NORMAL_SAMPLER: u32 = 0x48f3_7f5a;
/// The unnamed scale on the diffuse the program adds outside the light.
const DIFFUSE_ADD: u32 = 0x1bac_df50;
/// The diffuse colour.
const DIFFUSE: u32 = 0x0fe4_00f9;
/// The specular colour.
const SPECULAR: u32 = 0x370a_63cb;
/// The specular exponent.
const EXPONENT: u32 = 0x6434_1a19;

/// Whether `declared` and `program` are the medal's: it samples the probe and a normal map and
/// patches the specular colour and exponent.
fn is_medal(declared: &rcsmaterial::Declared, program: &Program) -> bool {
    declared.samplers.len() == 2
        && declared.samplers.iter().any(|(h, _)| *h == PROBE_SAMPLER)
        && declared.samplers.iter().any(|(h, _)| *h == NORMAL_SAMPLER)
        && program.patches(SPECULAR).next().is_some()
        && program.patches(EXPONENT).next().is_some()
}

/// Gives each medal material its own four entries of `Surface::Medal`, binds the probe as its
/// picture and returns the normal maps to bind third, marking the materials' tangent frames.
pub(super) fn medal(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: super::Textures<'_>,
    (packed, skins): (&mut [u32], &mut TextureSlots),
    (table, tangent): (&mut Vec<Material>, &mut [TangentFrame]),
    report: &mut Report,
) -> TextureSlots {
    let mut maps: TextureSlots = vec![None; model.materials.len()];
    for (slot, material) in model.materials.iter().enumerate() {
        let Some(variant) = variants.get(slot).copied().flatten() else {
            continue;
        };
        let Some(blob) = textures(&format!("/{}", material.name)) else {
            continue;
        };
        let Some(program) = Program::parse(&blob, variant.fragment.offset) else {
            continue;
        };
        if !is_medal(&program.declared, &program) {
            continue;
        }
        let authored = |hash: u32| {
            material
                .parameters
                .iter()
                .find(|p| p.hash == hash)
                .map(|p| [p.value[0], p.value[1], p.value[2]])
        };
        let (Some(diffuse), Some(k), Some(specular), Some(exponent)) = (
            authored(DIFFUSE),
            authored(DIFFUSE_ADD),
            authored(SPECULAR),
            authored(EXPONENT),
        ) else {
            continue;
        };
        let mut load = |hash: u32| {
            material
                .samplers
                .iter()
                .find(|(h, path)| *h == hash && path.is_some())
                .and_then(|(_, path)| path.as_deref())
                .and_then(|path| {
                    textures(&format!("/{path}")).and_then(|b| decode_texture(path, &b))
                })
        };
        let normal = load(NORMAL_SAMPLER);
        let probe = textures(&format!("/{PROBE}")).and_then(|b| decode_texture(PROBE, &b));
        let (Some(normal), Some(probe), Some(word), Some(skin)) =
            (normal, probe, packed.get_mut(slot), skins.get_mut(slot))
        else {
            continue;
        };
        if table.len() + 4 >= EMISSIVE_LIMIT {
            continue;
        }
        table.push(Material::of(Surface::Medal {
            diffuse,
            diffuse_add: k[0],
        }));
        let Ok(index) = u32::try_from(table.len()) else {
            continue;
        };
        table.push(Material::of(Surface::MedalSpecular {
            specular,
            exponent: exponent[0],
        }));
        table.push(Material::of(Surface::MedalRig {
            direction: [0.0; 3],
            ambient: [0.0; 3],
        }));
        table.push(Material::of(Surface::MedalSun { colour: [0.0; 3] }));
        maps[slot] = Some(Arc::new(normal));
        *skin = Some(Arc::new(probe));
        if let Some(frame) = tangent.get_mut(slot) {
            *frame = if rcsmaterial::vertex::Program::of(&blob, variant.vertex)
                .is_some_and(|p| p.bitangent_is_signed(rcsmodel::vertex_decl::TANGENT_HASH))
            {
                TangentFrame::Signed
            } else {
                TangentFrame::Raw
            };
        }
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= index << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "medal", super::census::Outcome::Drawn);
        report.medal_bound += 1;
    }
    maps
}

/// Writes the medal rig into every medal entry of `materials`: `direction` unit and towards the
/// light, `sun` and `ambient` as authored.
pub fn light(materials: &mut [Material], direction: [f32; 3], sun: [f32; 3], ambient: [f32; 3]) {
    for entry in materials {
        match &mut entry.surface {
            Surface::MedalRig {
                direction: d,
                ambient: a,
            } => (*d, *a) = (direction, ambient),
            Surface::MedalSun { colour } => *colour = sun,
            _ => {}
        }
    }
}

/// Puts `picture` in place of every probe `model` was built with, where the name's first copy is
/// not the one the original binds.
pub fn probe(model: &mut crate::mesh::Model, picture: &crate::mesh::ModelTexture) {
    for slot in &mut model.textures {
        if slot.as_ref().is_some_and(|texture| texture.label == PROBE) {
            *slot = Some(Arc::new(picture.clone()));
        }
    }
}

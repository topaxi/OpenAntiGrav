//! HD's Detonator bomb body and equalisers: unlit overlay blends of a facing term over the
//! stage's colour.
//!
//! Read off `detonator_bomb_normal` and `detonator_bomb_normal_equalisers`' own microcode (the
//! unfogged block; `docs/ghidra/functions/ps3-hdfury-eu/detonator-mine-material.md`, "The
//! bomb's programs"), `C` the colour, `B` the brightness, `b = 0.92 sat(N.V)`:
//!
//! ```text
//! p         = 4 sat(1 - B) + 1
//! body      = overlay(vivid(b, 0.2 C)^p, 0.9 C) B
//! equaliser = overlay((1 - |0.2 C - b|)^p, 0.9 C)
//! ```
//!
//! Both also add an environment picture weighted by `300 Envmap`, which is `0` in the one live
//! object read and whose per-frame writer is unread, so it is not drawn.
//!
//! Matched by what the program patches, never by the model's name. The generic `Colour`,
//! `Brightness` and `RainbowColour` the rays and the glow edges patch are other families' names
//! and are left as they draw.

use std::sync::Arc;

use crate::mesh::material::{Material, Surface};
use oag_rcs::rcsmaterial::{self, fragment::Program};
use oag_rcs::rcsmodel;

use crate::mesh::{ModelTexture, TangentFrame, TextureSlots, slots};

use super::Report;
use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;

/// `(~crc32("BombColour"), ~crc32("BombBrightness"))` and the equalisers' pair.
const PAIRS: [(u32, u32); 2] = [(0x1eb1_279c, 0x6cf4_4555), (0x659b_bb32, 0x9df5_0e6b)];

/// The normal map both programs read on unit 0.
const NORMAL_SAMPLER: u32 = 0xc78c_9866;

/// Gives each bomb material its own entry of `Program::BombTint`, holding the authored colour and
/// brightness, and its index in `packed`; returns the normal maps to bind third, and marks the
/// materials' tangent frames in `tangent`.
pub(super) fn bomb_tint(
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
        let authored = |hash: u32| material.parameters.iter().find(|p| p.hash == hash);
        let Some((equaliser, colour, brightness)) =
            PAIRS
                .iter()
                .enumerate()
                .find_map(|(pair, &(colour, brightness))| {
                    program.patches(colour).next()?;
                    program.patches(brightness).next()?;
                    Some((pair == 1, authored(colour)?, authored(brightness)?))
                })
        else {
            continue;
        };
        let Some(word) = packed.get_mut(slot) else {
            continue;
        };
        if table.len() + 1 >= EMISSIVE_LIMIT {
            continue;
        }
        let map = material
            .samplers
            .iter()
            .find(|(hash, _)| *hash == NORMAL_SAMPLER)
            .and_then(|(_, path)| path.as_deref())
            .and_then(|path| textures(&format!("/{path}")).and_then(|b| decode_texture(path, &b)));
        let Some(map) = map else {
            continue;
        };
        maps[slot] = Some(Arc::new(map));
        if let Some(frame) = tangent.get_mut(slot) {
            *frame = if rcsmaterial::vertex::Program::of(&blob, variant.vertex)
                .is_some_and(|p| p.bitangent_is_signed(rcsmodel::vertex_decl::TANGENT_HASH))
            {
                TangentFrame::Signed
            } else {
                TangentFrame::Raw
            };
        }
        // A draw names its material's row of pictures through its albedo, which the programs
        // never sample.
        if let Some(skin) = skins.get_mut(slot).filter(|skin| skin.is_none()) {
            *skin = Some(Arc::new(ModelTexture::rgba8(
                "bomb row".into(),
                1,
                1,
                vec![255; 4],
                None,
            )));
        }
        table.push(Material::of(Surface::BombTint {
            colour: [colour.value[0], colour.value[1], colour.value[2]],
            brightness: brightness.value[0],
            equaliser,
        }));
        let Ok(index) = u32::try_from(table.len()) else {
            continue;
        };
        *word &= slots::ROLE_MASK & !slots::ADD_SECOND;
        *word |= index << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "bomb_tint", super::census::Outcome::Drawn);
        report.bomb_tint_bound += 1;
    }
    maps
}

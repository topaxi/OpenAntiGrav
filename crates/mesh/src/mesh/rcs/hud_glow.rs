//! HD's Zone Battle HUD effects: `nitrogauge_new` (the glow bodies) and the HUD's own
//! `lightbarrierframeglow` (their rays and the hex's rim).
//!
//! Read off the block the HUD's draw picks, `HalfBrightAmbientSunSpot0SVC0`: fragment block `#5`
//! of each file (`scripts/ps3-microcode.py fp-file`;
//! `docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md`). Its fog is left out: the
//! models stand well under one unit from the camera. With `t` the engine clock, `C` = `Colour`,
//! `f` = `Flow_Speed`, `p` = `0x0bccf172`, `G` unit 1 (`nitro_gauge_glow`, read raw), `M` unit 0
//! (`nitro_gauge_mask`, sRGB-decoded) and `(u, v)` the coordinate:
//!
//! ```text
//! s  = 0.05 f t
//! n0 = G(u - 0.05 t, 4 (v - s)).a
//! n1 = G(u, v + s).a
//! n  = G(0.18 (u + n0), v + 0.15 n0 + n1).g
//! rgb = C < 0.5 ? 1 - (1 - n) / (2 C) : n / (2 (1 - C))
//! a   = M(u, v - 0.32 p).r
//! ```
//!
//! and the rays, with `T` unit 0 (sRGB-decoded) and `(u1, v1)` the second pair of the vertex's
//! `float4`; `N` and `V` are in world space:
//!
//! ```text
//! c   = T(u + Speed t, v).rgb
//! rgb = Brightness (c < 0.5 ? 1 - (1 - C) / (2 c) : C / (2 (1 - c)))
//! a   = Brightness c.r |N.V| T(u1, v1).a
//! ```
//!
//! Each effect is drawn into a picture of its own, which holds `encode(rgb / 2) a` and is decoded
//! as the HUD lays it down. So the rays show at about `a^2.4`: a faint streak at `Brightness` 1,
//! a thick white rim towards the 5 a full bar's pulse reaches.
//!
//! The HUD binds `Colour`, `Flow_Speed` and `Brightness` by pointer to its own fields, so the
//! authored values the entries start with never reach the draw; the caller rewrites them per
//! frame ([`Live::write`]).
//!
//! Matched by the parameters and samplers each fragment program declares, never by the
//! material's name, and only in a model whose **every** material is one of the two: what the HUD
//! writes, it writes to a whole model. The Amphiseum's scenery resolves its own
//! `lightbarrierframeglow` to the same unlit program among a circuit's other materials; nothing
//! binds that one, and it keeps the draw it has.

use std::sync::Arc;

use crate::mesh::material::{Material, Surface};
use oag_rcs::rcsmaterial;
use oag_rcs::rcsmodel;

use crate::mesh::{ModelTexture, TextureSlots, slots};

use super::emissive::EMISSIVE_LIMIT;
use super::skin::decode_texture;
use super::{Report, Textures};

/// `~crc32` of `Colour`, `time`, `Flow_Speed`, `Brightness`, `Speed` and `fogColour`.
const COLOUR: u32 = 0x02ab_9f07;
const TIME: u32 = 0x906b_67ba;
const FLOW_SPEED: u32 = 0xe09f_52a1;
const BRIGHTNESS: u32 = 0x69d4_2acc;
const SPEED: u32 = 0x3118_2e0d;
const FOG_COLOUR: u32 = 0x3dc3_1258;
/// The mask's shift along `v`; the name behind the hash is unread.
const MASK_SHIFT: u32 = 0x0bcc_f172;
/// The samplers: the glow on unit 1 and the mask on unit 0; the rays' one picture.
const GLOW_SAMPLER: u32 = 0x3bdc_0403;
const MASK_SAMPLER: u32 = 0xdd83_95be;
const RAYS_SAMPLER: u32 = 0x62d1_7f19;

/// Which of the two programs a fragment block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Gauge,
    Rays,
}

/// The program `declared` is, or `None`: its parameters are exactly the program's own (the
/// fogged blocks add `fogColour`), and so are its samplers.
fn kind(declared: &rcsmaterial::Declared) -> Option<Kind> {
    let is = |parameters: &[u32], samplers: &[u32]| {
        let own = declared
            .parameters
            .iter()
            .filter(|&&hash| hash != FOG_COLOUR);
        own.clone().count() == parameters.len()
            && parameters.iter().all(|hash| own.clone().any(|o| o == hash))
            && declared.samplers.len() == samplers.len()
            && samplers
                .iter()
                .all(|hash| declared.samplers.iter().any(|(s, _)| s == hash))
    };
    if is(
        &[COLOUR, TIME, FLOW_SPEED, MASK_SHIFT],
        &[GLOW_SAMPLER, MASK_SAMPLER],
    ) {
        Some(Kind::Gauge)
    } else if is(&[COLOUR, TIME, SPEED, BRIGHTNESS], &[RAYS_SAMPLER]) {
        Some(Kind::Rays)
    } else {
        None
    }
}

/// One coordinate pair per vertex.
type Coordinates = Vec<[f32; 2]>;

/// `(texcoords, lightmap_texcoords)` of a rays chunk: the scrolled pair and the alpha's. `None`
/// for any other chunk.
pub(super) fn route(
    roles: u32,
    table: &[Material],
    (mesh, model_blob, submesh, stride): (&rcsmodel::Mesh, &[u8], &rcsmodel::SubMesh, usize),
) -> Option<(Coordinates, Coordinates)> {
    let entry = table.get(slots::material_index(roles).checked_sub(1)? as usize)?;
    if !matches!(entry.surface, Surface::HudRays { .. }) {
        return None;
    }
    mesh.inline_uv_pairs(model_blob, submesh, stride).ok()
}

/// Binds each effect material's pictures (the glow or the rays' as the albedo, the mask second)
/// and gives it an entry holding its authored constants.
pub(super) fn hud_glow(
    model: &rcsmodel::Model,
    variants: &[Option<rcsmaterial::Variant>],
    textures: Textures<'_>,
    packed: &mut [u32],
    (skins, seconds): (&mut TextureSlots, &mut TextureSlots),
    table: &mut Vec<Material>,
    report: &mut Report,
) {
    // Stops at the first other program, which on a circuit is the first material.
    let kinds: Option<Vec<Kind>> = model
        .materials
        .iter()
        .zip(variants)
        .map(|(material, variant)| {
            let blob = textures(&format!("/{}", material.name))?;
            let declared = rcsmaterial::Declared::parse(&blob, variant.as_ref()?.fragment.offset)?;
            kind(&declared)
        })
        .collect();
    let Some(kinds) = kinds else {
        return;
    };
    for ((slot, material), kind) in model.materials.iter().enumerate().zip(kinds) {
        let parameter = |hash: u32| {
            material
                .parameters
                .iter()
                .find(|p| p.hash == hash)
                .map(|p| p.value)
        };
        let mut picture = |hash: u32| -> Option<Arc<ModelTexture>> {
            let path = material
                .samplers
                .iter()
                .find(|(h, _)| *h == hash)
                .and_then(|(_, path)| path.clone())?;
            textures(&format!("/{path}"))
                .and_then(|bytes| decode_texture(&path, &bytes))
                .map(Arc::new)
        };
        let scalar = |hash: u32| parameter(hash).map(|value| value[0]);
        let Some([r, g, b, ..]) = parameter(COLOUR) else {
            continue;
        };
        let bound = match kind {
            Kind::Gauge => (|| {
                Some((
                    picture(GLOW_SAMPLER)?,
                    Some(picture(MASK_SAMPLER)?),
                    Surface::HudGauge {
                        colour: [r, g, b],
                        flow: scalar(FLOW_SPEED)?,
                        mask_shift: scalar(MASK_SHIFT)?,
                        opacity: 1.0,
                    },
                ))
            })(),
            Kind::Rays => (|| {
                Some((
                    picture(RAYS_SAMPLER)?,
                    None,
                    Surface::HudRays {
                        colour: [r, g, b],
                        brightness: scalar(BRIGHTNESS)?,
                        speed: scalar(SPEED)?,
                    },
                ))
            })(),
        };
        let (Some((first, second, surface)), Some(word)) = (bound, packed.get_mut(slot)) else {
            continue;
        };
        if table.len() + 1 >= EMISSIVE_LIMIT {
            continue;
        }
        table.push(Material::of(surface));
        let Ok(index) = u32::try_from(table.len()) else {
            continue;
        };
        skins[slot] = Some(first);
        seconds[slot] = second;
        *word &= slots::ROLE_MASK
            & !(slots::ADD_SECOND
                | slots::SECOND_IS_LIGHTMAP
                | slots::ALBEDO_FROM_SECOND
                | slots::ALPHA_FROM_SECOND);
        *word |= index << slots::MATERIAL_SHIFT;
        super::census::claim(slot, "hud_glow", super::census::Outcome::Drawn);
        report.hud_glow_bound += 1;
    }
}

/// What the HUD's fields hold for one effect this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Live {
    /// `Colour`, both programs'.
    pub colour: [f32; 3],
    /// `Flow_Speed`, the gauge's.
    pub flow: f32,
    /// `Brightness`, the rays'.
    pub brightness: f32,
    /// The widget's own alpha, which multiplies the gauge's.
    pub opacity: f32,
}

impl Live {
    /// Writes this into every effect entry of `materials`; any other entry is untouched.
    pub fn write(&self, materials: &mut [Material]) {
        for material in materials {
            match &mut material.surface {
                Surface::HudGauge {
                    colour,
                    flow,
                    opacity,
                    ..
                } => {
                    *colour = self.colour;
                    *flow = self.flow;
                    *opacity = self.opacity;
                }
                Surface::HudRays {
                    colour, brightness, ..
                } => {
                    *colour = self.colour;
                    *brightness = self.brightness;
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(parameters: &[u32], samplers: &[(u32, u32)]) -> rcsmaterial::Declared {
        rcsmaterial::Declared {
            parameters: parameters.to_vec(),
            samplers: samplers.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn each_program_is_matched_by_what_it_declares() {
        let gauge = [COLOUR, MASK_SHIFT, TIME, FLOW_SPEED];
        let units = [(GLOW_SAMPLER, 1), (MASK_SAMPLER, 0)];
        assert_eq!(kind(&declared(&gauge, &units)), Some(Kind::Gauge));
        let fogged = [COLOUR, MASK_SHIFT, FOG_COLOUR, TIME, FLOW_SPEED];
        assert_eq!(kind(&declared(&fogged, &units)), Some(Kind::Gauge));
        let rays = [COLOUR, SPEED, BRIGHTNESS, TIME];
        assert_eq!(
            kind(&declared(&rays, &[(RAYS_SAMPLER, 0)])),
            Some(Kind::Rays)
        );
    }

    /// The lit blocks of the same files declare a light rig besides, and are not these.
    #[test]
    fn a_lit_block_is_not_matched() {
        let unlit = [COLOUR, SPEED, BRIGHTNESS, TIME];
        let lit = [(RAYS_SAMPLER, 0), (0xd5e0_00d1, 1)];
        assert_eq!(kind(&declared(&unlit, &lit)), None);
        let rig = [COLOUR, SPEED, BRIGHTNESS, TIME, 0x81db_67ea];
        assert_eq!(kind(&declared(&rig, &[(RAYS_SAMPLER, 0)])), None);
    }
}

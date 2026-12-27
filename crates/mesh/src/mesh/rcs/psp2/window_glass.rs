//! 2048's reflective windows with a lit-pane glow: the picture lit, plus a glow colour
//! through one minus the glow mask's alpha, plus the circuit's sky through the picture's alpha
//! or the mask's red.
//!
//! The law is `docs/formats/2048-material-params.md`, "The reflective windows", read off the
//! lightmapped fragment programs of the three families:
//!
//! ```text
//! rgb = fog(T^2 * light + glow * (1 - G.a) + W * sky(R) [+ spec])
//! ```
//!
//! | family | `W` |
//! | --- | --- |
//! | `glass_2nduv_reflect_glow`, `pb_glass_2nduv_reflect_specular1_glow` | `1 - T.a` |
//! | `glass_2uv_rgb_reflect_glow` | `1 - G.r^2` |
//!
//! `T` is `texture1_alpha_for_reflect` at the first coordinate pair, `G` the mask at
//! `Texture2_alpha_for_glow` at the second. Without this reading the mask (the material's first
//! texture) is drawn as the facade. The `pb_` family's mapped specular is not drawn.
//!
//! `glasstest`, the glass of Tech De Ra's grandstands ("The grandstands' glass" there), takes the
//! same bindings and a colour on the reflection:
//!
//! ```text
//! rgb   = fog(M^2 * (G^2 * light + G.a * spec + G.a * ReflectMult * sky(R)))
//! alpha = G.a * ramp(N.V)^2                         (drawn SrcAlpha/OneMinusSrcAlpha)
//! ```
//!
//! `G` is `Glass_Alpha` at the first pair, `M` `Mult` at the second, `ramp` `fratio`.
//!
//! PS4 is left to the generic reading: Omega's programs are not read.

use std::sync::Arc;

use oag_rcs::rcsmodel::psp2::{self, SubMesh, material::Material};

use super::{Pictures, Report, decode_picture};
use crate::mesh::ModelTexture;
use crate::mesh::material::{Material as Described, Reflection, Surface};
use crate::mesh::rcs::Textures;
use crate::mesh::rcs::window_glass::Mode;
use crate::mesh::slots;
use oag_rcs::rcsmaterial::name_hash;

/// The sky map's sampler name: a program that does not declare it reflects nothing.
const SKY_SAMPLER: &str = "paraboloidReflectionTex";
/// `~crc32("texture1_alpha_for_reflect")`: the window picture.
const PICTURE: u32 = 0xc29b_64e4;
/// `~crc32("Texture2_alpha_for_glow")`: the lit-pane mask.
const MASK: u32 = 0x290a_5adb;
/// `~crc32("Glow_colour_strength2")`: the glow's colour.
const GLOW_COLOUR: u32 = 0xfc21_467a;
/// `~crc32` of the grandstand glass's `Glass_Alpha`, `Mult`, `fratio` and `ReflectMult`.
const STAND_PICTURE: u32 = 0x3e4c_34f2;
const STAND_MULT: u32 = 0x7bdf_9b36;
const STAND_RAMP: u32 = 0xaad2_fd79;
const STAND_REFLECT: u32 = 0xd581_4b74;

/// Per material, what the plan binds.
#[derive(Default)]
struct Pane {
    /// The glow-table slot (entry index plus one).
    slot: u32,
    picture: String,
    mask: Option<Arc<ModelTexture>>,
    /// The grandstand glass's facing ramp.
    ramp: Option<Arc<ModelTexture>>,
}

/// The plan of one model's window materials.
#[derive(Default)]
pub(super) struct Plan {
    panes: Vec<Option<Pane>>,
}

impl Plan {
    fn pane(&self, material: Option<usize>) -> Option<&Pane> {
        material.and_then(|m| self.panes.get(m)?.as_ref())
    }

    /// Whether any material binds a window.
    pub(super) fn any(&self) -> bool {
        self.panes.iter().any(Option::is_some)
    }

    /// The vertex bits that select this material's entry; `0` for any other.
    pub(super) fn role(&self, material: Option<usize>) -> u32 {
        self.pane(material)
            .map_or(0, |p| p.slot << slots::MATERIAL_SHIFT)
    }

    /// The window picture of this material, by path.
    pub(super) fn picture(&self, material: Option<usize>) -> Option<&str> {
        self.pane(material).map(|p| p.picture.as_str())
    }

    /// The glow mask of this material.
    pub(super) fn mask(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.pane(material)?.mask.as_ref()
    }

    /// Whether any material binds a facing ramp.
    pub(super) fn any_ramp(&self) -> bool {
        self.panes.iter().flatten().any(|p| p.ramp.is_some())
    }

    /// The facing ramp of this material, bound fourth.
    pub(super) fn ramp(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.pane(material)?.ramp.as_ref()
    }

    /// A window vertex's `(texcoord, texcoord2)`, off the packed `Uv1_Uv2`: the facade's pair and
    /// the mask's. The declaration's own `Uv1` can name the second pair
    /// (`docs/formats/2048-material-params.md`, "The reflective windows").
    pub(super) fn coordinates(
        &self,
        material: Option<usize>,
        submesh: &SubMesh,
        vertex: usize,
    ) -> Option<([f32; 2], [f32; 2])> {
        self.pane(material)?;
        let &[a, b, c, d] = submesh.packed_texcoords.get(vertex)?;
        Some(([a, b], [c, d]))
    }
}

/// The family's weighting, `None` for any other material.
fn mode(material: &Material) -> Option<Mode> {
    let stem = material.name.rsplit(['/', '\\']).next()?;
    let stem = stem.trim_suffix(".rcsmaterial").to_ascii_lowercase();
    match stem.as_str() {
        "glass_2nduv_reflect_glow"
        | "glass_2nduvfor_glow"
        | "pb_glass_2nduv_reflect_specular1_glow" => Some(Mode::Reflective),
        "glass_2uv_rgb_reflect_glow" => Some(Mode::ReflectiveByMask),
        "glasstest" => Some(Mode::Stand),
        _ => None,
    }
}

/// Whether this circuit's own compile of the material samples the sky map at all: the same
/// name ships compiles without it (Sol 2's `glass_2nduv_reflect_glow`).
fn samples_sky(material: &Material, textures: Textures<'_>) -> bool {
    textures(&material.name).is_some_and(|file| {
        oag_rcs::gxp::programs(&file)
            .into_iter()
            .filter_map(|(_, program)| program.ok())
            .any(|p| p.is_fragment() && p.parameter(SKY_SAMPLER).is_some())
    })
}

/// Admits each window material, writing its two entries into `emissive`. `taken` says which
/// materials another family already claimed.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    taken: &[bool],
    emissive: &mut Vec<Described>,
    pictures: &mut Pictures,
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan {
        panes: decoded.materials.iter().map(|_| None).collect(),
    };
    if ps4 {
        return out;
    }
    for (index, material) in decoded.materials.iter().enumerate() {
        let Some(mode) = mode(material) else {
            continue;
        };
        let stand = mode == Mode::Stand;
        // `glass_2nduvfor_glow` compiles to the same program under its own parameter names.
        let named = |hash: u32, other: &str| {
            material
                .sampler(hash)
                .or_else(|| material.sampler(name_hash(other)))
                .filter(|p| !p.is_empty())
        };
        let glow = material
            .param(GLOW_COLOUR)
            .or_else(|| material.param(name_hash("Glow_colour_strength1")))
            .or_else(|| material.param(STAND_REFLECT).filter(|_| stand))
            .and_then(|v| Some([*v.first()?, *v.get(1)?, *v.get(2)?]));
        let ramp = material
            .sampler(STAND_RAMP)
            .filter(|_| stand)
            .and_then(|path| {
                pictures
                    .entry(path.to_string())
                    .or_insert_with(|| decode_picture(path, &mut *textures))
                    .clone()
                    .ok()
            })
            .map(|(ramp, _)| ramp);
        let (picture, mask) = if stand {
            (
                material.sampler(STAND_PICTURE),
                material.sampler(STAND_MULT),
            )
        } else {
            (named(PICTURE, "texture1"), named(MASK, "Texture2_alpha"))
        };
        let bound = picture
            .zip(mask)
            .filter(|_| !stand || ramp.is_some())
            .zip(glow)
            .filter(|_| !taken.get(index).copied().unwrap_or(false))
            .and_then(|((picture, mask), glow)| {
                let entry = pictures
                    .entry(mask.to_string())
                    .or_insert_with(|| decode_picture(mask, &mut *textures));
                let mask = entry.clone().ok()?.0;
                let [pane, gate] = mode.flags();
                let reflection = if samples_sky(material, &mut *textures) {
                    1.0
                } else {
                    0.0
                };
                let layer = if stand {
                    Reflection::FresnelWindow {
                        weight: reflection,
                        mode: [pane, gate],
                    }
                } else {
                    Reflection::Window {
                        weight: reflection,
                        mode: [pane, gate],
                        glow: true,
                        specular_bound: false,
                    }
                };
                let rows = [
                    Described::of(Surface::Lit).reflecting(layer),
                    Described::of(Surface::Constants {
                        tint: glow,
                        offset: 0.0,
                        scale: 0.0,
                    }),
                ];
                let at = emissive.windows(2).position(|w| w == rows).or_else(|| {
                    (emissive.len() + 2 < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                        emissive.extend(rows);
                        emissive.len() - 2
                    })
                })?;
                Some(Pane {
                    slot: u32::try_from(at + 1).ok()?,
                    picture: picture.to_string(),
                    mask: Some(mask),
                    ramp: ramp.clone(),
                })
            });
        let outcome = if bound.is_some() {
            crate::mesh::rcs::census::Outcome::Drawn
        } else {
            crate::mesh::rcs::census::Outcome::NotDrawn
        };
        crate::mesh::rcs::census::claim(index, "vita_window_glass", outcome);
        report.windows_bound += usize::from(bound.is_some());
        report.windows_unread += usize::from(bound.is_none());
        out.panes[index] = bound;
    }
    out
}

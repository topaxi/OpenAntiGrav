//! 2048's holographic billboard, drawn by HD's surface: the Vita programs run HD's combine
//! on the same three samplers (`docs/formats/2048-material-params.md`, "The holographic
//! billboard runs HD's program").
//!
//! The advert rides the diffuse, the scanline texture the second binding and the layer the
//! third; the layer's and the scanlines' coordinates ride the lightmap coordinate and the
//! second pair, as [`super::super::holo_billboard`] lays HD's.

use std::sync::Arc;

use oag_rcs::gxp::holo_billboard::{Billboard, billboard_rates};
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::{self, SubMesh, material::Material};

use super::{Report, picture_memo};
use crate::mesh::ModelTexture;
use crate::mesh::material::{Material as Described, Surface};
use crate::mesh::rcs::Textures;
use crate::mesh::rcs::census::{self, Outcome};

/// The sampler names, advert, scanlines and second layer.
const SAMPLERS: [&str; 3] = ["BillboardDiffuseImage", "smokeTexture", "cellTileTexture"];

/// What one admitted material binds.
struct Board {
    advert: String,
    scanlines: Arc<ModelTexture>,
    layer: Arc<ModelTexture>,
    slot: u32,
}

#[derive(Default)]
pub(super) struct Plan {
    boards: Vec<Option<Board>>,
}

impl Plan {
    fn of(&self, material: Option<usize>) -> Option<&Board> {
        self.boards.get(material?)?.as_ref()
    }

    pub(super) fn any(&self) -> bool {
        self.boards.iter().any(Option::is_some)
    }

    pub(super) fn surface(&self, material: Option<usize>) -> Option<Surface> {
        self.of(material).map(|_| Surface::HoloBillboard)
    }

    /// The vertex bits naming `material`'s glow-table entry; `0` for any other.
    pub(super) fn role(&self, material: Option<usize>) -> u32 {
        self.of(material)
            .map_or(0, |b| b.slot << crate::mesh::slots::MATERIAL_SHIFT)
    }

    pub(super) fn advert(&self, material: Option<usize>) -> Option<&str> {
        self.of(material).map(|b| b.advert.as_str())
    }

    pub(super) fn scanlines(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).map(|b| &b.scanlines)
    }

    pub(super) fn layer(&self, material: Option<usize>) -> Option<&Arc<ModelTexture>> {
        self.of(material).map(|b| &b.layer)
    }

    /// `(diffuse, layer, scanlines)` coordinates of vertex `i`, where `submesh` draws a board.
    pub(super) fn coordinates(&self, submesh: &SubMesh, i: usize) -> Option<[[f32; 2]; 3]> {
        self.of(submesh.material)?;
        let [cell_u, cell_v, u, v] = *submesh.billboard_pairs.get(i)?;
        let &smoke = submesh.smoke_texcoords.get(i)?;
        Some([[u, v], [cell_u, cell_v], smoke])
    }
}

/// The vertex index (1 based) of the two consecutive entries `pair`, shared where a board
/// already made them.
fn pair_slot(emissive: &mut Vec<Described>, pair: &[Described; 2]) -> Option<u32> {
    let at = emissive
        .windows(2)
        .position(|seen| seen == pair)
        .or_else(|| {
            (emissive.len() + 2 < crate::mesh::rcs::EMISSIVE_LIMIT).then(|| {
                emissive.extend(pair.iter().cloned());
                emissive.len() - 2
            })
        })?;
    u32::try_from(at + 1).ok()
}

/// The entry's `[drift, layer scroll, layer scale]`.
fn rates_of(material: &Material, read: Billboard) -> Option<[f32; 3]> {
    let param = |name| material.param(name_hash(name))?.first().copied();
    match read {
        Billboard::Literal(r) => Some([r.drift, r.layer_scroll, 1.0]),
        Billboard::Parameters => Some([
            param("TimeConstant1")?,
            param("scanlineSpeed")?,
            param("scanlineuvscale")?,
        ]),
    }
}

fn sampler(material: &Material, name: &str) -> Option<String> {
    material.sampler(name_hash(name)).map(str::to_string)
}

/// Gives each billboard material its two glow-table entries, in `emissive`. A material
/// whose rates or pictures do not read is counted not drawn. Empty on a PS4 model.
pub(super) fn plan(
    decoded: &psp2::Model,
    ps4: bool,
    emissive: &mut Vec<Described>,
    textures: Textures<'_>,
    report: &mut Report,
) -> Plan {
    let mut out = Plan::default();
    if ps4 {
        return out;
    }
    for (index, material) in decoded.materials.iter().enumerate() {
        out.boards.push(None);
        let Some([advert, scanlines, layer]) = SAMPLERS
            .map(|name| sampler(material, name))
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .and_then(|paths| <[String; 3]>::try_from(paths).ok())
        else {
            continue;
        };
        let rates = textures(&material.name)
            .and_then(|file| billboard_rates(&file))
            .and_then(|read| rates_of(material, read));
        let scanlines = picture_memo::picture(&scanlines, textures, report);
        let layer = picture_memo::picture(&layer, textures, report);
        let (Some(rates), Some(scanlines), Some(layer)) = (rates, scanlines, layer) else {
            census::claim(index, "holo_billboard", Outcome::NotDrawn);
            continue;
        };
        let pair = [
            Described::of(Surface::HoloRates {
                rates,
                single_pair: false,
            }),
            Described::of(Surface::HoloLayer {
                tint: [1.0; 3],
                scan_scale: 1.0,
                layer_v: 1.0,
                alpha_boost: 0.0,
                desaturate: 1.0,
            }),
        ];
        let Some(slot) = pair_slot(emissive, &pair) else {
            census::claim(index, "holo_billboard", Outcome::NotDrawn);
            continue;
        };
        census::claim(index, "holo_billboard", Outcome::Drawn);
        out.boards[index] = Some(Board {
            advert,
            scanlines,
            layer,
            slot,
        });
    }
    out
}

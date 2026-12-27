//! A Wipeout HD circuit's authored spot lights as a built [`super::Model`] carries them
//! (`docs/rendering/hd-spot-lights.md`).

use oag_rcs::rcsmodel::{self, SPOTS_PER_CHUNK, SpotLight};

/// The level of the cookie's chain the renderer keeps, 64 texels square.
pub const COOKIE_SIZE: usize = 64;

/// The most lights one shader table holds; a chunk's index past it is dropped.
pub const MAX_SPOTS: usize = 32;

/// A circuit's spot lights and the cookie they project, one channel, [`COOKIE_SIZE`] square.
#[derive(Debug, Clone)]
pub struct SpotSet {
    pub lights: Vec<SpotLight>,
    pub cookie: Vec<u8>,
    /// The circuit's `Lighting.Spotlight colour scale` and `specular scale`; the registrar's
    /// defaults until the loader has read its `.envsettings`.
    pub colour_scale: [f32; 3],
    pub specular_scale: f32,
}

/// Whether a surface of this `.rcsmaterial` can take a spot light at all. The original draws
/// the mag strip on programs without one, though the material ships them
/// (`docs/rendering/hd-spot-lights.md`, "The mag strip takes none").
#[must_use]
pub fn takes_spots(material: &str) -> bool {
    material.rsplit('/').next() != Some("mageffect08.rcsmaterial")
}

/// [`spot_bound`] of a chunk, or `None` where its material takes no spot light.
pub(crate) fn chunk_bound(model: &rcsmodel::Model, mesh: &rcsmodel::Mesh) -> Option<usize> {
    let takes = model
        .material_of(mesh)
        .is_none_or(|material| takes_spots(&material.name));
    spot_bound(mesh.spot_lights).filter(|_| takes)
}

/// The vertex bound a chunk's listed lights encode, `pack_quake`'s second argument:
/// `(first + 1) + 128 * (second + 1)`, less one. `None` for a chunk that lists none.
#[must_use]
pub fn spot_bound(listed: [Option<u8>; SPOTS_PER_CHUNK]) -> Option<usize> {
    let pair = listed
        .iter()
        .flatten()
        .filter(|&&i| usize::from(i) < MAX_SPOTS)
        .enumerate()
        .fold(0, |pair, (k, &i)| pair | (usize::from(i) + 1) << (7 * k));
    pair.checked_sub(1)
}

/// The set `model_blob` authors, `Ok(None)` for one with no lights.
///
/// # Errors
///
/// A table that will not read, or a cookie that is missing or is not the expected size. The
/// circuit then draws no spot light.
pub(super) fn read(
    model_blob: &[u8],
    textures: super::rcs::Textures<'_>,
) -> Result<Option<SpotSet>, String> {
    let lights = rcsmodel::spot_lights(model_blob).map_err(|e| e.to_string())?;
    let Some(first) = lights.first() else {
        return Ok(None);
    };
    let path = first.cookie.clone();
    let blob = textures(&path).ok_or_else(|| format!("{path}: the cookie is not on the disc"))?;
    let gtf = oag_texture::gtf::Gtf::parse(&blob).map_err(|e| format!("{path}: {e}"))?;
    let texture = gtf
        .only()
        .ok_or_else(|| format!("{path}: holds no texture"))?;
    let level = (0..texture.mip_levels)
        .find(|&l| texture.level_size(l) == (COOKIE_SIZE as u32, COOKIE_SIZE as u32))
        .ok_or_else(|| format!("{path}: no {COOKIE_SIZE}x{COOKIE_SIZE} level"))?;
    let texels = texture
        .level_to_rgba(&blob, level)
        .map_err(|e| format!("{path}: {e}"))?;
    Ok(Some(SpotSet {
        lights,
        cookie: texels.iter().map(|t| t[0]).collect(),
        colour_scale: [2.0; 3],
        specular_scale: 1.0,
    }))
}

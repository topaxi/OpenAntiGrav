//! Overlays an [`oag_texture::ship_skin::Skin`] onto an already-built
//! [`super::Model`]'s texture slots.
//!
//! **What selects a skin for a race is not decided yet**: nothing collects a
//! team's `PI_ModelSkin` paths, and no caller reads an Alternative or
//! Eliminator pick. This is the other
//! half, decoupled from that question: given a skin, put its four blocks
//! where the original's own `Skin_ApplyToModel` would. Nothing here reads a
//! `.dat` off an archive or a `PI_ModelSkin`'s `Unlock`; a caller that has
//! both bytes in hand supplies them.
//!
//! # Matching a block to a slot needs no second parse of the model
//!
//! `ship-skin.md` traces the original matching each block against the last
//! path component of the hull's own texture name, case-insensitively -
//! `\TEXTURE1.TGA` against `texture1.tga`. [`super::build_with_textures`]
//! already keeps exactly that string as [`super::ModelTexture::label`] (the
//! runtime asset path's own last component, the same rule this reads), so
//! matching against the already-built [`super::Model::textures`] needs no
//! second look at the source `.vex` bytes.
//!
//! # The PS2 build swaps one whole atlas instead
//!
//! A PS2 hull has no `\TEXTUREn.TGA` slots; it names one 256x256
//! `ALL_Textures.tga` atlas. The PS2 port's `Skin_SwapAtlasSibling` never reads
//! the `.dat` at all: it maps the skin's file name to a sibling atlas entry
//! beside the hull's own and copies that over the atlas whole. [`is_ps2_atlas`],
//! [`ps2_atlas_path`], [`ps2_atlas_sibling`] and [`apply_ps2_atlas`] are that
//! path. See `docs/ghidra/functions/ps2-pulse-eu/ship-skin.md`.

use std::sync::Arc;

use oag_texture::replacer::{Image, Picture};
use oag_texture::ship_skin;
use oag_texture::skin_picture;
use oag_vex::vex;

use super::{Model, ModelTexture, Texels};

/// A slot's own label, lower-cased, in [`ship_skin::Skin::blocks`] order.
///
/// `ship-skin.md`'s `g_skin_texture_slot_names` table, spelled the way
/// [`super::ModelTexture::label`] holds it: the shipped models spell the
/// runtime path in lower case, and the match is case-insensitive either way.
pub const SLOT_NAMES: [&str; 4] = [
    "texture1.tga",
    "texture2.tga",
    "texture3.tga",
    "texture4.tga",
];

/// Which [`ship_skin::Skin::blocks`] index a texture slot's own label takes,
/// if any.
///
/// Public because the size check a *caller* wants needs the same pairing this
/// module already does: a skin file declares no dimensions at all, so whether
/// a block matches the slot it lands in is only answerable by holding the two
/// side by side, and doing that positionally over a model's slot list pairs
/// the wrong ones on any hull that skips a slot.
#[must_use]
pub fn slot_of(label: &str) -> Option<usize> {
    SLOT_NAMES
        .iter()
        .position(|name| label.eq_ignore_ascii_case(name))
}

/// Replaces every texture slot of `hull` that `skin` names, in place.
///
/// Returns how many of `hull`'s slots were replaced, `0..=4`. `file` is the entry `skin` was
/// read as. A caller that
/// gets `0` back has been handed a skin file for a different hull, or a hull
/// with no `\TEXTUREn.TGA`-named slots at all - the front-end preview model
/// is the latter case, since it references only `texture1`..`texture3` and
/// so never matches block 4. Neither is treated as an error here: which
/// outcome is worth reporting is a caller decision, the same way a missing
/// hull or a missing sibling file already is in `crate::mesh` and
/// `oag_game::livery`.
///
/// **Only the stored fourth block, never the composite.** `ship-skin.md`
/// records that the original composes a distinct 64x64 atlas out of blocks
/// 1-3 when the applier's own flag argument is zero, and leaves its top-right
/// quadrant as uninitialised stack. Reproducing that is deliberately out of
/// scope - see the module docs on both this file and `ship_skin.rs` - so this
/// always uploads block 4 itself, the same as the applier's non-zero-flag
/// path.
pub fn apply(hull: &mut Model, skin: &ship_skin::Skin, file: &str) -> usize {
    let mut applied = 0;
    for slot in &mut hull.textures {
        let Some(existing) = slot else { continue };
        let Some(index) = slot_of(&existing.label) else {
            continue;
        };
        let block = &skin.blocks[index];
        let disc = (block.width as u32, block.height as u32);
        let label = existing.label.clone();
        // A mod names a block by the file and its place in it, from 1.
        let picture = Picture::path(file).block(index as u8 + 1);
        let mut texture = match oag_texture::replacer::skin(&picture, block) {
            Some(image) => ModelTexture::replaced(
                label,
                &image,
                disc,
                authored_levels(existing, disc.0),
                matches!(existing.texels, Texels::Chain(_)),
            ),
            None => ModelTexture::rgba8(label, disc.0, disc.1, block.to_rgba(), None),
        };
        texture.lod_code = rescaled(existing.lod_code, existing.width, texture.width);
        *slot = Some(Arc::new(texture));
        applied += 1;
    }
    repose(hull);
    applied
}

/// The texture slots of `hull` a player's picture paints under
/// [`oag_title`'s name-order sheet](../../../../docs/gameplay/player-skins.md): every one that is
/// no environment map, glow or far-hull texture, grouped by name and sorted by it without regard
/// to case, at most four.
#[must_use]
pub fn paintable(hull: &Model) -> Vec<(String, Vec<usize>)> {
    let mut named: std::collections::BTreeMap<String, Vec<usize>> = Default::default();
    for (index, slot) in hull.textures.iter().enumerate() {
        let Some(slot) = slot else { continue };
        let name = slot.label.to_ascii_lowercase();
        if ["env", "glow", "lod"].iter().any(|not| name.contains(not)) {
            continue;
        }
        named.entry(name).or_default().push(index);
    }
    named.into_iter().take(4).collect()
}

/// A slot's size as the disc holds it: no Pure hull texture is over 128, so a larger one is a
/// texture pack's multiple.
#[must_use]
pub fn disc_size(slot: &ModelTexture) -> (u32, u32) {
    let (mut width, mut height) = (slot.width, slot.height);
    while width > 128 || height > 128 {
        (width, height) = ((width / 2).max(1), (height / 2).max(1));
    }
    (width, height)
}

/// Puts `picture`'s quarters on the [`paintable`] textures of `hull`, in place, keeping each
/// texture's own alpha (the hull's shine weight). Returns how many textures were painted.
pub fn apply_quarters(hull: &mut Model, picture: &skin_picture::Picture) -> usize {
    let mut applied = 0;
    for (quarter, (_, slots)) in paintable(hull).into_iter().enumerate() {
        let mut painted = false;
        for index in slots {
            let Some(existing) = &hull.textures[index] else {
                continue;
            };
            let disc = disc_size(existing);
            let mut image = picture.quarter(quarter, disc.0, disc.1);
            if let Some(base) = base_level(existing) {
                keep_alpha(&mut image, &base);
            }
            let mut texture = ModelTexture::replaced(
                existing.label.clone(),
                &image,
                disc,
                authored_levels(existing, disc.0),
                matches!(existing.texels, Texels::Chain(_)),
            );
            texture.lod_code = rescaled(existing.lod_code, existing.width, texture.width);
            hull.textures[index] = Some(Arc::new(texture));
            painted = true;
        }
        applied += usize::from(painted);
    }
    repose(hull);
    applied
}

/// `image`'s alpha taken from `from`, sampled to `image`'s size.
fn keep_alpha(image: &mut Image, from: &Image) {
    for y in 0..image.height {
        for x in 0..image.width {
            let at = (y * from.height / image.height) * from.width + x * from.width / image.width;
            let to = (y * image.width + x) as usize * 4;
            image.rgba[to + 3] = from.rgba[at as usize * 4 + 3];
        }
    }
}

/// The codes of the vertices, after a slot's picture changed size.
fn repose(hull: &mut Model) {
    // The vertices carry the code of the picture they were built under, which a texture pack
    // may have drawn several times the skin's width.
    crate::mesh::assign_lod_codes(
        &hull.textures,
        &hull.indices,
        &mut hull.vertices,
        hull.draws
            .iter()
            .chain(&hull.alpha_tested_draws)
            .chain(&hull.transparent_draws),
    );
}

/// Puts a player's three textures on `hull`'s `texture1`..`texture3` slots and the original's
/// quarter atlas of them on `texture4` ([`skin_picture::quarter_atlas`]), in place. Returns how
/// many slots were replaced.
pub fn apply_picture(hull: &mut Model, textures: &[Image; 3]) -> usize {
    let mut applied = 0;
    for slot in &mut hull.textures {
        let Some(existing) = slot else { continue };
        let Some(index) = slot_of(&existing.label) else {
            continue;
        };
        let (image, disc) = match textures.get(index) {
            Some(image) => (image.clone(), (128, 128)),
            None => {
                let Some(base) = base_level(existing) else {
                    continue;
                };
                (skin_picture::quarter_atlas(textures, &base), (64, 64))
            }
        };
        let mut texture = ModelTexture::replaced(
            existing.label.clone(),
            &image,
            disc,
            authored_levels(existing, disc.0),
            matches!(existing.texels, Texels::Chain(_)),
        );
        texture.lod_code = rescaled(existing.lod_code, existing.width, texture.width);
        *slot = Some(Arc::new(texture));
        applied += 1;
    }
    repose(hull);
    applied
}

/// [`apply_picture`] for a PS2 hull's one atlas: each texture into its quadrant of the atlas,
/// whose other pixels stay the hull's own. Returns how many atlas slots were replaced.
pub fn apply_picture_ps2(hull: &mut Model, textures: &[Image; 3], order: [(u8, u8); 3]) -> usize {
    let tile = textures[0].width;
    let Some((disc, base)) = hull
        .textures
        .iter()
        .flatten()
        .filter(|slot| is_ps2_atlas(&slot.label))
        .find_map(|slot| Some(((slot.width, slot.height), base_level(slot)?)))
    else {
        return 0;
    };
    let mut atlas = skin_picture::resized(&base, tile * 2);
    for (texture, (column, row)) in textures.iter().zip(order) {
        skin_picture::paste(
            &mut atlas,
            texture,
            (u32::from(column) * tile, u32::from(row) * tile),
        );
    }
    apply_ps2_atlas_replaced(hull, disc, &atlas)
}

/// The base level of a slot that holds it as RGBA.
#[must_use]
pub fn base_level(slot: &ModelTexture) -> Option<Image> {
    let rgba = match &slot.texels {
        Texels::Rgba8(rgba) => rgba,
        Texels::Chain(levels) | Texels::Authored(levels) => levels.first()?,
        _ => return None,
    };
    Some(Image {
        width: slot.width,
        height: slot.height,
        rgba: rgba.clone(),
    })
}

/// The levels the disc's own texture declares, behind a slot that a texture pack may have
/// drawn `disc_width` times over, with the levels that scale added.
fn authored_levels(slot: &ModelTexture, disc_width: u32) -> u8 {
    let held = match &slot.texels {
        Texels::Chain(levels) => levels.len() as u32,
        _ => slot.mip_count.unwrap_or(1),
    };
    let added = (slot.width / disc_width.max(1)).max(1).ilog2();
    u8::try_from(held.saturating_sub(added).max(1)).unwrap_or(u8::MAX)
}

/// A [`ModelTexture::lod_code`] for a picture `to` texels wide in place of one `from` wide.
/// The two codes that carry no bias (the flat law's and the game's exact zero) stay.
fn rescaled(code: f32, from: u32, to: u32) -> f32 {
    if code <= 0.0 {
        return code;
    }
    code + to.max(1).ilog2() as f32 - from.max(1).ilog2() as f32
}

/// The two spellings of a PS2 hull's one paintable atlas that
/// `Skin_SwapAtlasSibling` (`0x001dfb70` in `SCES_547.48`) matches, as a
/// file name. Feisar authors the second; the other eleven teams the first.
/// See `docs/ghidra/functions/ps2-pulse-eu/ship-skin.md`.
pub const PS2_ATLAS_NAMES: [&str; 2] = ["all_textures.tga", "textures_all.tga"];

/// Whether a texture slot's own label is a PS2 hull's paintable atlas.
/// Case-insensitive: the original upper-cases the name before it matches, and
/// the disc spells it three different ways.
#[must_use]
pub fn is_ps2_atlas(label: &str) -> bool {
    PS2_ATLAS_NAMES
        .iter()
        .any(|name| label.eq_ignore_ascii_case(name))
}

/// The declared runtime path of `data`'s PS2 atlas `Texture` node, if the
/// model has one - `Data\Ships\<Team>\Textures\ALL_Textures.tga` and its
/// spellings. The directory [`ps2_atlas_sibling`] builds in comes from here,
/// because that is where the original takes it from: the node's own name.
#[must_use]
pub fn ps2_atlas_path(data: &[u8]) -> Option<String> {
    let classes = vex::classes_of(data).ok()?;
    let texture = classes.texture?;
    let nodes = vex::nodes(data).ok()?;
    nodes
        .iter()
        .filter(|node| node.class_id == texture)
        .filter_map(|node| vex::texture_asset_path(data.get(node.payload())?))
        .find(|path| is_ps2_atlas(path.rsplit(['/', '\\']).next().unwrap_or(path)))
}

/// The sibling atlas a PS2 skin file names, built the way
/// `Skin_SwapAtlasSibling` builds it, with the `.mip` extension the original
/// appends (its `Texture_FindOrLoad` then rewrites that to `.pct`).
///
/// Only the skin's **file name** is consulted, never its bytes:
/// `ship_alt.dat` gives `<dir>\livery.mip`, `ship_eliminator.dat`
/// `<dir>\<stem>_eliminator.mip`, and `ship.dat` `<dir>\<stem>2.mip`. Any other
/// name is `None`, the original's own no-op. `atlas_path` is the atlas node's
/// declared path, see [`ps2_atlas_path`].
#[must_use]
pub fn ps2_atlas_sibling(atlas_path: &str, skin_entry: &str) -> Option<String> {
    let skin_file = skin_entry.rsplit(['/', '\\']).next().unwrap_or(skin_entry);
    let (dir, atlas_file) = atlas_path.rsplit_once(['/', '\\'])?;
    let stem = atlas_file
        .rsplit_once('.')
        .map_or(atlas_file, |(stem, _)| stem);
    let file = if skin_file.eq_ignore_ascii_case("ship_alt.dat") {
        "livery".to_string()
    } else if skin_file.eq_ignore_ascii_case("ship_eliminator.dat") {
        format!("{stem}_eliminator")
    } else if skin_file.eq_ignore_ascii_case("ship.dat") {
        format!("{stem}2")
    } else {
        return None;
    };
    Some(format!(r"{dir}\{file}.mip"))
}

/// Replaces every PS2 atlas slot of `hull` with `atlas`, whole, in place -
/// the original's `memcpy` of the sibling's image over the hull atlas's own.
/// Returns how many slots were replaced. A sibling whose size differs from the
/// slot it would land in is refused: the original copies the *hull* atlas's
/// length, which only means anything when the two are the same shape, and
/// every shipped sibling is.
pub fn apply_ps2_atlas(hull: &mut Model, width: u32, height: u32, rgba: &[u8]) -> usize {
    let mut applied = 0;
    for slot in &mut hull.textures {
        let Some(existing) = slot else { continue };
        if !is_ps2_atlas(&existing.label) || existing.width != width || existing.height != height {
            continue;
        }
        // The slot's own level cap: a PS2 hull atlas samples its base alone.
        *slot = Some(Arc::new(ModelTexture::rgba8(
            existing.label.clone(),
            width,
            height,
            rgba.to_vec(),
            existing.mip_count,
        )));
        applied += 1;
    }
    applied
}

/// [`apply_ps2_atlas`] for a sibling the texture pack replaces: `image` is
/// the pack's picture for a sibling the disc keeps at `disc` size. A slot takes
/// it when the slot is that size or a whole multiple of it in both axes (the
/// hull's own atlas may itself have been replaced, at any scale), so a pack
/// that paints both lands whole. The slot keeps its level cap, plus the levels
/// the scale adds.
pub fn apply_ps2_atlas_replaced(
    hull: &mut Model,
    disc: (u32, u32),
    image: &oag_texture::replacer::Image,
) -> usize {
    let mut applied = 0;
    for slot in &mut hull.textures {
        let Some(existing) = slot else { continue };
        if !is_ps2_atlas(&existing.label) || disc.0 == 0 || existing.width % disc.0 != 0 {
            continue;
        }
        let factor = existing.width / disc.0;
        if existing.height != disc.1 * factor {
            continue;
        }
        let base = existing
            .mip_count
            .unwrap_or(1)
            .saturating_sub(factor.ilog2())
            .max(1);
        let levels = u8::try_from(base).unwrap_or(u8::MAX);
        *slot = Some(Arc::new(ModelTexture::replaced(
            existing.label.clone(),
            image,
            disc,
            levels,
            false,
        )));
        applied += 1;
    }
    applied
}

#[cfg(test)]
mod tests;

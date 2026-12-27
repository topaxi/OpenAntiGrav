//! Binds each draw of a built 2048 or Omega model to its material's pictures.

use super::*;
use crate::mesh::rcs::picture_tint::tinted;
use oag_display::scene_store::SceneStore;

/// The readings whose bindings ride beside a draw's picture.
pub(super) type Plans<'a> = (
    &'a glow::Plan,
    &'a twin_blend::Plan,
    &'a normal_map::Plan,
    &'a emissive_add::Plan,
    &'a tarmac::Plan,
    &'a chevron::Plan,
    &'a fragment_clock::Plan,
    &'a vertex_blend::Plan,
    &'a snow::Plan,
    &'a zone_lights::Plan,
    &'a nova_phong::Plan,
    &'a super::water::Plan,
    &'a holo_billboard::Plan,
    &'a light_cone::Plan,
    &'a window_glass::Plan,
);

/// Binds each draw to its own submesh's material's texture.
///
/// **One decode per distinct material, not per draw.** Altima's circuit has
/// 2,800 submeshes over 527 materials and its materials share `.gxt` files
/// between them, so decoding per draw would decode the same texture hundreds
/// of times; the cache is keyed by material index and every miss is decoded
/// once. A material whose texture does not resolve caches the miss too, so a
/// missing archive entry costs one lookup rather than one per submesh.
pub(super) fn bind_textures(
    decoded: &psp2::Model,
    (
        glow,
        twin,
        normals,
        emissive_add,
        tarmac,
        chevron,
        clocked,
        blend,
        snow,
        cells,
        phong,
        sea,
        holo,
        cones,
        panes,
    ): Plans<'_>,
    mut diffuses: Pictures,
    model: &mut Model,
    report: &mut Report,
    textures: Textures<'_>,
    ps4: bool,
) {
    // `build` pushes exactly one draw per submesh, in order, which is what
    // makes this zip a binding rather than an off-by-one waiting to happen -
    // and a misbound draw would paint a submesh with its neighbour's texture,
    // the one outcome `psp2::parse` already refuses to allow.
    debug_assert_eq!(model.draws.len(), decoded.submeshes.len());
    let mut cache: Vec<Option<Result<usize, Unbound>>> = vec![None; decoded.materials.len()];
    // A material file's programs say which of its samplers feed only the
    // lighting; read once per distinct file.
    let mut rules: std::collections::HashMap<&str, Option<LightingRule>> =
        std::collections::HashMap::new();
    // A lightmap is shared by however many materials name the same file, and a
    // 2,048-square atlas is 16 MiB decoded, so decode each path once.
    let mut atlases: std::collections::HashMap<&str, Option<std::sync::Arc<ModelTexture>>> =
        std::collections::HashMap::new();
    // `diffuses` decodes each `.gxt` once however many materials name it. Each
    // slot still gets its own entry, so a lightmap stays positionally beside
    // its diffuse.
    // One alpha-times-constant picture per (map, constant).
    type AlphaKey<'p> = (&'p str, [u32; 3]);
    // The pictures a tinted material names, with their texels: one of them may also be drawn plain,
    // or under another tint.
    let mut tint_sources: std::collections::HashMap<&str, Option<Source>> = decoded
        .materials
        .iter()
        .filter(|m| !ps4 && vita_picture_tint(m).is_some())
        .flat_map(|m| m.samplers.iter().map(|(_, path)| (path.as_str(), None)))
        .collect();
    let mut tinted_pictures: std::collections::HashMap<(String, [u32; 3]), Option<super::Decoded>> =
        std::collections::HashMap::new();
    let mut alpha_pictures: std::collections::HashMap<
        AlphaKey<'_>,
        Option<std::sync::Arc<ModelTexture>>,
    > = std::collections::HashMap::new();
    for (draw, submesh) in model.draws.iter_mut().zip(&decoded.submeshes) {
        let Some(index) = submesh.material else {
            continue;
        };
        let Some(slot) = cache.get_mut(index) else {
            continue;
        };
        let resolved = *slot.get_or_insert_with(|| {
            let layer = glow.layers.get(index).and_then(Option::as_ref);
            let twin_here = twin.of(Some(index));
            let material = &decoded.materials[index];
            let rule = lighting_rule(material, ps4, &mut rules, &mut *textures);
            let refused: Vec<u32> = rule.as_ref().map_or_else(Vec::new, |r| r.refused.clone());
            let path = match layer {
                _ if panes.picture(Some(index)).is_some() => panes.picture(Some(index)),
                _ if twin_here.is_some() => twin_here.map(|t| t.first.as_str()),
                _ if cones.of(Some(index)).is_some() => {
                    cones.of(Some(index)).map(|c| c.ramp.as_str())
                }
                _ if refraction::is_pictureless(material) => None,
                Some(layer) => Some(layer.diffuse.as_str()),
                None => holo
                    .advert(Some(index))
                    .or_else(|| clocked.picture(Some(index)))
                    .or_else(|| emissive_add.colour(Some(index)))
                    .or_else(|| blend.first(Some(index)))
                    .or_else(|| nova_phong::colour(material))
                    .or_else(|| alpha_emissive::specular_picture(material).map(|s| s.picture))
                    .or_else(|| {
                        let mut not_pictures = refused.clone();
                        if crate::mesh::rcs::skin::NITRO_FAMILIES
                            .contains(&lighting_only::family(material).as_str())
                        {
                            not_pictures.extend(crate::mesh::rcs::skin::NITRO_LOOKUPS);
                        }
                        material.diffuse_texture_without(&not_pictures)
                    }),
            };
            let refused_here = layer.is_none()
                && material
                    .samplers
                    .iter()
                    .any(|(hash, _)| refused.contains(hash));
            report.lighting_only_materials += usize::from(refused_here && path.is_none());
            let alpha = (layer.is_none() && twin_here.is_none())
                .then(|| alpha_product::source(material))
                .flatten()
                .and_then(|(map, colour)| {
                    alpha_pictures
                        .entry((map, colour.map(f32::to_bits)))
                        .or_insert_with(|| {
                            let (texture, _) = colour_form(map, &mut *textures)?;
                            let picture = alpha_product::picture(&texture, colour)?;
                            Some(std::sync::Arc::new(crate::mesh::texture_offer::offer(
                                picture,
                            )))
                        })
                        .clone()
                });
            report.alpha_product_materials += usize::from(alpha.is_some());
            if alpha.is_some() {
                crate::mesh::rcs::census::claim(
                    index,
                    "alpha_product",
                    crate::mesh::rcs::census::Outcome::Drawn,
                );
            }
            // Baked from the file's own texels, before the plain picture is read: a race load hands
            // that one to the GPU as it is decoded, with no texels left in it to multiply.
            let tinted_picture = (!ps4)
                .then(|| vita_picture_tint(&decoded.materials[index]))
                .flatten()
                .zip(path)
                .and_then(|(tint, path)| {
                    tinted_pictures
                        .entry((path.to_string(), tint.map(f32::to_bits)))
                        .or_insert_with(|| {
                            let (map, form) = tint_source(&mut tint_sources, path, &mut *textures)?;
                            let baked = tinted(&map, tint, SceneStore::Squared)?;
                            Some((std::sync::Arc::new(baked), form))
                        })
                        .clone()
                });
            if tinted_picture.is_some() {
                crate::mesh::rcs::census::claim(
                    index,
                    "picture_tint",
                    crate::mesh::rcs::census::Outcome::Drawn,
                );
            }
            let (texture, form) = match (tinted_picture.or(alpha.map(|p| (p, None))), path) {
                (Some(found), _) => found,
                (None, Some(path)) => {
                    let entry =
                        diffuses.entry(path.to_string()).or_insert_with(|| {
                            match tint_source(&mut tint_sources, path, &mut *textures) {
                                Some((map, form)) => Ok((
                                    std::sync::Arc::new(crate::mesh::texture_offer::offer(map)),
                                    form,
                                )),
                                None => decode_picture(path, &mut *textures),
                            }
                        });
                    match entry.clone() {
                        Ok(found) => found,
                        Err(why) => {
                            log::trace!(
                                "psp2 material {index} ({}) unbound ({why:?}): {path}",
                                material.name
                            );
                            return Err(why);
                        }
                    }
                }
                (None, None) => {
                    let lighting_colour = refused_here
                        .then(|| constant_colour(material, rule.as_ref()?.colour?))
                        .flatten();
                    if let Some(colour) = lighting_colour {
                        report.constant_colour_materials += 1;
                        report.inherited_lighting_only +=
                            usize::from(rule.as_ref().is_some_and(|r| r.inherited));
                        (std::sync::Arc::new(colour), None)
                    } else if let Some(colour) = if ps4 {
                        flat_constant::diffuse(material)
                    } else {
                        flat_constant::vita_diffuse(material)
                    } {
                        report.constant_diffuse_materials += 1;
                        (std::sync::Arc::new(colour), None)
                    } else {
                        let why = unbound_without_picture(material, refused_here);
                        log::trace!("psp2 material {index} unbound ({why:?}): {}", material.name);
                        return Err(why);
                    }
                }
            };
            let path = path.unwrap_or("constant colour");
            if let Some(form) = form {
                report.gnf.record(form);
            }
            let at = model.textures.len();
            model.textures.push(Some(texture));
            // The material's render-state word, positionally beside its
            // texture as `Model::material_state` is defined (bit 4 culls).
            debug_assert_eq!(model.material_state.len(), at);
            model
                .material_state
                .push(material.state.map_or(0, u32::from));
            // Positionally beside the diffuse, as `Model::lightmaps` is
            // defined; left empty for a model no material of which names one,
            // which is every Vita model.
            if twin.any()
                || normals.any()
                || emissive_add.any()
                || blend.any()
                || clocked.any()
                || holo.any()
                || panes.any()
            {
                debug_assert_eq!(model.pad_masks.len(), at);
                model.pad_masks.push(
                    twin_here
                        .map(|t| t.wipe.clone())
                        .or_else(|| emissive_add.mask(Some(index)).cloned())
                        .or_else(|| normals.of(Some(index)).cloned())
                        .or_else(|| clocked.third(Some(index)).cloned())
                        .or_else(|| blend.second(Some(index)).cloned())
                        .or_else(|| holo.layer(Some(index)).cloned())
                        .or_else(|| panes.mask(Some(index)).cloned()),
                );
            }
            if tarmac.any() || chevron.any() || snow.any() || clocked.any_high() {
                let layers = tarmac.of(Some(index));
                let pulse = chevron.of(Some(index));
                debug_assert_eq!(model.fifth_maps.len(), at);
                model.fifth_maps.push(
                    layers
                        .and_then(|l| l.fifth.clone())
                        .or_else(|| pulse.map(|p| p.emask.clone()))
                        .or_else(|| snow.large(Some(index)))
                        .or_else(|| clocked.fifth(Some(index)).cloned()),
                );
                debug_assert_eq!(model.sixth_maps.len(), at);
                model.sixth_maps.push(
                    layers
                        .and_then(|l| l.sixth.clone())
                        .or_else(|| pulse.map(|p| p.wave.clone()))
                        .or_else(|| clocked.sixth(Some(index)).cloned()),
                );
            }
            if twin.any()
                || tarmac.any()
                || snow.any()
                || clocked.any()
                || cells.any()
                || phong.any_fourth()
                || sea.any_gradient()
                || panes.any_ramp()
            {
                debug_assert_eq!(model.wave_maps.len(), at);
                model.wave_maps.push(
                    twin_here
                        .and_then(|t| t.bars.clone())
                        .or_else(|| tarmac.of(Some(index)).and_then(|l| l.emissive.clone()))
                        .or_else(|| snow.small(Some(index)))
                        .or_else(|| clocked.fourth(Some(index)).cloned())
                        .or_else(|| cells.mask(Some(index)).cloned())
                        .or_else(|| phong.fourth(Some(index)).cloned())
                        .or_else(|| sea.gradient(Some(index)).cloned())
                        .or_else(|| panes.ramp(Some(index)).cloned()),
                );
            }
            if glow.has_layers()
                || twin.any()
                || clocked.any_second()
                || holo.any()
                || cones.any()
                || decoded.materials.iter().any(|m| m.lightmap.is_some())
            {
                debug_assert_eq!(model.lightmaps.len(), at);
                let atlas = twin_here
                    .map(|t| t.second.clone())
                    .or_else(|| layer.map(|l| l.texture.clone()))
                    .or_else(|| clocked.second(Some(index)).cloned())
                    .or_else(|| holo.scanlines(Some(index)).cloned())
                    .or_else(|| {
                        cones
                            .of(Some(index))
                            .and_then(|c| picture_memo::picture(&c.noise, textures, report))
                    })
                    .or_else(|| {
                        decoded.materials[index]
                            .lightmap
                            .as_deref()
                            .and_then(|lmap| {
                                let entry = atlases.entry(lmap).or_insert_with(|| {
                                    let atlas = picture_memo::picture(lmap, textures, report);
                                    report.lightmaps += usize::from(atlas.is_some());
                                    report.lightmap_misses += usize::from(atlas.is_none());
                                    atlas
                                });
                                entry.clone()
                            })
                    });
                model.lightmaps.push(atlas);
            }
            if report.diffuse_texture.is_none() {
                report.diffuse_texture = Some(path.to_string());
            }
            report.textures += 1;
            Ok(at)
        });
        match resolved {
            Ok(at) => {
                draw.texture = Some(at);
                report.textured_draws += 1;
            }
            Err(why) => {
                report.unresolved_draws += 1;
                report.unbound.count(why);
            }
        }
    }
}

/// The families whose Vita fragment program multiplies its squared tap by a colour parameter, and
/// the parameter's name (`docs/formats/rcsmaterial.md`, "The one-pair sign's colour, and the other
/// still surfaces"; `docs/formats/2048-material-params.md`, "A picture times its colour").
const VITA_PICTURE_TINT: &[(&str, &str)] = &[
    ("cf_uvanim_emssive_glowtint", "GlowTint"),
    ("cf_uvanim_emssive_glowtint_alpha", "GlowTint"),
    ("fc06_lambert_simple_coltint", "ColourTint"),
    ("lambert_coltint", "ColourTint"),
    ("diffuse_colourtint", "ColourTint"),
    ("uvanim_diffuse_emissive_coltint", "Diffusecolourtint"),
    ("uvanim_diffuse_emissive_coltint_bloom", "Diffusecolourtint"),
];

/// A decoded picture that still has its texels, and its form.
type Source = (ModelTexture, Option<GnfForm>);

/// The picture at `path` with its texels, read once, where `sources` holds the path at all.
fn tint_source(
    sources: &mut std::collections::HashMap<&str, Option<Source>>,
    path: &str,
    textures: Textures<'_>,
) -> Option<Source> {
    let source = sources.get_mut(path)?;
    if source.is_none() {
        *source = colour_form(path, textures);
    }
    source.clone()
}

/// The colour a Vita material's picture is multiplied by, or `None` where it is `1` or the
/// family is not one that multiplies.
fn vita_picture_tint(material: &oag_rcs::rcsmodel::psp2::material::Material) -> Option<[f32; 3]> {
    let family = lighting_only::family(material);
    let name = VITA_PICTURE_TINT
        .iter()
        .find_map(|&(file, name)| (file == family).then_some(name))?;
    let value = material.param(oag_rcs::rcsmaterial::name_hash(name))?;
    let tint = [*value.first()?, *value.get(1)?, *value.get(2)?];
    (tint != [1.0; 3]).then_some(tint)
}

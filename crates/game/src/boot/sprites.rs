//! The front end's sprite sheet: every image the screens name, plus the ones
//! the executable draws on its own, and the menu blocks' art read off it.
//!
//! Its own file rather than a stretch of `boot.rs`, for the reason
//! `provenance.rs` and `images.rs` already give: that file is baselined by
//! `scripts/check-file-size.py` and may shrink but not grow, and the menu
//! blocks arrived as a net addition. The sprite loading moved with them
//! because [`block_art`] reads what [`load`] produced and the two are one
//! subject.

use super::Screens;

/// The menu blocks' decoded art, for a title that has blocks.
///
/// The nine-patch is required - no frame, no boxes, and the report says so
/// rather than the menu quietly going back to bare text. The two marks are
/// each optional on their own: a strip with no underline mark, or rows with
/// no arrows, is a missing sprite and not a missing idiom.
///
/// **The style is the served page's colour.** `FrontEnd_IsFuryStyle` reads a
/// byte whose writer is unread (`menu-blocks.md`), so what stands in for it
/// is the one thing the two styles' archives disagree on that this build
/// already resolves: `DATA00` clears its front end to black and `DATA06` to
/// white, and every other `HD_*` global follows the same split. A black page
/// is the Fury style. Reported, so a menu drawn in the wrong style is a line
/// in the boot log.
pub(super) fn block_art(
    blocks: Option<oag_title::MenuBlocks>,
    sprites: &oag_hud::sprite::Sheet,
    screens: &Screens,
    report: &mut Vec<String>,
) -> Option<oag_ui::menu::block::BlockArt> {
    let blocks = blocks?;
    let Some(frame) = sprites.get(blocks.frame_texture) else {
        report.push(format!(
            "menu blocks: {} did not decode, so entries draw with no box",
            blocks.frame_texture
        ));
        return None;
    };
    let (u, v) = oag_ui::menu::block::FILL_SWATCH_UV;
    let (su, sv) = oag_ui::menu::block::SOLID_SWATCH_UV;
    let (Some(fill_alpha), Some(solid_alpha)) = (
        sprites.alpha_at(frame, u, v),
        sprites.alpha_at(frame, su, sv),
    ) else {
        report.push(format!(
            "menu blocks: {}'s fill swatch is outside the sheet, so entries draw with no box",
            blocks.frame_texture
        ));
        return None;
    };
    let fury = fury_style(screens);
    let cursor = sprites.get(blocks.cursor_texture);
    let arrow = sprites.get(blocks.arrow_texture);
    let marker = sprites.get(blocks.unselectable_arrow_texture);
    if marker.is_none() {
        report.push(format!(
            "menu blocks: {} did not decode, so unselectable blocks carry no marker",
            blocks.unselectable_arrow_texture
        ));
    }
    report.push(format!(
        "menu blocks: {} style, fill swatch alpha {fill_alpha:.3} then {solid_alpha:.3}, underline {}, arrows {}",
        if fury { "Fury" } else { "HD" },
        if cursor.is_some() {
            "decoded"
        } else {
            "missing"
        },
        if arrow.is_some() {
            "decoded"
        } else {
            "missing"
        },
    ));
    Some(oag_ui::menu::block::BlockArt {
        frame,
        fill_alpha,
        solid_alpha,
        cursor,
        arrow,
        marker,
        fury,
    })
}

/// Whether the served front end is the Fury style - see [`block_art`] for the
/// rule and why it stands in for `FrontEnd_IsFuryStyle`. Read by the menu
/// backdrop's loader too, since it is the same byte both widgets check.
pub(super) fn fury_style(screens: &Screens) -> bool {
    screens.global_is_dark("HD_BG")
}

/// Decodes every image the screens name.
///
/// The names come from the screens rather than from a list here, so a screen
/// that gains an `Image` gains its texture without this function changing.
///
/// **Every archive the source has is searched, `FE.wad` first, and both parts of
/// that matter.** `pulse_logo.mip` is in `FE.wad` *and* `Data.wad` at the same
/// size, which makes `FE.wad` look sufficient; `gameshare_backdrop.mip` is in
/// `Data.wad` only, which proves it is not. The order is deliberate and is
/// therefore written here rather than taken from
/// [`oag_assets::Archives::read_name`], which searches the *bulk* archive
/// first because that is the right default for a race: same size is not same
/// bytes, and a front-end image should come off the front end's own archive.
///
/// `extra` is for the images a screen never names because the executable
/// draws them on its own - the menu blocks' nine-patch and its two marks on
/// HD. They go through the same lookup and the same report line, so one of
/// them missing from the served archives reads exactly like a screen's own
/// image missing.
pub(super) fn load(
    archives: &mut oag_assets::Archives,
    sources: &[&Screens],
    extra: &[&str],
    front_end: &oag_title::FrontEnd,
    report: &mut Vec<String>,
) -> oag_hud::sprite::Sheet {
    let mut srcs: Vec<String> = Vec::new();
    for screen in sources.iter().flat_map(|screens| &screens.screens) {
        // A `TouchButton`'s icon is an image the screen names the same way
        // an `Image` does - 2048's grids are drawn off them.
        let icons = screen
            .touch_buttons
            .iter()
            .filter_map(|button| button.src.as_ref());
        for src in screen.images.iter().map(|image| &image.src).chain(icons) {
            if !srcs.contains(src) {
                srcs.push(src.clone());
            }
        }
    }
    for src in extra {
        if !srcs.iter().any(|known| known == src) {
            srcs.push((*src).to_string());
        }
    }

    let bottom_up = front_end.bottom_up_gnf;
    let lattice_atlas = front_end.touch.as_ref().map(|touch| touch.canvas_texture);
    if srcs.is_empty() && lattice_atlas.is_none() {
        return oag_hud::sprite::Sheet::default();
    }

    let mut blobs: Vec<(String, Vec<u8>)> = Vec::new();
    let mut reversed: Vec<oag_hud::sprite::DecodedImage> = Vec::new();
    for src in &srcs {
        match read_front_end_texture(archives, src) {
            Ok((held, blob)) if is_gnf(&held) && is_bottom_up(src, bottom_up) => {
                match gnf_refusal(&held, src, &blob) {
                    Some(reason) => report.push(reason),
                    None => match bottom_up_rows(src, &blob) {
                        Some(image) => reversed.push(image),
                        None => report.push(format!("image {src}: .gnf rows would not reverse")),
                    },
                }
            }
            Ok((held, blob)) => match gnf_refusal(&held, src, &blob) {
                Some(reason) => report.push(reason),
                None => blobs.push((src.clone(), blob)),
            },
            Err(e) => report.push(format!("image {src}: {e}")),
        }
    }

    if let Some(atlas) = lattice_atlas {
        let cards = front_end
            .touch
            .as_ref()
            .and_then(|touch| {
                sources
                    .iter()
                    .find_map(|screens| screens.by_name(touch.canvas_screen))
            })
            .map(|screen| oag_ui::frontend::canvas_cells::season_cards(&screen.canvas_labels))
            .unwrap_or_default();
        let shapes = front_end
            .touch
            .as_ref()
            .map_or(&[][..], |touch| touch.canvas_shapes);
        reversed.extend(canvas_pictures(archives, atlas, (&cards, shapes), report));
    }
    if let Some(touch) = &front_end.touch {
        let labels: Vec<_> = sources
            .iter()
            .find_map(|screens| screens.by_name(touch.canvas_screen))
            .map(|screen| screen.canvas_labels.clone())
            .unwrap_or_default();
        reversed.extend(add_on_label_pictures(archives, &labels, report));
    }

    let sheet = oag_hud::sprite::Sheet::build_replaced(&blobs, reversed, report);
    report.push(format!(
        "{} of {} front-end image(s) decoded into a {}x{} sheet",
        sheet.len(),
        srcs.len(),
        sheet.width,
        sheet.height
    ));
    sheet
}

/// Reads a front-end asset, preferring the companion archive over the bulk one.
///
/// The mirror image of [`oag_assets::Archives::read_name`]'s order, for the
/// callers that want a front-end asset specifically. See [`load`] for the
/// two entries that decide it.
///
/// A name neither archive has falls through to
/// [`oag_assets::Archives::read_image`], which knows the handful of
/// images the PS2 keeps under an entry its own XML's name does not hash to -
/// `pulse_logo.mip` among them.
///
/// **Checked before any of that**: a `hash:`-prefixed `name` is a
/// `fallback_images` entry, not a path, and belongs nowhere near
/// `oag_pulse::read_image`'s PS2 `.pct` name rewrite - that rule turns a real
/// PSP path into a PS2 one, which a hash spec is not.
/// [`oag_assets::Archives::read_hash`] already searches every mounted
/// archive, so this both short-circuits and replaces the FE-then-Data order
/// below, which a raw hash has no use for.
pub(crate) fn read_front_end_first(
    archives: &mut oag_assets::Archives,
    name: &str,
) -> oag_assets::Result<Vec<u8>> {
    read_front_end_texture(archives, name).map(|(_, blob)| blob)
}

/// [`read_front_end_first`], and the name the entry was held under.
///
/// A name that is none of the above is read as a texture
/// ([`oag_assets::Archives::read_texture`]): as written, then in this
/// platform's own spelling. **Wipeout 2048's and Omega's front-end XML spells
/// every texture `.gtf`** - HD's, retargeted, the extension never re-authored -
/// and their packages hold the same files as `.gxt` and `.gnf`
/// (`docs/formats/2048-frontend.md`, `docs/formats/gnf.md`). The resolved name
/// is what says which container a blob is.
pub(crate) fn read_front_end_texture(
    archives: &mut oag_assets::Archives,
    name: &str,
) -> oag_assets::Result<(String, Vec<u8>)> {
    if let Some(hash) = super::images::hash_spec(name) {
        return archives
            .read_hash(hash)
            .map(|blob| (name.to_string(), blob));
    }
    if oag_ui_screens::picker::hd::hex::is_thumb(name)
        && let Some((_, blob)) = archives.read_every_name(name).pop()
    {
        return Ok((name.to_string(), blob));
    }
    if let Some(fe) = archives.fe.as_mut()
        && let Ok(blob) = fe.read_entry(name)
    {
        return Ok((name.to_string(), blob));
    }
    archives.read_texture(name)
}

/// Whether the resolved name `held` is a PS4 `.gnf`.
pub(crate) fn is_gnf(held: &str) -> bool {
    oag_texture::decode::Container::of_name(held) == Some(oag_texture::decode::Container::Gnf)
}

/// Why a `.gnf` read as `held` for `name` draws nothing, or `None` when it
/// decodes (`docs/formats/gnf.md`) or is not a `.gnf` at all.
///
/// The reason names the file, its size and the exact refusal - a genuinely
/// tiled surface this project has no formula for, or
/// [`oag_texture::gnf::Error::CorruptBlocks`] (the PSARC-level missing-content
/// population `docs/formats/psarc.md`'s "Block data location" section
/// documents, landing on this specific file) - so a report says "draw nothing"
/// about the real file rather than about a `.gtf` spelling that was never
/// going to resolve. The blob itself stays raw so
/// [`oag_hud::sprite::Image::decode`]'s own `.gnf` branch is what draws it.
pub(crate) fn gnf_refusal(held: &str, name: &str, bytes: &[u8]) -> Option<String> {
    if !is_gnf(held) {
        return None;
    }
    let refuse = |detail: String| {
        format!(
            "image {name}: found as {held} ({} bytes) - PS4 GNF container, {detail}, drawing nothing",
            bytes.len()
        )
    };
    let texture = match oag_texture::gnf::Texture::parse(bytes) {
        Ok(t) => t,
        Err(e) => return Some(refuse(e.to_string())),
    };
    texture.decode(bytes).err().map(|e| refuse(e.to_string()))
}

/// A `.gnf` whose rows are in HD's `.gtf` order, decoded and reversed into the
/// top-down order a sheet holds - see
/// [`oag_title::FrontEnd::bottom_up_gnf`] for which images and why.
pub(crate) fn bottom_up_rows(src: &str, blob: &[u8]) -> Option<oag_hud::sprite::DecodedImage> {
    let texture = oag_texture::gnf::Texture::parse(blob).ok()?;
    let pixels = texture.decode(blob).ok()?;
    let width = usize::try_from(texture.width).ok()?.max(1);
    let rgba = pixels
        .chunks_exact(width)
        .rev()
        .flat_map(|row| row.iter().flatten().copied())
        .collect();
    Some(oag_hud::sprite::DecodedImage {
        src: src.to_string(),
        width: texture.width,
        height: texture.height,
        rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    })
}

/// Whether `src`'s file stem, lower-cased, is one of `stems`.
pub(crate) fn is_bottom_up(src: &str, stems: &[&str]) -> bool {
    let leaf = src.rsplit(['\\', '/']).next().unwrap_or(src);
    let stem = leaf.rsplit_once('.').map_or(leaf, |(stem, _)| stem);
    stems.iter().any(|known| known.eq_ignore_ascii_case(stem))
}

/// The canvas atlas `atlas` as RGBA rows and its size, or `None` with a report
/// line when it is missing or does not decode.
fn decode_canvas_atlas(
    archives: &mut oag_assets::Archives,
    atlas: &str,
    report: &mut Vec<String>,
) -> Option<(Vec<u8>, u32, u32)> {
    let (held, blob) = match read_front_end_texture(archives, atlas) {
        Ok(found) => found,
        Err(e) => {
            report.push(format!("canvas atlas {atlas}: {e}"));
            return None;
        }
    };
    let decoded = if is_gnf(&held) {
        oag_texture::gnf::Texture::parse(&blob)
            .ok()
            .and_then(|texture| {
                let rgba = texture.decode(&blob).ok()?;
                Some((
                    u16::try_from(texture.width).ok()?,
                    u16::try_from(texture.height).ok()?,
                    rgba,
                ))
            })
    } else {
        oag_texture::gxt::Gxt::parse(&blob).ok().and_then(|gxt| {
            let texture = gxt.only()?;
            let rgba = texture.to_rgba(&blob).ok()?;
            Some((texture.width, texture.height, rgba))
        })
    };
    let Some((width, height, rgba)) = decoded else {
        report.push(format!(
            "canvas atlas {atlas}: did not decode as {held}, drawing nothing from it"
        ));
        return None;
    };
    Some((rgba.into_flattened(), u32::from(width), u32::from(height)))
}

fn canvas_picture(src: &str, size: (u32, u32), rgba: Vec<u8>) -> oag_hud::sprite::DecodedImage {
    oag_hud::sprite::DecodedImage {
        src: src.to_string(),
        width: size.0,
        height: size.1,
        rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    }
}

/// Each card's block baked off the atlas, with a report line either way.
fn card_pictures(
    rgba: &[u8],
    (width, height): (u32, u32),
    cards: &[oag_ui::frontend::canvas_cells::Card],
    atlas: &str,
    report: &mut Vec<String>,
) -> Vec<oag_hud::sprite::DecodedImage> {
    let mut pictures = Vec::new();
    for card in cards {
        match oag_ui::frontend::canvas_cells::bake_card(rgba, width, height, card) {
            Some(picture) => {
                report.push(format!(
                    "canvas card {} baked off {atlas}: {}x{}",
                    card.name, picture.size.0, picture.size.1
                ));
                pictures.push(canvas_picture(&picture.name, picture.size, picture.rgba));
            }
            None => report.push(format!(
                "canvas card {}: the crop is not inside {atlas} ({width}x{height})",
                card.name
            )),
        }
    }
    pictures
}

/// The wordmarks and node glyphs of each mounted package's campaign map, off the atlas the
/// package's [`oag_title::AddOn`] names.
fn add_on_label_pictures(
    archives: &mut oag_assets::Archives,
    labels: &[oag_ui::screen::CanvasLabel],
    report: &mut Vec<String>,
) -> Vec<oag_hud::sprite::DecodedImage> {
    let mut pictures = Vec::new();
    let mut glyphs_baked = false;
    for add_on in archives.add_ons.clone() {
        let cards = oag_ui::frontend::canvas_cells::named_cards(labels, add_on.labels);
        let Some((rgba, width, height)) = decode_canvas_atlas(archives, add_on.label_atlas, report)
        else {
            continue;
        };
        // Both packages share one atlas and one table, so one bake serves both.
        if !glyphs_baked {
            pictures.extend(tier_glyph_pictures(&rgba, (width, height), add_on, report));
            glyphs_baked = true;
        }
        pictures.extend(card_pictures(
            &rgba,
            (width, height),
            &cards,
            add_on.label_atlas,
            report,
        ));
    }
    pictures
}

/// The mode glyphs a downloadable campaign's nodes carry, off its canvas atlas.
fn tier_glyph_pictures(
    rgba: &[u8],
    (width, height): (u32, u32),
    add_on: &oag_title::AddOn,
    report: &mut Vec<String>,
) -> Vec<oag_hud::sprite::DecodedImage> {
    use oag_ui::frontend::canvas_glyph;
    let mut pictures = Vec::new();
    for (glyph, origin) in oag_title::canvas_shape::TierGlyph::ALL
        .into_iter()
        .zip(add_on.tier_map.glyphs)
    {
        match canvas_glyph::bake(
            rgba,
            width,
            height,
            &canvas_glyph::tier_shape(origin.map(f32::from_bits)),
            0,
        ) {
            Some(picture) => pictures.push(canvas_picture(
                &canvas_glyph::tier_name(glyph),
                picture.size,
                picture.rgba,
            )),
            None => report.push(format!(
                "campaign node glyph {glyph:?}: the crop of {} is clear, so the node shows none",
                add_on.label_atlas
            )),
        }
    }
    for (grade, rungs) in (0..).zip(add_on.tier_map.medals) {
        for (rung, origin) in (0..).zip(rungs) {
            let shape = canvas_glyph::tier_shape(origin.map(f32::from_bits));
            let medal = oag_title::canvas_shape::TierMedal { grade, rung };
            match canvas_glyph::bake(rgba, width, height, &shape, 0) {
                Some(picture) => pictures.push(canvas_picture(
                    &canvas_glyph::medal_name(medal),
                    picture.size,
                    picture.rgba,
                )),
                None => report.push(format!(
                    "campaign node medal {medal:?}: the crop of {} is clear, so the node shows none",
                    add_on.label_atlas
                )),
            }
        }
    }
    pictures
}

/// 2048's two canvas pictures, rendered off its atlas (`canvasTexture.gxt`, a
/// 2048 x 2048 sheet that never goes into the sprite sheet whole): the
/// backdrop lattice and a campaign tile's prism. Nothing, with a report line,
/// when the atlas is missing or does not decode: the page then draws without
/// them rather than with a stand-in.
fn canvas_pictures(
    archives: &mut oag_assets::Archives,
    atlas: &str,
    (cards, shapes): (
        &[oag_ui::frontend::canvas_cells::Card],
        &[&oag_title::canvas_shape::CanvasShape],
    ),
    report: &mut Vec<String>,
) -> Vec<oag_hud::sprite::DecodedImage> {
    use oag_ui::frontend::{
        canvas_cells as cells, canvas_glyph as glyph, canvas_lattice as lattice,
        canvas_prism as prism,
    };
    let Some((rgba, width, height)) = decode_canvas_atlas(archives, atlas, report) else {
        return Vec::new();
    };
    let image = canvas_picture;
    let mut pictures = Vec::new();
    match lattice::bake(&rgba, width, height) {
        Some(tile) => {
            report.push(format!(
                "lattice picture baked off {atlas} ({width}x{height}) at {}x{}",
                lattice::VIEWPORT[0],
                lattice::VIEWPORT[1]
            ));
            pictures.push(image(
                lattice::TILE,
                (lattice::VIEWPORT[0], lattice::VIEWPORT[1]),
                tile,
            ));
        }
        None => report.push(format!(
            "lattice atlas {atlas}: {width}x{height} is too small"
        )),
    }
    match cells::bake(&rgba, width, height) {
        Some(baked) => {
            let size = cells::layout(true).size;
            report.push(format!(
                "campaign ground cells baked off {atlas}: {} pictures of {}x{}",
                baked.len(),
                size.0,
                size.1
            ));
            pictures.extend(
                baked
                    .into_iter()
                    .map(|cell| image(&cell.name, cell.size, cell.rgba)),
            );
        }
        None => report.push(format!(
            "lattice atlas {atlas}: {width}x{height} is too small for the ring cells"
        )),
    }
    pictures.extend(card_pictures(&rgba, (width, height), cards, atlas, report));
    // Side by side: the big shapes are most of the sheet's time, and each is its own bake
    // (`docs/formats/2048-frontend.md`, "What baking the button shapes costs").
    let baked = oag_thread::par_map(shapes, |&shape| {
        let size = prism::layout(shape).size;
        let mut lines = vec![format!(
            "campaign tile prism {} baked: {}x{}",
            shape.name, size.0, size.1
        )];
        let mut pictures = vec![image(&prism::name(shape), size, prism::bake(shape))];
        for art in 0..glyph::arts(shape) {
            match glyph::bake(&rgba, width, height, shape, art) {
                Some(picture) => {
                    pictures.push(image(&picture.name, picture.size, picture.rgba));
                }
                None => lines.push(format!(
                    "campaign tile glyph {} {art}: the crop of {atlas} is clear, so the tile shows none",
                    shape.name
                )),
            }
        }
        (lines, pictures)
    });
    for (shape, baked) in shapes.iter().zip(baked) {
        match baked {
            Ok((lines, shape_pictures)) => {
                report.extend(lines);
                pictures.extend(shape_pictures);
            }
            Err(_) => report.push(format!(
                "campaign tile prism {}: the bake panicked, so the tile is not drawn",
                shape.name
            )),
        }
    }
    pictures
}

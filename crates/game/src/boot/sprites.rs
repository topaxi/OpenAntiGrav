//! The menu blocks' art, and the pictures this binary adds to the front end's
//! sprite sheet (`oag_ui_screens::shell::sprites` decodes the sheet itself).

use super::Screens;
use oag_ui_screens::shell::sprites::{self as shell, is_gnf, read_front_end_texture};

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

/// The front end's sheet ([`oag_ui_screens::shell::sprites::load`]) with the pictures
/// Wipeout 2048's front end bakes off its canvas atlas.
pub(super) fn load(
    archives: &mut oag_assets::Archives,
    sources: &[&Screens],
    extra: &[&str],
    front_end: &oag_title::FrontEnd,
    save_icon: &oag_title::save_icon::SaveIcon,
    report: &mut Vec<String>,
) -> oag_hud::sprite::Sheet {
    let canvas = |archives: &mut oag_assets::Archives, report: &mut Vec<String>| {
        let mut pictures = Vec::new();
        if let Some(atlas) = front_end.touch.as_ref().map(|touch| touch.canvas_texture) {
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
            pictures.extend(canvas_pictures(archives, atlas, (&cards, shapes), report));
        }
        if let Some(touch) = &front_end.touch {
            let labels: Vec<_> = sources
                .iter()
                .find_map(|screens| screens.by_name(touch.canvas_screen))
                .map(|screen| screen.canvas_labels.clone())
                .unwrap_or_default();
            pictures.extend(add_on_label_pictures(archives, &labels, report));
        }
        pictures
    };
    let sheet = shell::load(archives, sources, extra, front_end, report, canvas);
    let fury = sources.first().is_some_and(|screens| fury_style(screens));
    let images = {
        let art = save_icon.on(archives.layout.platform).art;
        crate::save_icon::disc_images(archives, &art, fury, report)
    };
    sheet.extended_with(&[], images, report)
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

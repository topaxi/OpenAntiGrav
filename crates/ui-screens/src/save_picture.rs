//! The save icon's pictures and the draw that picks between them, for every build that shows
//! the notice (`docs/ui/save-notice.md`, "The icon"). The caller's sheet holds them under these
//! names.

#[cfg(any(feature = "baked-icons", test))]
include!(concat!(env!("OUT_DIR"), "/save_icon.rs"));

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_title::save_icon::{Spot, Stick};
use oag_ui::frontend::Draw;
use oag_ui::save_notice::{self, Source};

use crate::shell::sprites::read_front_end_texture;

/// The sheet entry of the icon for everything but a ghost.
pub const PROFILE: &str = oag_ui::save_notice::SHEET_ICON;
/// The sheet entry of the icon over a race, where its colour is not the menu's.
pub const RACE: &str = "save-icon/race";
/// The sheet entry of a ghost's icon, where the disc tells them apart.
pub const GHOST: &str = "save-icon/ghost";

/// The stick the disc ships or its program holds, untinted: RGBA8 rows, width and height.
///
/// # Errors
///
/// Why the picture does not read.
pub fn stick(
    archives: &mut oag_assets::Archives,
    from: Stick,
    report: &mut Vec<String>,
) -> Result<(Vec<u8>, u32, u32), String> {
    match from {
        Stick::Program(known) => archives.program_picture(known),
        Stick::Disc(name) => picture(archives, name, report),
    }
}

/// The sheet entries of `rgba` in the menu's colour and, where it differs, in the race's.
#[must_use]
pub fn tinted(
    (rgba, width, height): &(Vec<u8>, u32, u32),
    menu_tint: [u8; 3],
    race_tint: [u8; 3],
) -> Vec<DecodedImage> {
    let one = |src, tint| image(src, multiplied(rgba, tint), *width, *height);
    let mut images = vec![one(PROFILE, menu_tint)];
    if race_tint != menu_tint {
        images.push(one(RACE, race_tint));
    }
    images
}

/// Our own drawing of the icon at the size the consoles hold it, for a program that links no
/// SVG parser.
#[cfg(any(feature = "baked-icons", test))]
#[must_use]
pub fn own() -> DecodedImage {
    image(PROFILE, OWN_RGBA.to_vec(), OWN_SIDE, OWN_SIDE)
}

/// `rgba` with its colour multiplied by `tint`, its opacity kept.
fn multiplied(rgba: &[u8], tint: [u8; 3]) -> Vec<u8> {
    let channel = |value: u8, by: u8| ((u16::from(value) * u16::from(by) + 127) / 255) as u8;
    let [r, g, b] = tint;
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[red, green, blue, alpha]| {
            [channel(red, r), channel(green, g), channel(blue, b), alpha]
        })
        .collect()
}

/// The icon for `source` at `spot` in a `grid` of square units, from `sheet`; `racing` takes
/// the race's colour.
#[must_use]
pub fn draw(
    sheet: &Sheet,
    source: Source,
    racing: bool,
    grid: (f32, f32),
    spot: Spot,
    alpha: f32,
) -> Option<Draw> {
    let ghost = (source == Source::Ghost)
        .then(|| sheet.get(GHOST))
        .flatten();
    let placed = ghost
        .or_else(|| racing.then(|| sheet.get(RACE)).flatten())
        .or_else(|| sheet.get(PROFILE))?;
    let (width, height) = (placed.width as f32, placed.height as f32);
    Some(save_notice::draw_icon(
        save_notice::icon_rect(grid, width / height, spot),
        placed.sheet_rect([0.0, 0.0, width, height]),
        alpha,
    ))
}

/// The pixels of `name` on the disc, top row first.
///
/// # Errors
///
/// Why the entry does not read or decode.
pub fn picture(
    archives: &mut oag_assets::Archives,
    name: &str,
    report: &mut Vec<String>,
) -> Result<(Vec<u8>, u32, u32), String> {
    let (held, blob) =
        read_front_end_texture(archives, name).map_err(|why| format!("{name}: {why}"))?;
    let sheet = Sheet::build(&[(held.clone(), blob)], report);
    let image = copied(&sheet, &held).ok_or_else(|| format!("{held} did not decode"))?;
    Ok((image.rgba, image.width, image.height))
}

/// The entry `src` of `sheet` as a picture of its own.
#[must_use]
pub fn copied(sheet: &Sheet, src: &str) -> Option<DecodedImage> {
    let placed = sheet.get(src)?;
    let cell = [placed.x, placed.y, placed.width, placed.height];
    let (rgba, width, height) = crop(&sheet.rgba, sheet.width, sheet.height, cell)?;
    Some(image(src, rgba, width, height))
}

/// The `[x, y, width, height]` cell of an RGBA8 picture; `None` outside it.
#[must_use]
pub fn crop(
    rgba: &[u8],
    width: u32,
    height: u32,
    [x, y, wide, high]: [u32; 4],
) -> Option<(Vec<u8>, u32, u32)> {
    if wide == 0 || high == 0 || x + wide > width || y + high > height {
        return None;
    }
    let row = |at: u32| {
        let start = (at as usize * width as usize + x as usize) * 4;
        &rgba[start..start + wide as usize * 4]
    };
    Some(((y..y + high).flat_map(row).copied().collect(), wide, high))
}

/// A sheet entry of `rgba`.
#[must_use]
pub fn image(src: &str, rgba: Vec<u8>, width: u32, height: u32) -> DecodedImage {
    DecodedImage {
        src: src.to_string(),
        width,
        height,
        rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    }
}

#[cfg(test)]
mod tests;

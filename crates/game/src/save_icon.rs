//! The save icon's picture: the title's own where its disc ships one, else the engine's drawing
//! (`docs/ui/save-notice.md`, "The icon"). Disc art is decoded at boot into the front end's sheet
//! and copied into the overlay's, which is what draws it.

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_title::save_icon::SaveIcon;
use oag_ui::frontend::Draw;
use oag_ui::save_notice::{self, Source};
use oag_ui_screens::shell::sprites::read_front_end_texture;

/// The sheet entry of the icon for everything but a ghost.
pub(crate) const PROFILE: &str = "save-icon/profile";
/// The sheet entry of a ghost's icon, where the disc tells them apart.
pub(crate) const GHOST: &str = "save-icon/ghost";

const OWN: &str = include_str!("../../../assets/ui/save/icon.svg");
const BACKING: &str = include_str!("../../../assets/ui/save/backing.svg");

/// The side the engine's drawing and a model on the backing are rasterised at, in pixels.
const SIDE: u32 = 128;
/// The share of the backing a flat model fills along its longer side.
const MODEL_SHARE: f32 = 0.66;

/// The title's pictures for the front end's sheet; none where the disc ships none or one does
/// not read, which the report says.
pub(crate) fn disc_images(
    archives: &mut oag_assets::Archives,
    icon: &SaveIcon,
    fury: bool,
    report: &mut Vec<String>,
) -> Vec<DecodedImage> {
    let images = match *icon {
        SaveIcon::Own => Ok(Vec::new()),
        SaveIcon::Picture(name) => picture(archives, name, report)
            .map(|(rgba, width, height)| vec![image(PROFILE, rgba, width, height)]),
        SaveIcon::Cells {
            sheet,
            fury: fury_sheet,
            profile,
            ghost,
        } => picture(archives, if fury { fury_sheet } else { sheet }, report).map(|whole| {
            [(PROFILE, profile), (GHOST, ghost)]
                .into_iter()
                .filter_map(|(src, cell)| {
                    let (rgba, width, height) = crop(&whole.0, whole.1, whole.2, cell)?;
                    Some(trimmed(src, &rgba, width, height))
                })
                .collect()
        }),
        SaveIcon::Model(name) => {
            oag_raceplay::flat_hud_model(archives, name, (SIDE as f32 * MODEL_SHARE) as u32)
                .map(|model| vec![on_backing(&model)])
                .map_err(|why| why.to_string())
        }
    };
    images.unwrap_or_else(|why| {
        report.push(format!("save icon: {why}, so the engine's own is drawn"));
        Vec::new()
    })
}

/// The icon's entries for the overlay's sheet: `disc`'s where the front end's sheet holds them,
/// else the engine's drawing.
pub(crate) fn overlay_images(disc: Option<&Sheet>) -> Vec<DecodedImage> {
    let mut images: Vec<DecodedImage> = [PROFILE, GHOST]
        .into_iter()
        .filter_map(|src| copied(disc?, src))
        .collect();
    if !images.iter().any(|image| image.src == PROFILE) {
        images.push(svg(PROFILE, OWN));
    }
    images
}

/// The icon for `source` at its place in a `grid` of square units, from the overlay's `sheet`.
pub(crate) fn draw(sheet: &Sheet, source: Source, grid: (f32, f32), alpha: f32) -> Option<Draw> {
    let placed = match source {
        Source::Ghost => sheet.get(GHOST).or_else(|| sheet.get(PROFILE)),
        _ => sheet.get(PROFILE),
    }?;
    let (width, height) = (placed.width as f32, placed.height as f32);
    Some(save_notice::draw_icon(
        save_notice::icon_rect(grid, width / height),
        placed.sheet_rect([0.0, 0.0, width, height]),
        alpha,
    ))
}

/// The pixels of `name` on the disc, top row first.
fn picture(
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

fn copied(sheet: &Sheet, src: &str) -> Option<DecodedImage> {
    let placed = sheet.get(src)?;
    let cell = [placed.x, placed.y, placed.width, placed.height];
    let (rgba, width, height) = crop(&sheet.rgba, sheet.width, sheet.height, cell)?;
    Some(image(src, rgba, width, height))
}

fn crop(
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

/// The picture cut to what it shows, so its height is its drawing's.
fn trimmed(src: &str, rgba: &[u8], width: u32, height: u32) -> DecodedImage {
    let shown = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, pixel)| pixel[3] > 8)
        .fold(None, |bounds: Option<[u32; 4]>, (at, _)| {
            let (x, y) = (at as u32 % width, at as u32 / width);
            let [left, top, right, bottom] = bounds.unwrap_or([x, y, x, y]);
            Some([left.min(x), top.min(y), right.max(x), bottom.max(y)])
        });
    let cell = shown.map_or([0, 0, width, height], |[left, top, right, bottom]| {
        [left, top, right - left + 1, bottom - top + 1]
    });
    match crop(rgba, width, height, cell) {
        Some((rgba, width, height)) => image(src, rgba, width, height),
        None => image(src, rgba.to_vec(), width, height),
    }
}

/// `model`, whole, in the middle of the engine's backing.
fn on_backing(model: &DecodedImage) -> DecodedImage {
    let mut disc = svg(PROFILE, BACKING);
    let left = disc.width.saturating_sub(model.width) / 2;
    let top = disc.height.saturating_sub(model.height) / 2;
    for y in 0..model.height.min(disc.height) {
        for x in 0..model.width.min(disc.width) {
            let from = ((y * model.width + x) * 4) as usize;
            let to = (((y + top) * disc.width + x + left) * 4) as usize;
            let over = &model.rgba[from..from + 4];
            let coverage = f32::from(over[3]) / 255.0;
            let under = &mut disc.rgba[to..to + 4];
            for channel in 0..3 {
                under[channel] = (f32::from(over[channel]) * coverage
                    + f32::from(under[channel]) * (1.0 - coverage))
                    .round() as u8;
            }
            under[3] = under[3].max(over[3]);
        }
    }
    disc
}

/// An SVG of ours, [`SIDE`] pixels high.
fn svg(src: &str, source: &str) -> DecodedImage {
    let (rgba, width) = crate::cursor::rasterise(source, SIDE);
    image(src, rgba, width, SIDE)
}

fn image(src: &str, rgba: Vec<u8>, width: u32, height: u32) -> DecodedImage {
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

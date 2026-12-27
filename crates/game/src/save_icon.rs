//! The save icon's picture: the title's own where its disc ships or its program holds one, else
//! the engine's drawing
//! (`docs/ui/save-notice.md`, "The icon"). Disc art is decoded at boot into the front end's sheet
//! and copied into the overlay's, which is what draws it.

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_title::save_icon::{SaveArt, Spot, Stick};
use oag_ui::frontend::Draw;
use oag_ui::save_notice::{self, Source};
use oag_ui_screens::shell::sprites::read_front_end_texture;

/// The sheet entry of the icon for everything but a ghost.
pub(crate) const PROFILE: &str = oag_ui::save_notice::SHEET_ICON;
/// The sheet entry of the icon over a race, where its colour is not the menu's.
const RACE: &str = "save-icon/race";
/// The sheet entry of a ghost's icon, where the disc tells them apart.
pub(crate) const GHOST: &str = "save-icon/ghost";

const OWN: &str = include_str!("../../../assets/ui/save/icon.svg");
const BACKING: &str = include_str!("../../../assets/ui/save/backing.svg");

/// The side the engine's drawing is rasterised at, in pixels.
const SIDE: u32 = 128;
/// The share of the backing a model's picture fills along its longer side.
const MODEL_SHARE: f32 = 0.66;

/// The title's pictures for the front end's sheet; none where the disc ships none or one does
/// not read, which the report says.
pub(crate) fn disc_images(
    archives: &mut oag_assets::Archives,
    art: &SaveArt,
    fury: bool,
    report: &mut Vec<String>,
) -> Vec<DecodedImage> {
    let images = match *art {
        SaveArt::Own => Ok(Vec::new()),
        SaveArt::Stick {
            from,
            menu_tint,
            race_tint,
        } => Ok(stick(archives, from, menu_tint, race_tint, report)),
        SaveArt::Picture(name) => picture(archives, name, report)
            .map(|(rgba, width, height)| vec![image(PROFILE, rgba, width, height)]),
        SaveArt::Cells {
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
        SaveArt::Model(name) => oag_raceplay::hud_model_texture(archives, name)
            .map(|texture| vec![on_backing(&cut_out(&texture))])
            .map_err(|why| format!("{why:#}")),
    };
    images.unwrap_or_else(|why| {
        report.push(format!("save icon: {why}, so the engine's own is drawn"));
        Vec::new()
    })
}

/// The stick in the menu's colour and, where it differs, in the race's. Our drawing stands in
/// for a picture that does not read, for the notice screen that draws from this sheet.
fn stick(
    archives: &mut oag_assets::Archives,
    from: Stick,
    menu_tint: [u8; 3],
    race_tint: [u8; 3],
    report: &mut Vec<String>,
) -> Vec<DecodedImage> {
    let read = match from {
        Stick::Program(known) => archives.program_picture(known),
        Stick::Disc(name) => picture(archives, name, report),
    };
    match read {
        Ok((rgba, width, height)) => {
            let tinted = |src, tint| image(src, multiplied(&rgba, tint), width, height);
            let mut images = vec![tinted(PROFILE, menu_tint)];
            if race_tint != menu_tint {
                images.push(tinted(RACE, race_tint));
            }
            images
        }
        Err(why) => {
            report.push(format!("save icon: {why}, so the engine's own is drawn"));
            vec![svg(PROFILE, OWN, SIDE)]
        }
    }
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

/// The icon's entries for the overlay's sheet: `disc`'s where the front end's sheet holds them,
/// else the engine's drawing.
pub(crate) fn overlay_images(disc: Option<&Sheet>) -> Vec<DecodedImage> {
    let mut images: Vec<DecodedImage> = [PROFILE, RACE, GHOST]
        .into_iter()
        .filter_map(|src| copied(disc?, src))
        .collect();
    if !images.iter().any(|image| image.src == PROFILE) {
        images.push(svg(PROFILE, OWN, SIDE));
    }
    images
}

/// The icon for `source` at `spot` in a `grid` of square units, from the overlay's `sheet`;
/// `racing` takes the race's colour.
pub(crate) fn draw(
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

/// What a model's texture cuts out: white wherever it is clear, so the shape the texture
/// leaves open is the glyph, cut to what it shows.
fn cut_out(texture: &DecodedImage) -> DecodedImage {
    let rgba: Vec<u8> = texture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [255, 255, 255, 255 - pixel[3]])
        .collect();
    trimmed(PROFILE, &rgba, texture.width, texture.height)
}

/// `glyph`, whole, in the middle of the engine's backing.
fn on_backing(glyph: &DecodedImage) -> DecodedImage {
    let side = (glyph.width.max(glyph.height) as f32 / MODEL_SHARE).round() as u32;
    let mut disc = svg(PROFILE, BACKING, side);
    let left = disc.width.saturating_sub(glyph.width) / 2;
    let top = disc.height.saturating_sub(glyph.height) / 2;
    for y in 0..glyph.height.min(disc.height) {
        for x in 0..glyph.width.min(disc.width) {
            let from = ((y * glyph.width + x) * 4) as usize;
            let to = (((y + top) * disc.width + x + left) * 4) as usize;
            let over = &glyph.rgba[from..from + 4];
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

/// An SVG of ours, `height` pixels high.
fn svg(src: &str, source: &str, height: u32) -> DecodedImage {
    let (rgba, width) = crate::cursor::rasterise(source, height);
    image(src, rgba, width, height)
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

#[cfg(test)]
mod tests {
    use super::*;
    use oag_title::save_icon::ProgramPicture;

    #[test]
    fn a_race_takes_its_own_colour_through_to_the_draw() {
        let entry = |src| image(src, vec![255; 4 * 4 * 4], 4, 4);
        let front = Sheet::build_with(&[], vec![entry(PROFILE), entry(RACE)], &mut Vec::new());
        let sheet = Sheet::build_with(&[], overlay_images(Some(&front)), &mut Vec::new());
        let sampled = |racing| {
            let drawn = draw(
                &sheet,
                Source::Records,
                racing,
                (960.0, 544.0),
                Spot::PSP,
                1.0,
            );
            let Some(Draw::Sprite { uv, .. }) = drawn else {
                panic!("a picture: {drawn:?}");
            };
            uv
        };
        let of = |src: &str| {
            let placed = sheet.get(src).expect(src);
            let (width, height) = (placed.width as f32, placed.height as f32);
            placed.sheet_rect([0.0, 0.0, width, height])
        };
        assert_eq!(sampled(false), of(PROFILE));
        assert_eq!(sampled(true), of(RACE));
    }

    /// Pure's picture with a check that no disc's bytes pass.
    static REFUSED: ProgramPicture = ProgramPicture {
        crc32: !oag_pure::save_icon::PICTURE.crc32,
        ..oag_pure::save_icon::PICTURE
    };

    #[test]
    #[ignore = "needs a Pure disc image under data/images/"]
    fn a_picture_that_does_not_check_out_leaves_our_drawing_and_says_so() {
        let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
            return;
        };
        let mut archives =
            oag_assets::Archives::open(&image.display().to_string(), oag_pure::TITLE)
                .expect("the Pure disc");
        let mut report = Vec::new();
        let art = SaveArt::Stick {
            from: Stick::Program(&REFUSED),
            menu_tint: [0, 0, 0],
            race_tint: [255, 0, 0],
        };
        let images = disc_images(&mut archives, &art, false, &mut report);
        let sizes: Vec<_> = images
            .iter()
            .map(|image| (image.src.as_str(), image.height))
            .collect();
        assert_eq!(sizes, [(PROFILE, SIDE)], "our drawing, at its own size");
        assert!(
            report.iter().any(|line| line.starts_with("save icon:")),
            "{report:?}"
        );
    }
}

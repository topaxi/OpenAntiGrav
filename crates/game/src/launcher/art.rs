//! Reading the cards' system art off the render thread and packing it into the
//! chooser's sprite sheet.

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_source::art::{Art, Picture};

use super::cards::{DISC_KEY, logo_key, picture_key};
use super::proto::{Proto, luma_key};

/// The widest a picture is kept. A card is at most about 600 pixels across on a
/// 1080p screen; the 1920-wide ones are averaged down so the sheet's bilinear
/// sampling does not alias them.
const ART_WIDTH: u32 = 800;

/// The disc's raster size, a good deal over its size on screen.
const DISC_PIXELS: u32 = 48;

const DISC_SVG: &[u8] = include_bytes!("../../../../assets/ui/launcher-disc.svg");

/// What came back from [`load`].
#[derive(Debug)]
pub struct Loaded {
    /// Each source that carries a picture, and the picture's name.
    pub pictures: Vec<(String, String)>,
    /// Every picture and logo, with the disc.
    pub sheet: Sheet,
}

/// Reads every source's art and builds the sheet. Files and decoding: call it
/// from a worker.
#[must_use]
pub fn load(sources: &[String], proto: Option<Proto>) -> Loaded {
    load_with(sources, proto, |source| {
        oag_source::art::read(source, super::backdrop::decode)
    })
}

/// [`load`] with the reader handed in.
pub fn load_with(
    sources: &[String],
    proto: Option<Proto>,
    read: impl Fn(&str) -> Option<Art>,
) -> Loaded {
    let mut pictures = Vec::new();
    let mut images = Vec::new();
    for source in sources {
        let Some(art) = read(source) else {
            continue;
        };
        pictures.push((source.clone(), art.name.to_string()));
        let key = picture_key(source, art.name);
        let picture = downscale(art.picture, ART_WIDTH);
        if proto.is_some() {
            images.push(decoded(luma_key(&key), luma_mask(&picture)));
        }
        images.push(decoded(key, picture));
        if let Some(logo) = art.logo {
            images.push(decoded(
                logo_key(source, art.name),
                downscale(logo, ART_WIDTH),
            ));
        }
    }
    images.extend(disc());
    images.extend(proto.into_iter().flat_map(Proto::artwork));
    let mut report = Vec::new();
    let sheet = Sheet::build_with(&[], images, &mut report);
    for line in report {
        log::debug!("launcher art: {line}");
    }
    Loaded { pictures, sheet }
}

/// White, with the picture's luminance as its alpha.
fn luma_mask(picture: &Picture) -> Picture {
    let rgba = picture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let luma = (u32::from(p[0]) * 54 + u32::from(p[1]) * 183 + u32::from(p[2]) * 19) >> 8;
            [255, 255, 255, (luma * u32::from(p[3]) / 255) as u8]
        })
        .collect();
    Picture {
        width: picture.width,
        height: picture.height,
        rgba,
    }
}

fn decoded(src: String, picture: Picture) -> DecodedImage {
    DecodedImage {
        src,
        width: picture.width,
        height: picture.height,
        rgba: picture.rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    }
}

fn disc() -> Option<DecodedImage> {
    let icon = oag_hud::svg::VectorIcon::parse(DISC_KEY.to_string(), DISC_SVG)
        .inspect_err(|e| log::warn!("the launcher's disc will not parse: {e}"))
        .ok()?;
    let rgba = icon.rasterise(DISC_PIXELS, DISC_PIXELS)?;
    Some(decoded(
        DISC_KEY.to_string(),
        Picture {
            width: DISC_PIXELS,
            height: DISC_PIXELS,
            rgba,
        },
    ))
}

/// `picture` no wider than `limit`, each new pixel the average of the source
/// pixels it covers.
fn downscale(picture: Picture, limit: u32) -> Picture {
    if picture.width <= limit {
        return picture;
    }
    let width = limit;
    let height = (u64::from(picture.height) * u64::from(width) / u64::from(picture.width)) as u32;
    let height = height.max(1);
    let rgba =
        super::backdrop::box_average(&picture.rgba, picture.width, picture.height, width, height);
    Picture {
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_picture_is_averaged_down_and_a_narrow_one_kept() {
        let picture = Picture {
            width: 4,
            height: 2,
            rgba: [
                [0, 0, 0, 255],
                [100, 0, 0, 255],
                [10, 10, 10, 255],
                [30, 30, 30, 255],
                [0, 0, 0, 255],
                [100, 0, 0, 255],
                [10, 10, 10, 255],
                [30, 30, 30, 255],
            ]
            .concat(),
        };
        let half = downscale(picture.clone(), 2);
        assert_eq!((half.width, half.height), (2, 1));
        assert_eq!(half.rgba, [50, 0, 0, 255, 20, 20, 20, 255]);
        assert_eq!(downscale(picture.clone(), 8).rgba, picture.rgba);
    }
}

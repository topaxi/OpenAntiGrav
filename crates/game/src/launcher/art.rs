//! Reading the cards' system art off the render thread and packing it into the
//! chooser's sprite sheet.

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_source::art::{Art, Picture};

use super::cards::{DISC_KEY, logo_key, picture_key};
use super::proto::{Proto, halftone_key, luma_key};

/// The widest a picture is kept. A card is at most about 600 pixels across on a
/// 1080p screen; the 1920-wide ones are averaged down so the sheet's bilinear
/// sampling does not alias them.
const ART_WIDTH: u32 = 800;

/// The same for a prototype, whose picked picture fills the window.
const FULL_WIDTH: u32 = 1600;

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
        let widest = if proto.is_some() {
            FULL_WIDTH
        } else {
            ART_WIDTH
        };
        let picture = downscale(art.picture, widest);
        let logo = art.logo.map(|logo| downscale(logo, ART_WIDTH));
        if proto.is_some() {
            let whole = downscale(with_logo(&picture, logo.as_ref()), ART_WIDTH);
            images.push(decoded(halftone_key(&key), halftone(&whole)));
            images.push(decoded(luma_key(&key), flat_mask(&whole)));
        }
        images.push(decoded(key, picture));
        if let Some(logo) = logo {
            images.push(decoded(logo_key(source, art.name), logo));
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

/// `picture` with its logo set in where a card draws it.
fn with_logo(picture: &Picture, logo: Option<&Picture>) -> Picture {
    let mut whole = picture.clone();
    let Some(logo) = logo else { return whole };
    let width = ((picture.width as f32 * super::cards::LOGO_WIDTH) as u32).max(1);
    let height = (logo.height * width / logo.width).max(1);
    let small = super::backdrop::box_average(&logo.rgba, logo.width, logo.height, width, height);
    let left = (picture.width as f32 * super::cards::LOGO_LEFT) as u32;
    let top = picture.height.saturating_sub(height) / 2;
    for y in 0..height.min(picture.height) {
        for x in 0..width.min(picture.width - left) {
            let from = ((y * width + x) * 4) as usize;
            let to = (((top + y) * picture.width + left + x) * 4) as usize;
            let alpha = u32::from(small[from + 3]);
            for c in 0..3 {
                let mixed = u32::from(small[from + c]) * alpha
                    + u32::from(whole.rgba[to + c]) * (255 - alpha);
                whole.rgba[to + c] = (mixed / 255) as u8;
            }
        }
    }
    whole
}

/// The halftone's width in pixels, and the distance between its dots.
const HALFTONE_WIDTH: u32 = 800;
const HALFTONE_PITCH: f32 = 5.5;

/// `picture` as a one-ink screen print: white dots on a grid turned 45 degrees, each growing with
/// the picture's lightness until they close. The lightness is read at every pixel, not once a
/// dot, so an edge cuts through the dots and lettering stays readable.
fn halftone(picture: &Picture) -> Picture {
    let (width, height) = (
        HALFTONE_WIDTH,
        (HALFTONE_WIDTH * picture.height / picture.width).max(1),
    );
    let mask = luma_mask(picture);
    let light: Vec<f32> = mask
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| f32::from(p[3]) / 255.0)
        .collect();
    let (low, high) = figure_range(light.clone());
    let at = |x: u32, y: u32| {
        light[(y.min(picture.height - 1) * picture.width + x.min(picture.width - 1)) as usize]
    };
    // Between the four source pixels around the point.
    let sample = |x: f32, y: f32| {
        let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (l, t) = (x as u32, y as u32);
        let (u, v) = (x.fract(), y.fract());
        let top = at(l, t) * (1.0 - u) + at(l + 1, t) * u;
        let bottom = at(l, t + 1) * (1.0 - u) + at(l + 1, t + 1) * u;
        top * (1.0 - v) + bottom * v
    };
    let scale = picture.width as f32 / width as f32;
    let diagonal = std::f32::consts::FRAC_1_SQRT_2 / HALFTONE_PITCH;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let l = ((sample(px * scale, py * scale) - low) / (high - low)).clamp(0.0, 1.0);
            let (u, v) = ((px + py) * diagonal, (py - px) * diagonal);
            let far = (u - u.round()).hypot(v - v.round()) * HALFTONE_PITCH;
            // Past this radius the dots close over the paper.
            let radius = l.sqrt() * 0.82 * HALFTONE_PITCH;
            let inside = if l < 0.03 {
                0.0
            } else {
                (radius - far + 0.5).clamp(0.0, 1.0)
            };
            rgba.extend([255, 255, 255, (inside * 255.0) as u8]);
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

/// The lightness that prints as solid ink and the one that prints as bare paper. A picture that
/// is mostly dark or mostly light gives its ground up to one of them, so the figure stands out.
fn figure_range(mut lights: Vec<f32>) -> (f32, f32) {
    lights.sort_by(f32::total_cmp);
    let share = |s: f32| lights[((lights.len() - 1) as f32 * s) as usize];
    let middle = share(0.5);
    let (low, high) = (share(0.02), share(0.985));
    let (low, high) = if middle < 0.35 {
        (middle * 1.4 + 0.02, share(0.995))
    } else if middle > 0.6 {
        (low, middle * 0.97)
    } else {
        (low, high)
    };
    (low, high.max(low + 0.05))
}

/// White for the picture's figure and clear for its ground, with little in between: one flat ink
/// over another. A dark picture is turned over, so the figure is the dark ink either way.
fn flat_mask(picture: &Picture) -> Picture {
    let mut mask = luma_mask(picture);
    let pixels = mask.rgba.as_chunks_mut::<4>().0;
    let mut lights: Vec<f32> = pixels.iter().map(|p| f32::from(p[3]) / 255.0).collect();
    let middle = lights.len() / 2;
    let dark = *lights.select_nth_unstable_by(middle, f32::total_cmp).1 < 0.35;
    let (low, high) = figure_range(lights);
    for p in pixels {
        let l = ((f32::from(p[3]) / 255.0 - low) / (high - low)).clamp(0.0, 1.0);
        let edge = if dark { 0.3 } else { 0.45 };
        let steep = ((l - edge) * 7.0 + 0.5).clamp(0.0, 1.0);
        p[3] = (if dark { steep } else { 1.0 - steep } * 255.0) as u8;
    }
    mask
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

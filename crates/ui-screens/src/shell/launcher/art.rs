//! Packing the cards' pictures, the disc and the route look's art into the
//! chooser's sprite sheet, from pictures the caller has read and decoded.

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_texture::box_average::box_average;
use oag_texture::replacer::Image;

use super::cards::{DISC_KEY, LOGO_LEFT, LOGO_WIDTH, logo_key, picture_key};
use super::route::{self, luma_key};
use super::{baked, icons};

/// The widest a picture is kept. A card is at most about 600 pixels across on a
/// 1080p screen; the 1920-wide ones are averaged down so the sheet's bilinear
/// sampling does not alias them.
const ART_WIDTH: u32 = 800;

/// The widest where a picked picture grows to fill the window.
const FULL_WIDTH: u32 = 1600;
/// How many pictures are kept that wide. More share the same texels, down to [`ART_WIDTH`], so
/// a large library's sheet stays inside a texture's limits.
const FULL_COUNT: usize = 8;

fn full_width(pictures: usize) -> u32 {
    let share = (FULL_COUNT as f32 / pictures.max(1) as f32).sqrt();
    ((FULL_WIDTH as f32 * share) as u32).clamp(ART_WIDTH, FULL_WIDTH)
}

/// What came back from [`load`].
#[derive(Debug)]
pub struct Loaded {
    /// Each source that carries a picture, and the picture's name.
    pub pictures: Vec<(String, String)>,
    /// Every picture and logo, with the disc.
    pub sheet: Sheet,
}

/// One source's picture, as its caller read it.
#[derive(Debug, Clone)]
pub struct Art {
    /// The path the row was found at ([`super::Candidate::source`]).
    pub source: String,
    /// The picture's own name (`pic1`, `title`), what a remembered choice is keyed by.
    pub name: &'static str,
    /// The picture.
    pub picture: Image,
    /// A logo drawn over it, where the picture has no wordmark of its own.
    pub logo: Option<Image>,
}

/// The sheet of `art` with the screens' own lettering and shapes, and the closed cards' prints
/// when `route`, sized for a
/// screen of `pixels` pixels a grid unit ([`route::PIXELS`] on the desktop).
///
/// A caller that passes another size tells the chooser too
/// ([`super::Chooser::with_art_pixels`]).
#[must_use]
pub fn build(
    art: impl IntoIterator<Item = Art>,
    sources: usize,
    route: bool,
    pixels: f32,
) -> Loaded {
    let sized = |width: u32| ((width as f32 * pixels / route::PIXELS).round() as u32).max(1);
    let mut pictures = Vec::new();
    let mut images = Vec::new();
    for art in art {
        pictures.push((art.source.clone(), art.name.to_string()));
        let key = picture_key(&art.source, art.name);
        let widest = sized(if route {
            full_width(sources)
        } else {
            ART_WIDTH
        });
        let picture = downscale(art.picture, widest);
        let logo = art.logo.map(|logo| downscale(logo, sized(ART_WIDTH)));
        if route {
            let whole = downscale(with_logo(&picture, logo.as_ref()), sized(ART_WIDTH));
            images.push(decoded(luma_key(&key), flat_mask(&whole)));
        }
        images.push(decoded(key, picture));
        if let Some(logo) = logo {
            images.push(decoded(logo_key(&art.source, art.name), logo));
        }
    }
    images.extend(disc(icons::disc_side(pixels)));
    images.extend(route::artwork(pixels));
    let mut report = Vec::new();
    // A screen with fewer pixels than the desktop's is a console that holds the sheet whole, so
    // its pictures stand side by side. The desktop keeps one column: moving a picture in a sheet
    // moves where its texture coordinates round to.
    let sheet = if pixels < route::PIXELS {
        Sheet::build_packed(images, &mut report)
    } else {
        Sheet::build_with(&[], images, &mut report)
    };
    for line in report {
        log::debug!("launcher art: {line}");
    }
    Loaded { pictures, sheet }
}

/// `picture` with its logo set in where a card draws it.
fn with_logo(picture: &Image, logo: Option<&Image>) -> Image {
    let mut whole = picture.clone();
    let Some(logo) = logo else { return whole };
    let width = ((picture.width as f32 * LOGO_WIDTH) as u32).max(1);
    let height = (logo.height * width / logo.width).max(1);
    let small = box_average(&logo.rgba, logo.width, logo.height, width, height);
    let left = (picture.width as f32 * LOGO_LEFT) as u32;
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
fn flat_mask(picture: &Image) -> Image {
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
fn luma_mask(picture: &Image) -> Image {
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
    Image {
        width: picture.width,
        height: picture.height,
        rgba,
    }
}

fn decoded(src: String, picture: Image) -> DecodedImage {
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

fn disc(side: u32) -> Option<DecodedImage> {
    let rgba = baked::draw(DISC_KEY, icons::DISC_SVG, side, side)?;
    Some(decoded(
        DISC_KEY.to_string(),
        Image {
            width: side,
            height: side,
            rgba,
        },
    ))
}

/// `picture` no wider than `limit`, each new pixel the average of the source
/// pixels it covers.
fn downscale(picture: Image, limit: u32) -> Image {
    if picture.width <= limit {
        return picture;
    }
    let width = limit;
    let height = (u64::from(picture.height) * u64::from(width) / u64::from(picture.width)) as u32;
    let height = height.max(1);
    let rgba = box_average(&picture.rgba, picture.width, picture.height, width, height);
    Image {
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Candidate, Chooser, State};
    use super::*;
    use oag_ui::frontend::Draw;

    #[test]
    fn a_large_library_keeps_smaller_pictures() {
        assert_eq!(full_width(6), FULL_WIDTH);
        assert!((ART_WIDTH + 1..FULL_WIDTH).contains(&full_width(12)));
        assert_eq!(full_width(60), ART_WIDTH);
    }

    #[test]
    fn a_wide_picture_is_averaged_down_and_a_narrow_one_kept() {
        let picture = Image {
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

    #[test]
    fn a_picture_is_averaged_into_the_card_size() {
        // 4x2 split down the middle: black on the left, white on the right.
        let src = [
            [0, 0, 0, 255],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [255, 255, 255, 255],
        ]
        .concat();
        let out = box_average(&src, 4, 2, 2, 1);
        assert_eq!(out.len(), 8);
        assert_eq!(&out[..4], &[0, 0, 0, 255]);
        assert_eq!(&out[4..], &[255, 255, 255, 255]);
    }

    /// The most the sheet of two games at the PSP's size may take, in bytes.
    const CONSOLE_SHEET: usize = 3_000_000;

    fn flat(width: u32, height: u32) -> Image {
        Image {
            width,
            height,
            rgba: vec![200; (width * height * 4) as usize],
        }
    }

    /// The sprites a route launcher of hand-made rows draws once its art has landed, and the
    /// sheet's size. No disc and no file.
    fn drawn(art_pixels: f32, draw_pixels: f32) -> (usize, usize) {
        let sources = ["data/images/a.chd", "data/images/b.chd"];
        let rows = [oag_pulse::TITLE, oag_pure::TITLE]
            .into_iter()
            .zip(sources)
            .map(|(title, source)| Candidate {
                source: source.into(),
                name: source.into(),
                platform: oag_disc::Platform::Psp,
                serial: None,
                state: State::Playable(title),
            })
            .collect();
        let art = sources.map(|source| Art {
            source: source.into(),
            name: "pic1",
            picture: flat(480, 272),
            logo: None,
        });
        let loaded = build(art, sources.len(), true, art_pixels);
        let words = super::super::cards::Words::from_table(&oag_ui::strings::project_table(None));
        let mut chooser = Chooser::new(rows)
            .with_cards(words, Default::default())
            .with_route(true)
            .with_art_pixels(draw_pixels);
        for (source, name) in &loaded.pictures {
            chooser.set_picture(source, name);
        }
        chooser.set_stage(0.0, 0.0, true);
        for _ in 0..200 {
            chooser.tick_clock();
        }
        let sprites = chooser
            .draw(&loaded.sheet)
            .iter()
            .filter(|draw| matches!(draw, Draw::Sprite { .. }))
            .count();
        (sprites, loaded.sheet.rgba.len())
    }

    /// The two games of a PSP card at the PSP's size: a sheet its chip reads where it lies.
    #[test]
    fn two_games_at_a_console_size_make_a_sheet_a_console_reads() {
        let art = ["a.chd", "b.chd"].map(|source| Art {
            source: source.into(),
            name: "pic1",
            picture: flat(480, 272),
            logo: Some(flat(320, 176)),
        });
        let sheet = build(art, 2, true, 1.0).sheet;
        assert_eq!(sheet.width % 4, 0, "{}", sheet.width);
        assert!(sheet.width <= 512 && sheet.height <= 8192);
        assert!(sheet.rgba.len() <= CONSOLE_SHEET, "{} B", sheet.rgba.len());
    }

    #[test]
    fn the_route_look_draws_from_hand_made_rows_at_a_console_size() {
        let (desktop, desktop_bytes) = drawn(route::PIXELS, route::PIXELS);
        let (small, small_bytes) = drawn(1.0, 1.0);
        assert!(desktop > 10, "{desktop} sprites");
        assert_eq!(
            small, desktop,
            "every letter and shape resolves at 1 pixel a unit"
        );
        assert!(small_bytes * 2 < desktop_bytes);
    }

    /// The texts a route launcher draws at `pixels`, with `quit` for its quit word.
    fn texts(pixels: f32, quit: &str) -> Vec<(String, f32)> {
        let rows = vec![Candidate {
            source: "data/images/a.chd".into(),
            name: "a.chd".into(),
            platform: oag_disc::Platform::Psp,
            serial: Some("UCUS98712".into()),
            state: State::Playable(oag_pulse::TITLE),
        }];
        let art = [Art {
            source: "data/images/a.chd".into(),
            name: "pic1",
            picture: flat(480, 272),
            logo: None,
        }];
        let loaded = build(art, 1, true, pixels);
        let mut table = oag_ui::strings::project_table(None);
        table.merge(
            [("OAG_LAUNCHER_QUIT".to_string(), quit.to_string())]
                .into_iter()
                .collect(),
        );
        let words = super::super::cards::Words::from_table(&table);
        let mut chooser = Chooser::new(rows)
            .with_cards(words, Default::default())
            .with_route(true)
            .with_art_pixels(pixels);
        for (source, name) in &loaded.pictures {
            chooser.set_picture(source, name);
        }
        chooser.set_stage(0.0, 0.0, true);
        for _ in 0..200 {
            chooser.tick_clock();
        }
        chooser
            .draw(&loaded.sheet)
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Text { text, scale, .. } => Some((text, scale)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_console_with_no_quit_word_has_no_quit_hint() {
        let footer = |quit: &str| {
            texts(1.0, quit)
                .into_iter()
                .find(|(text, _)| text.contains("START"))
                .expect("the footer")
                .0
        };
        assert!(footer("ESCAPE QUIT").ends_with("ESCAPE QUIT"));
        assert!(footer("").ends_with("START"), "{:?}", footer(""));
    }

    #[test]
    fn small_text_is_whole_pixels_under_two_a_grid_unit() {
        // At 3 pixels a unit the face keeps its own size, though no whole number of pixels.
        for (pixels, whole) in [(1.0, true), (3.0, false)] {
            let scales: Vec<f32> = texts(pixels, "QUIT").iter().map(|(_, s)| *s).collect();
            assert!(!scales.is_empty());
            assert_eq!(
                scales.iter().all(|s| (s * pixels).fract() == 0.0),
                whole,
                "{pixels}: {scales:?}"
            );
        }
    }
}

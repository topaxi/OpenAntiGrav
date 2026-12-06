//! Steam's library artwork from the title's own system art.
//!
//! The picture is read from the player's own disc, as the chooser's card does
//! (`oag_source::art`), cropped to each size Steam draws and written into the
//! player's own Steam folder when they ask for the shortcut. Nothing is
//! shipped, downloaded or kept anywhere else. A title with no picture gets no
//! artwork, and the shortcut is added anyway.

use oag_source::art::{Art, Picture};
use oag_steam::{ArtFile, Artwork};

const HERO: (u32, u32) = (1920, 620);
const WIDE: (u32, u32) = (460, 215);
const PORTRAIT: (u32, u32) = (600, 900);
const ICON: (u32, u32) = (256, 256);

/// The artwork `source`'s picture makes, empty when it has none.
#[must_use]
pub fn build(source: &str) -> Artwork {
    oag_source::art::read(source, crate::launcher::backdrop::decode)
        .map(|art| from_art(&art))
        .unwrap_or_default()
}

/// [`build`] over an already-read picture.
#[must_use]
pub fn from_art(art: &Art) -> Artwork {
    let png = |size: (u32, u32), pixels: Vec<u8>| {
        Some(ArtFile::png(oag_texture::png::encode_rgba(
            size.0, size.1, &pixels,
        )))
    };
    let crop = |size| png(size, cover(&art.picture, art.logo.as_ref(), size));
    Artwork {
        hero: crop(HERO),
        wide: crop(WIDE),
        portrait: png(
            PORTRAIT,
            portrait(&art.picture, art.logo.as_ref(), PORTRAIT),
        ),
        icon: crop(ICON),
    }
}

/// A portrait capsule from a landscape picture: the whole picture across the middle, on a
/// darkened, blurred enlargement of itself that fills the rest. A centre crop of 16:9 into 2:3
/// would throw away most of the picture.
#[must_use]
pub fn portrait(picture: &Picture, logo: Option<&Picture>, size: (u32, u32)) -> Vec<u8> {
    let small = (size.0 / 25, size.1 / 25);
    let blurred = Picture {
        width: small.0.max(1),
        height: small.1.max(1),
        rgba: resample(picture, (small.0.max(1), small.1.max(1)), Fit::Cover),
    };
    let mut out = resample(&blurred, size, Fit::Stretch);
    for px in out.as_chunks_mut::<4>().0 {
        for channel in &mut px[..3] {
            *channel = (u16::from(*channel) * 11 / 25) as u8;
        }
    }
    let height = (u64::from(size.0) * u64::from(picture.height) / u64::from(picture.width.max(1)))
        .clamp(1, u64::from(size.1)) as u32;
    let front = cover(picture, logo, (size.0, height));
    blend(
        &mut out,
        size.0,
        &front,
        (size.0, height),
        (0, (size.1 - height) / 2),
    );
    out
}

/// `picture` scaled to fill `size` (the overflow cropped evenly), with `logo`
/// drawn over its left-centre when the picture has no wordmark of its own.
#[must_use]
pub fn cover(picture: &Picture, logo: Option<&Picture>, size: (u32, u32)) -> Vec<u8> {
    let mut out = resample(picture, size, Fit::Cover);
    if let Some(logo) = logo {
        let width = (size.0 * 45 / 100).max(1);
        let height = (u64::from(logo.height) * u64::from(width) / u64::from(logo.width)) as u32;
        if height > 0 && height <= size.1 {
            let scaled = resample(logo, (width, height), Fit::Stretch);
            let (x0, y0) = (size.0 / 20, (size.1 - height) / 2);
            blend(&mut out, size.0, &scaled, (width, height), (x0, y0));
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Fit {
    Cover,
    Stretch,
}

/// Box-averages when shrinking and interpolates when enlarging.
fn resample(src: &Picture, size: (u32, u32), fit: Fit) -> Vec<u8> {
    let (sw, sh) = (src.width as f32, src.height as f32);
    let (dw, dh) = (size.0 as f32, size.1 as f32);
    let (crop_w, crop_h) = match fit {
        Fit::Stretch => (sw, sh),
        Fit::Cover => {
            let scale = (dw / sw).max(dh / sh);
            (dw / scale, dh / scale)
        }
    };
    let (ox, oy) = ((sw - crop_w) / 2.0, (sh - crop_h) / 2.0);
    let (step_x, step_y) = (crop_w / dw, crop_h / dh);
    let mut out = Vec::with_capacity((size.0 * size.1 * 4) as usize);
    for y in 0..size.1 {
        for x in 0..size.0 {
            let (x0, y0) = (ox + x as f32 * step_x, oy + y as f32 * step_y);
            out.extend(sample(src, x0, y0, step_x, step_y));
        }
    }
    out
}

fn texel(src: &Picture, x: i64, y: i64) -> [f32; 4] {
    let x = x.clamp(0, i64::from(src.width) - 1) as usize;
    let y = y.clamp(0, i64::from(src.height) - 1) as usize;
    let at = (y * src.width as usize + x) * 4;
    let p = &src.rgba[at..at + 4];
    let a = f32::from(p[3]);
    [
        f32::from(p[0]) * a,
        f32::from(p[1]) * a,
        f32::from(p[2]) * a,
        a,
    ]
}

/// One output pixel: the source rectangle `(x, y, w, h)` averaged with
/// premultiplied alpha, or a bilinear read when the rectangle is under a texel.
fn sample(src: &Picture, x: f32, y: f32, w: f32, h: f32) -> [u8; 4] {
    let mut sum = [0.0_f32; 4];
    let mut weight = 0.0_f32;
    if w <= 1.0 && h <= 1.0 {
        let (cx, cy) = (x + w / 2.0 - 0.5, y + h / 2.0 - 0.5);
        let (ix, iy) = (cx.floor(), cy.floor());
        let (fx, fy) = (cx - ix, cy - iy);
        for (dx, dy, k) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let t = texel(src, ix as i64 + dx, iy as i64 + dy);
            for i in 0..4 {
                sum[i] += t[i] * k;
            }
            weight += k;
        }
    } else {
        let (x1, y1) = (x + w, y + h);
        for ty in (y.floor() as i64)..(y1.ceil() as i64) {
            for tx in (x.floor() as i64)..(x1.ceil() as i64) {
                let cover_x = (x1.min(tx as f32 + 1.0) - x.max(tx as f32)).max(0.0);
                let cover_y = (y1.min(ty as f32 + 1.0) - y.max(ty as f32)).max(0.0);
                let k = cover_x * cover_y;
                let t = texel(src, tx, ty);
                for i in 0..4 {
                    sum[i] += t[i] * k;
                }
                weight += k;
            }
        }
    }
    let alpha = sum[3] / weight.max(f32::EPSILON);
    if alpha <= 0.0 {
        return [0, 0, 0, 0];
    }
    let to_u8 = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    [
        to_u8(sum[0] / sum[3]),
        to_u8(sum[1] / sum[3]),
        to_u8(sum[2] / sum[3]),
        to_u8(alpha),
    ]
}

/// Straight-alpha source-over of `top` onto `base`.
fn blend(base: &mut [u8], base_w: u32, top: &[u8], top_size: (u32, u32), at: (u32, u32)) {
    for y in 0..top_size.1 {
        for x in 0..top_size.0 {
            let s = ((y * top_size.0 + x) * 4) as usize;
            let d = (((at.1 + y) * base_w + at.0 + x) * 4) as usize;
            let a = f32::from(top[s + 3]) / 255.0;
            let back = f32::from(base[d + 3]) / 255.0;
            let out_a = a + back * (1.0 - a);
            if out_a <= 0.0 {
                continue;
            }
            for i in 0..3 {
                let c =
                    (f32::from(top[s + i]) * a + f32::from(base[d + i]) * back * (1.0 - a)) / out_a;
                base[d + i] = c.round().clamp(0.0, 255.0) as u8;
            }
            base[d + 3] = (out_a * 255.0).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Picture {
        Picture {
            width: w,
            height: h,
            rgba: rgba.repeat((w * h) as usize),
        }
    }

    #[test]
    fn every_size_is_the_size_steam_draws() {
        let art = Art {
            name: "pic1",
            picture: solid(480, 272, [10, 20, 30, 255]),
            logo: None,
        };
        let made = from_art(&art);
        assert!(made.hero.is_some() && made.wide.is_some());
        assert!(made.portrait.is_some() && made.icon.is_some());
        for (px, size) in [
            (cover(&art.picture, None, HERO), HERO),
            (cover(&art.picture, None, PORTRAIT), PORTRAIT),
        ] {
            assert_eq!(px.len(), (size.0 * size.1 * 4) as usize);
            assert_eq!(&px[..4], &[10, 20, 30, 255]);
        }
    }

    #[test]
    fn a_wide_picture_is_cropped_not_squeezed_into_a_portrait() {
        let mut picture = solid(400, 100, [0, 0, 255, 255]);
        for y in 0..100_usize {
            for x in 150..250_usize {
                picture.rgba[(y * 400 + x) * 4..][..4].copy_from_slice(&[255, 0, 0, 255]);
            }
        }
        let px = cover(&picture, None, (100, 100));
        assert_eq!(&px[(50 * 100 + 50) * 4..][..4], &[255, 0, 0, 255]);
        assert_eq!(&px[..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn a_portrait_shows_the_whole_picture_over_a_darkened_backdrop() {
        let picture = solid(160, 90, [200, 100, 50, 255]);
        let px = portrait(&picture, None, (100, 150));
        assert_eq!(px.len(), 100 * 150 * 4);
        let middle = (75 * 100 + 50) * 4;
        assert_eq!(&px[middle..middle + 4], &[200, 100, 50, 255]);
        let top = &px[..4];
        assert!(top[0] < 100 && top[3] == 255, "{top:?}");
        let top_of_picture = (((150 - 56) / 2 + 3) * 100 + 50) * 4;
        assert_eq!(&px[top_of_picture..top_of_picture + 3], &[200, 100, 50]);
    }

    #[test]
    fn a_logo_is_drawn_over_the_picture() {
        let picture = solid(100, 100, [0, 0, 0, 255]);
        let logo = solid(10, 10, [255, 255, 255, 255]);
        let px = cover(&picture, Some(&logo), (200, 200));
        let at = (100 * 200 + 40) * 4;
        assert_eq!(&px[at..at + 3], &[255, 255, 255]);
        assert_eq!(&px[..3], &[0, 0, 0]);
    }

    #[test]
    fn a_title_with_no_picture_gets_no_artwork() {
        let made = build("/nonexistent/source");
        assert!(made.hero.is_none() && made.icon.is_none());
    }
}

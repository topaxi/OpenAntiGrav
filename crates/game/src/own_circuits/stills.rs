//! An own circuit's pictures, cut to the shape of the disc circuit's still cards.

use std::path::{Path, PathBuf};

use oag_hud::sprite::DecodedImage;
use oag_ui_screens::picker::card::{Pixels, cut};
use oag_ui_screens::picker::slideshow::Slideshow;

/// The most pictures the disc's chain stacks: `image_01` to `image_04`.
pub(crate) const MOST: usize = 4;

/// Puts `pictures` in the place of the donor circuit's stills: `show` is trimmed to as many
/// cards as there are readable pictures, their blobs leave `blobs` and the cards cut from the
/// pictures are returned to be packed under the same names. The shape and size of each card are
/// the donor still's own. A picture that will not read is left out and named in the log, never
/// replaced by another.
pub(crate) fn take(
    show: &mut Slideshow,
    blobs: &mut Vec<oag_raceplay::ship_select::show::Still>,
    donor: &str,
    pictures: &[PathBuf],
) -> Vec<DecodedImage> {
    let slots: Vec<String> = (1..=MOST)
        .map(|n| format!(r"{donor}\FE\image_{n:02}.mip"))
        .collect();
    let donors: Vec<Option<Vec<u8>>> = slots
        .iter()
        .map(|src| {
            blobs
                .iter()
                .find(|(s, _)| s.eq_ignore_ascii_case(src))
                .map(|(_, bytes)| bytes.clone())
        })
        .collect();
    let cards: Vec<DecodedImage> = pictures
        .iter()
        .take(MOST)
        .filter_map(|path| {
            read(path)
                .map_err(|why| log::warn!("{}: preview picture: {why}", path.display()))
                .ok()
        })
        .zip(&slots)
        .zip(&donors)
        .filter_map(|((picture, src), donor)| {
            let mask = donor.as_deref()?;
            let mask = oag_texture::decode::decode_named(src, mask)
                .map_err(|why| log::warn!("{src}: {why}"))
                .ok()?;
            let rgba = cut(
                Pixels {
                    width: mask.width,
                    height: mask.height,
                    rgba: &mask.rgba,
                },
                Pixels {
                    width: picture.width,
                    height: picture.height,
                    rgba: &picture.rgba,
                },
            )?;
            Some(DecodedImage {
                src: src.clone(),
                width: mask.width,
                height: mask.height,
                rgba,
                quad_extent: None,
                quad_centre: None,
                blend: None,
            })
        })
        .collect();
    show.limit_cards(cards.len());
    blobs.retain(|(src, _)| !slots.iter().any(|slot| slot.eq_ignore_ascii_case(src)));
    cards
}

fn read(path: &Path) -> Result<DecodedImage, String> {
    crate::loading::track::decode_png(path)
}

//! An own circuit's pictures, cut to the shape of the disc circuit's still cards.

use std::path::{Path, PathBuf};

use oag_hud::sprite::DecodedImage;
use oag_ui_screens::picker::card::{Pixels, cut, plain};
use oag_ui_screens::picker::slideshow::Slideshow;

/// The most pictures the disc's chain stacks: `image_01` to `image_04`.
pub(crate) const MOST: usize = 4;

/// The disc card's size, for a donor still that will not read.
const CARD: (u32, u32) = (256, 128);

/// Puts `pictures` in the place of the donor circuit's stills: `show` is trimmed to as many
/// cards as there are readable pictures, their blobs leave `blobs` and the cards cut from the
/// pictures are returned to be packed under the same names. The shape and size of each card are
/// the donor still's own; where the disc has none, or it will not decode, the picture is drawn
/// plain and `report` says so. A picture that will not read is left out and named in the log,
/// never replaced by another.
pub(crate) fn take(
    show: &mut Slideshow,
    blobs: &mut Vec<oag_raceplay::ship_select::show::Still>,
    donor: &str,
    pictures: &[PathBuf],
    report: &mut Vec<String>,
) -> Vec<DecodedImage> {
    let slots: Vec<String> = (1..=MOST)
        .map(|n| format!(r"{donor}\FE\image_{n:02}.mip"))
        .collect();
    let readable = pictures.iter().take(MOST).filter_map(|path| {
        read(path)
            .map_err(|why| log::warn!("{}: preview picture: {why}", path.display()))
            .ok()
    });
    let cards: Vec<DecodedImage> = readable
        .zip(&slots)
        .filter_map(|(picture, src)| {
            let mask = blobs
                .iter()
                .find(|(s, _)| s.eq_ignore_ascii_case(src))
                .and_then(|(_, bytes)| {
                    oag_texture::decode::decode_sniffed(bytes)
                        .map_err(|why| report.push(format!("{src}: {why}")))
                        .ok()
                });
            card(src, mask.as_ref(), &picture, report)
        })
        .collect();
    show.limit_cards(cards.len());
    blobs.retain(|(src, _)| !slots.iter().any(|slot| slot.eq_ignore_ascii_case(src)));
    cards
}

/// `picture` as the card packed under `src`: in the shape of `mask`, or plain without one.
fn card(
    src: &str,
    mask: Option<&oag_texture::decode::Picture>,
    picture: &DecodedImage,
    report: &mut Vec<String>,
) -> Option<DecodedImage> {
    let ours = Pixels {
        width: picture.width,
        height: picture.height,
        rgba: &picture.rgba,
    };
    let shaped = mask.and_then(|mask| {
        let top_down = mask.clone().into_top_down_rgba();
        let shape = Pixels {
            width: mask.width,
            height: mask.height,
            rgba: &top_down,
        };
        Some((mask.width, mask.height, cut(shape, ours)?))
    });
    let (width, height, rgba) = match shaped {
        Some(shaped) => shaped,
        None => {
            report.push(format!(
                "{src}: no disc card to shape it, the picture is drawn without border or mask"
            ));
            (CARD.0, CARD.1, plain(CARD.0, CARD.1, ours)?)
        }
    };
    Some(DecodedImage {
        src: src.to_string(),
        width,
        height,
        rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    })
}

fn read(path: &Path) -> Result<DecodedImage, String> {
    crate::loading::track::decode_png(path)
}

#[cfg(test)]
mod tests;

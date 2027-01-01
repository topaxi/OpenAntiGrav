//! A data folder's card picture, `art.bin`: the disc's system picture and logo, decoded and
//! scaled by the converter, as [`oag_source::art::read`] found them. The console builds the
//! launcher's sheet from it, since which other games the card holds is not known earlier.
//!
//! Layout, little-endian: the picture's name (a length byte and the bytes), a byte saying
//! whether a logo follows, then each picture as `u32` width, `u32` height and RGBA8.

use oag_source::art::{Art, Picture};
use oag_texture::box_average::box_average;

pub const FILE: &str = "art.bin";

/// The widest a picture and a logo are kept, the widest the launcher draws them at one pixel
/// a grid unit (`oag_ui_screens::shell::launcher::art`).
const PICTURE_WIDTH: u32 = 400;
const LOGO_WIDTH: u32 = 200;

/// The names a system picture can have.
const NAMES: [&str; 3] = ["pic0", "pic1", "title"];

fn narrowed(picture: Picture, widest: u32) -> Picture {
    if picture.width <= widest {
        return picture;
    }
    let height = (picture.height * widest / picture.width).max(1);
    Picture {
        rgba: box_average(&picture.rgba, picture.width, picture.height, widest, height),
        width: widest,
        height,
    }
}

/// `art` as the file holds it.
#[must_use]
pub fn bytes(art: Art) -> Vec<u8> {
    let mut out = vec![art.name.len() as u8];
    out.extend_from_slice(art.name.as_bytes());
    out.push(u8::from(art.logo.is_some()));
    let pictures = std::iter::once(narrowed(art.picture, PICTURE_WIDTH))
        .chain(art.logo.map(|logo| narrowed(logo, LOGO_WIDTH)));
    for picture in pictures {
        out.extend_from_slice(&picture.width.to_le_bytes());
        out.extend_from_slice(&picture.height.to_le_bytes());
        out.extend_from_slice(&picture.rgba);
    }
    out
}

fn take<'a>(bytes: &mut &'a [u8], length: usize) -> Option<&'a [u8]> {
    let (head, tail) = bytes.split_at_checked(length)?;
    *bytes = tail;
    Some(head)
}

fn picture(bytes: &mut &[u8]) -> Option<Picture> {
    let width = u32::from_le_bytes(take(bytes, 4)?.try_into().ok()?);
    let height = u32::from_le_bytes(take(bytes, 4)?.try_into().ok()?);
    let length = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    Some(Picture {
        width,
        height,
        rgba: take(bytes, length)?.to_vec(),
    })
}

/// The picture a file holds, `None` where it does not read.
#[must_use]
pub fn read(mut bytes: &[u8]) -> Option<Art> {
    let length = usize::from(*take(&mut bytes, 1)?.first()?);
    let name = take(&mut bytes, length)?;
    let name = NAMES.into_iter().find(|known| known.as_bytes() == name)?;
    let logo = *take(&mut bytes, 1)?.first()? != 0;
    let drawn = picture(&mut bytes)?;
    Some(Art {
        name,
        picture: drawn,
        logo: if logo {
            Some(picture(&mut bytes)?)
        } else {
            None
        },
    })
}

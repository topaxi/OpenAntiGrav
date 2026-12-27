//! A picture read out of the program on the player's own disc
//! (`docs/architecture/adr/0136-pictures-inside-a-program-are-read-from-the-players-disc.md`):
//! only the palette and texels, checked against their CRC-32 before use.

use std::sync::{Arc, Mutex};

use oag_disc::DiscImage;
use oag_title::save_icon::ProgramPicture;

use crate::Archives;
use crate::blob_source::BlobSource;

/// Bytes of the 16-colour RGBA palette, which the texels follow.
const PALETTE: usize = 64;

/// Where a source's files are, for a file that is in none of its archives.
#[derive(Debug)]
pub(crate) struct Home {
    /// The source as it was named: a disc image or a directory.
    pub(crate) source: String,
    /// The image, already open, of a disc source.
    pub(crate) disc: Option<Arc<Mutex<DiscImage>>>,
}

impl Home {
    fn file(&self, path: &str) -> crate::Result<BlobSource> {
        match &self.disc {
            Some(disc) => BlobSource::on_disc(disc, &self.source, path),
            None => BlobSource::open_file(&std::path::Path::new(&self.source).join(path)),
        }
    }
}

impl Archives {
    /// The picture as tinted RGBA rows with its width and height. Each pressing's offset is
    /// read in turn, only as many bytes as the picture has.
    ///
    /// # Errors
    ///
    /// A line for the loader report: the program is not there, or none of the offsets holds the
    /// picture.
    pub fn program_picture(
        &mut self,
        picture: &ProgramPicture,
    ) -> Result<(Vec<u8>, u32, u32), String> {
        let ProgramPicture {
            path,
            width,
            height,
            ..
        } = *picture;
        let row = width as usize / 2;
        let length = PALETTE + row * height as usize;
        let mut file = self
            .home
            .file(path)
            .map_err(|why| format!("{path}: {why}"))?;
        for &offset in picture.offsets {
            // A program too short for an offset is just another pressing.
            let Ok(bytes) = file.read(offset, length as u64) else {
                continue;
            };
            if bytes.len() == length && oag_formats::crc32::crc32(&bytes) == picture.crc32 {
                return Ok((decode(&bytes, row, height, picture.tint), width, height));
            }
        }
        Err(format!("{path} does not hold the picture known of it"))
    }
}

fn decode(bytes: &[u8], row: usize, height: u32, tint: [u8; 3]) -> Vec<u8> {
    let (palette, texels) = bytes.split_at(PALETTE);
    let texels = oag_formats::swizzle::unswizzle(texels, row, height as usize);
    texels
        .iter()
        .flat_map(|byte| [byte & 0xf, byte >> 4])
        .flat_map(|index| {
            let colour = &palette[usize::from(index) * 4..][..4];
            let tinted = |channel: usize| {
                let product = u16::from(colour[channel]) * u16::from(tint[channel]);
                ((product + 127) / 255) as u8
            };
            [tinted(0), tinted(1), tinted(2), colour[3]]
        })
        .collect()
}

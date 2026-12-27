//! Reads logical sectors out of a raw `.iso` file.

use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::mount::{self, ImageFile};
use crate::source::{SECTOR_SIZE, SectorSource, check_range};

/// A flat ISO file exposed as a sector source.
#[derive(Debug)]
pub struct RawSource {
    file: BufReader<ImageFile>,
    path: PathBuf,
    sector_count: u32,
    /// Where `file` stands, unknown after a failed read.
    at: Option<u64>,
}

impl RawSource {
    /// Opens a raw ISO file.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let file = mount::open(&path).map_err(|e| Error::io(&path, e))?;
        let len = mount::len(&file).map_err(|e| Error::io(&path, e))?;

        // Truncated final sectors are ignored rather than rejected. A partially
        // downloaded image should still list what it does contain.
        let sector_count = u32::try_from(len / SECTOR_SIZE as u64).unwrap_or(u32::MAX);

        Ok(Self {
            file: BufReader::new(file),
            path,
            sector_count,
            at: Some(0),
        })
    }

    /// The path this source was opened from.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Fills `out` from the start of sector `lba`, in one read where it is larger than the
    /// buffer. A read that follows the last one keeps what is buffered: a plain seek drops it,
    /// which turns a run of sectors into one device request each.
    fn read_at_sector(&mut self, lba: u32, out: &mut [u8]) -> Result<()> {
        let offset = u64::from(lba) * SECTOR_SIZE as u64;
        match self.at.take() {
            // Both are under 2^43 (a 32-bit count of sectors), so the difference fits.
            Some(at) => self.file.seek_relative(offset as i64 - at as i64),
            None => self.file.seek(SeekFrom::Start(offset)).map(drop),
        }
        .and_then(|()| self.file.read_exact(out))
        .map_err(|e| Error::io(&self.path, e))?;
        self.at = Some(offset + out.len() as u64);
        Ok(())
    }
}

impl SectorSource for RawSource {
    fn sector_count(&self) -> u32 {
        self.sector_count
    }

    fn read_sector(&mut self, lba: u32, buf: &mut [u8]) -> Result<()> {
        // `assert`, not `debug_assert`: this was the quiet half of a contract
        // the CHD source already panicked on, so in release a short or long
        // buffer read across a sector boundary and returned wrong data with
        // `Ok`. See `SectorSource::read_sector`.
        assert_eq!(
            buf.len(),
            SECTOR_SIZE,
            "read_sector needs a buffer of exactly one sector"
        );
        if lba >= self.sector_count {
            return Err(Error::SectorOutOfRange {
                sector: lba,
                total: self.sector_count,
            });
        }

        self.read_at_sector(lba, buf)
    }

    fn read_sectors(&mut self, lba: u32, count: u32) -> Result<Vec<u8>> {
        check_range(self.sector_count, lba, count)?;
        // Saturated, as the trait's own `read_sectors`: never a wrapped, short buffer.
        let mut out = vec![0u8; (count as usize).saturating_mul(SECTOR_SIZE)];
        self.read_at_sector(lba, &mut out)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs and single sectors in any order give the image's own bytes, a run that reaches
    /// its end included.
    #[test]
    fn runs_and_single_sectors_read_the_image_in_any_order() {
        const SECTORS: usize = 24;
        let image: Vec<u8> = (0..SECTORS * SECTOR_SIZE)
            .map(|i| (i / 7 + i / SECTOR_SIZE) as u8)
            .collect();
        let dir = oag_testdata::scratch::dir("raw-source");
        let path = dir.join("image.iso");
        std::fs::write(&path, &image).expect("the image");
        let mut source = RawSource::open(&path).expect("opens");
        for (lba, count) in [
            (0, 1),
            (1, 1),
            (2, 9),
            (11, 1),
            (5, 2),
            (12, 1),
            (13, 1),
            (3, 0),
            (14, 10),
            (0, 24),
            (23, 1),
        ] {
            let want = &image[lba * SECTOR_SIZE..(lba + count) * SECTOR_SIZE];
            let got = source
                .read_sectors(lba as u32, count as u32)
                .expect("the run");
            assert_eq!(got, want, "run {lba}+{count}");
            if count == 1 {
                let mut one = [0u8; SECTOR_SIZE];
                source
                    .read_sector(lba as u32, &mut one)
                    .expect("the sector");
                assert_eq!(one, want, "sector {lba}");
            }
        }
        assert!(source.read_sectors(23, 2).is_err(), "past the end");
    }
}

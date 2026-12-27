//! Stands in for `chd_source.rs` on the console targets (`psp`, `horizon`): no CHD opens.

use std::convert::Infallible;
use std::path::Path;

use crate::error::{Error, Result};
use crate::source::SectorSource;

/// A sector source over a CHD, of which these targets have none.
#[derive(Debug)]
pub struct ChdSource {
    never: Infallible,
}

impl ChdSource {
    /// Refuses every path.
    ///
    /// # Errors
    ///
    /// Always [`Error::ChdUnread`].
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Err(Error::ChdUnread {
            path: path.as_ref().to_path_buf(),
        })
    }
}

impl SectorSource for ChdSource {
    fn read_sector(&mut self, _lba: u32, _buf: &mut [u8]) -> Result<()> {
        match self.never {}
    }

    fn sector_count(&self) -> u32 {
        match self.never {}
    }
}

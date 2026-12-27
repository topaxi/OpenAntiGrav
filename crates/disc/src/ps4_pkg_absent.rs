//! Stands in for `ps4_pkg/` on the console targets (`psp`, `horizon`): no package opens.

use std::convert::Infallible;
use std::path::Path;

use crate::error::{Error, Result};
use crate::package::{PackageFile, PackageSource};

/// The magic a PS4 package starts with.
pub const MAGIC: &[u8; 4] = b"\x7fCNT";

/// `None`: no `PARAM.SFO` is read.
#[must_use]
pub fn category(_path: &Path) -> Option<String> {
    None
}

/// `None`, as [`category`].
#[must_use]
pub fn title_id(_path: &Path) -> Option<String> {
    None
}

/// The package's header.
pub mod header {
    use std::path::Path;

    /// `pic1.png`.
    pub const PIC1_PNG: u32 = 0x1006;
    /// `pic0.png`.
    pub const PIC0_PNG: u32 = 0x1220;

    /// `None`: no header is read.
    #[must_use]
    pub fn content_id(_path: &Path) -> Option<String> {
        None
    }

    /// `None`, as [`content_id`].
    #[must_use]
    pub fn header_entry(_path: &Path, _id: u32) -> Option<Vec<u8>> {
        None
    }
}

/// A package and the patch beside it.
pub mod set {
    use std::path::{Path, PathBuf};

    pub use super::Ps4Set;

    /// The package alone.
    #[must_use]
    pub fn siblings(path: &Path) -> Vec<PathBuf> {
        vec![path.to_path_buf()]
    }
}

/// A mounted package, of which these targets have none.
#[derive(Debug)]
pub struct Ps4Set {
    never: Infallible,
}

impl Ps4Set {
    /// Refuses every path.
    ///
    /// # Errors
    ///
    /// Always [`Error::Ps4PkgUnread`].
    pub fn open(path: &Path) -> Result<Self> {
        Err(Error::Ps4PkgUnread {
            path: path.to_path_buf(),
        })
    }
}

impl PackageSource for Ps4Set {
    fn files(&self) -> &[PackageFile] {
        match self.never {}
    }

    fn read(&mut self, _index: usize, _offset: u64, _len: u64) -> Result<Vec<u8>> {
        match self.never {}
    }
}

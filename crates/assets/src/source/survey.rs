//! Title-independent survey of a disc image or directory source.
//!
//! Opening a source when the caller does not yet know which title it belongs to
//! tries several [`Title`]s in turn (`oag_source::title::open_unlayered`). Running
//! [`Survey::of`] once shares the disc open, ISO 9660 walk, and serial read across
//! every candidate title instead of repeating them per title.

use std::sync::{Arc, Mutex};

use oag_disc::{DiscImage, Platform};

use super::{collect, package_title_id, platform_of};
use crate::Result;
use crate::blob_source::POISONED;

/// What a source holds and says about itself, before matching any title's archives.
#[derive(Debug)]
pub struct Survey {
    pub(super) platform: Platform,
    pub(super) files: Vec<String>,
    pub(super) disc: Option<Arc<Mutex<DiscImage>>>,
    pub(super) serial: Option<String>,
}

impl Survey {
    /// Walks `source` (a directory or disc image) once and identifies its platform and serial.
    ///
    /// A directory is walked and identified from the files it turned out to hold — it carries
    /// no disc serial to check. A disc image is opened once, identified, and kept inside the
    /// returned [`Survey`] so every archive mounted against it shares the one handle.
    ///
    /// # Errors
    ///
    /// Propagates a disc image that fails to open, identify, or enumerate.
    pub fn of(source: &str) -> Result<Self> {
        let path = std::path::Path::new(source);
        if path.is_dir() {
            let mut files = Vec::new();
            collect(path, "", &mut files);
            // Sorted so that two candidates matching the same role resolve the same
            // way on every filesystem, rather than in readdir order.
            files.sort();
            let platform = platform_of(&files);
            let serial = package_title_id(path, &files);
            return Ok(Self {
                platform,
                files,
                disc: None,
                serial,
            });
        }

        let disc = Arc::new(Mutex::new(DiscImage::open(source)?));
        let info = disc.lock().expect(POISONED).identify()?;
        let files = disc
            .lock()
            .expect(POISONED)
            .entries()?
            .iter()
            .filter(|entry| !entry.is_directory)
            .map(|entry| entry.path.clone())
            .collect();
        // Handed back rather than dropped here so every archive mounted behind
        // it shares the entry list and CHD handle it just opened.
        Ok(Self {
            platform: info.platform,
            files,
            disc: Some(disc),
            serial: info.serial,
        })
    }
}

//! Where an archive's bytes come from, whichever container they are in.
//!
//! Both the [WAD](crate::Archive) and the [PSARC](crate::psarc) reader want the
//! same thing underneath: a lazy `(offset, len)` read into a file on disc or
//! into one entry of a disc image. Neither container may be slurped - a
//! `Data.wad` is 315 MiB, a `DATA02.PSARC` more - and on a CHD every read costs
//! decompression, so this is the layer that keeps both of them seeking.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use oag_disc::DiscImage;

use crate::archive::split_disc_spec;
use crate::{Error, Result};

/// What a poisoned lock means here: a *previous* read of this image panicked
/// while holding it. The image is not corrupt - it is a read-only file handle -
/// but the panic that got us here is the real failure and this is not the place
/// to paper over it.
pub(crate) const POISONED: &str = "a previous read of this disc image panicked";

/// Where an archive's bytes come from.
///
/// Both variants read lazily; see the module docs for why that is not an
/// optimisation.
pub(crate) enum BlobSource {
    File {
        file: std::fs::File,
        len: u64,
        path: PathBuf,
    },
    /// A server extraction's stand-in for an archive: only the ranges a load read.
    /// Chosen by the file's first bytes, never by its name (`crate::sparse`).
    Sparse {
        sparse: crate::sparse::Sparse,
        file: std::fs::File,
        path: PathBuf,
    },
    Disc {
        /// **Shared, so the containers of one disc are one open image.**
        ///
        /// `Archives::open` mounts two archives off a Pulse disc and eight off
        /// a Wipeout HD one, and each used to own a `DiscImage` of its own: a
        /// separate file handle, a separate ISO 9660 walk, and - the part that
        /// costs - a separate single-hunk CHD cache, so a caller alternating
        /// `Data.wad` and `FE.wad` thrashed two caches that never saw each
        /// other's hunks. One image behind them all fixes both.
        ///
        /// Measured on `Archives::open`, five opens, best of, 2026-09-09:
        ///
        /// | image | before | after |
        /// | --- | --- | --- |
        /// | `pulse-ps2-eu.chd`, 3.7 GB | 47.2 ms | **17.9 ms** |
        /// | `pulse-psp-eu.chd` | 27.5 ms | **10.0 ms** |
        ///
        /// Both on a CHD with no extract beside it, which is where this shows:
        /// `oag_testdata::image` hands a test a raw `.iso` when one exists, and
        /// a raw walk is 0.05 ms either way.
        ///
        /// `Arc<Mutex<_>>` rather than `Rc<RefCell<_>>`, and not by preference:
        /// `oag_game::boot` sends an `Archives` into the thread it loads media
        /// on, so this has to be `Send`. An uncontended lock is tens of
        /// nanoseconds against a CHD hunk decompression, and the containers
        /// sharing this are read one at a time from the one thread that owns
        /// them, so it is uncontended in practice.
        disc: Arc<Mutex<DiscImage>>,
        entry: oag_disc::Entry,
    },
}

impl BlobSource {
    /// Another handle on the same bytes, with a read position of its own.
    pub(crate) fn reopen(&self) -> Result<Self> {
        match self {
            Self::File { path, .. } | Self::Sparse { path, .. } => Self::open_file(path),
            Self::Disc { disc, entry } => Ok(Self::Disc {
                disc: Arc::clone(disc),
                entry: entry.clone(),
            }),
        }
    }

    pub(crate) fn len(&self) -> u64 {
        match self {
            Self::File { len, .. } => *len,
            Self::Sparse { sparse, .. } => sparse.len(),
            Self::Disc { entry, .. } => entry.size,
        }
    }

    /// Whether this is an entry of a compressed disc image (a CHD), whose every read decodes
    /// hunks.
    pub(crate) fn compressed_image(&self) -> bool {
        match self {
            Self::File { .. } | Self::Sparse { .. } => false,
            Self::Disc { disc, .. } => disc
                .lock()
                .is_ok_and(|image| image.container() == oag_disc::image::Container::Chd),
        }
    }

    /// Where the archive starts in its image file, for an entry of a raw disc image.
    pub(crate) fn image_offset(&self) -> Option<u64> {
        let Self::Disc { disc, entry } = self else {
            return None;
        };
        let raw = disc.lock().ok()?.container() == oag_disc::image::Container::RawIso;
        raw.then(|| u64::from(entry.lba) * 2048)
    }

    pub(crate) fn read(&mut self, offset: u64, len: u64) -> Result<Vec<u8>> {
        let at = web_time::Instant::now();
        let read = self.read_range(offset, len);
        if let Ok(bytes) = &read {
            crate::load_trace::note_source_read(bytes.len() as u64, at.elapsed());
        }
        read
    }

    fn read_range(&mut self, offset: u64, len: u64) -> Result<Vec<u8>> {
        let len = len.min(self.len().saturating_sub(offset));
        if crate::record::active() {
            let total = self.len();
            match &*self {
                Self::File { path, .. } | Self::Sparse { path, .. } => {
                    crate::record::note(&path.to_string_lossy(), total, offset, len);
                }
                Self::Disc { entry, .. } => {
                    crate::record::note(&entry.path, total, offset, len);
                }
            }
        }
        match self {
            Self::Sparse { sparse, file, path } => {
                note_file_read(path);
                sparse.read(file, offset, len)?.ok_or_else(|| {
                    crate::record::note_miss(format!(
                        "{} {offset}..{}",
                        path.display(),
                        offset + len
                    ));
                    Error::NotExtracted {
                        archive: path.display().to_string(),
                        offset,
                        len,
                    }
                })
            }
            Self::File { file, path, .. } => {
                use std::io::{Read, Seek, SeekFrom};
                note_file_read(path);
                file.seek(SeekFrom::Start(offset))?;
                // Saturated: a read this build cannot hold fails loudly, never short.
                let mut buf = vec![0u8; usize::try_from(len).unwrap_or(usize::MAX)];
                file.read_exact(&mut buf)?;
                Ok(buf)
            }
            Self::Disc { disc, entry } => Ok(disc
                .lock()
                .expect(POISONED)
                .read_entry_range(entry, offset, len)?),
        }
    }

    /// Opens `spec`, either a path to a container file or
    /// `<image>:<path-on-disc>`.
    ///
    /// Splitting on the last colon rather than the first keeps Windows drive
    /// letters working.
    pub(crate) fn open(spec: &str) -> Result<Self> {
        if let Some((image, inner)) = split_disc_spec(spec) {
            let disc = Arc::new(Mutex::new(DiscImage::open(image)?));
            return Self::on_disc(&disc, image, inner);
        }

        let path = PathBuf::from(spec);
        if path.extension().is_none() {
            // A bare word is far more likely to be a mistyped disc spec than a
            // real file, and the error is much more useful this way.
            return Err(Error::BadSpec(spec.to_string()));
        }
        Self::open_file(&path)
    }

    /// Opens a container file that is already known to be one, bypassing
    /// spec parsing. See [`crate::Archive::open_file`].
    /// One entry of an image that is **already open**, sharing it.
    ///
    /// `image` is carried only to name the disc in [`Error::NotOnDisc`]; the
    /// bytes all come from `disc`. See [`Self::Disc`]'s own docs for why the
    /// sharing is the point.
    pub(crate) fn on_disc(disc: &Arc<Mutex<DiscImage>>, image: &str, inner: &str) -> Result<Self> {
        let entry = disc
            .lock()
            .expect(POISONED)
            .entries()?
            .iter()
            .find(|e| !e.is_directory && e.path.eq_ignore_ascii_case(inner))
            .cloned()
            .ok_or_else(|| Error::NotOnDisc {
                image: image.to_string(),
                path: inner.to_string(),
            })?;
        Ok(Self::Disc {
            disc: Arc::clone(disc),
            entry,
        })
    }

    pub(crate) fn open_file(path: &Path) -> Result<Self> {
        use std::io::Read;
        oag_thread::frame::note_read("archive open", format_args!("{}", path.display()));
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        let mut head = [0u8; 4];
        if file.read_exact(&mut head).is_ok() && crate::sparse::Sparse::is_sparse(&head) {
            // The table only: a range's bytes are read when asked for, like `File`'s.
            let sparse = crate::sparse::Sparse::parse(&path.display().to_string(), &mut file)?;
            return Ok(Self::Sparse {
                sparse,
                file,
                path: path.to_path_buf(),
            });
        }
        Ok(Self::File {
            file,
            len,
            path: path.to_path_buf(),
        })
    }
}

/// A read of an archive that is a file of its own; a disc's are reported by `oag-disc`.
fn note_file_read(path: &Path) {
    oag_thread::frame::note_read("archive read", format_args!("{}", path.display()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_thread_hears_of_a_loose_archive_being_opened_and_read() {
        let dir = oag_testdata::scratch::dir("blob-source-frame");
        let path = dir.child("loose.bin");
        std::fs::write(&*path, [7u8; 64]).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                oag_thread::frame::frame_began();
                let mut source = BlobSource::open_file(&path).unwrap();
                assert_eq!(oag_thread::frame::reads(), 1, "the open");
                source.read(0, 16).unwrap();
                assert_eq!(oag_thread::frame::reads(), 2, "the read");
            });
        });
    }
}

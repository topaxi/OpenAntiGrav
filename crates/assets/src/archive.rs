//! One WAD archive, on the filesystem or inside a disc image.

use oag_formats::wad::{self, Compression, Directory};

use crate::blob_source::BlobSource;

use crate::{Error, Result};

/// A WAD archive with its directory parsed.
pub struct Archive {
    source: BlobSource,
    label: String,
    directory: Directory,
}

impl std::fmt::Debug for Archive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Archive")
            .field("label", &self.label)
            .field("entries", &self.directory.entries.len())
            .finish()
    }
}

impl Archive {
    /// Opens `spec`, either a path to a `.wad` or `<image>:<path-on-disc>`.
    ///
    /// Splitting on the last colon rather than the first keeps Windows drive
    /// letters working.
    pub fn open(spec: &str) -> Result<Self> {
        let source = BlobSource::open(spec)?;
        Self::from_source(source, spec.to_string())
    }

    /// Opens a file that is already known to be one, bypassing spec parsing.
    ///
    /// [`Archive::open`] takes a *spec*, and a spec is ambiguous: a last colon
    /// means `<image>:<path-on-disc>`, and a missing extension means a mistyped
    /// one. Both readings are right for something a user typed and wrong for a
    /// path the program found itself - a pack in `data/dlc/Pulse: Mirage Pack/`
    /// would be read as a disc image, and one renamed to plain `PACK3` would be
    /// refused unopened. A caller walking a directory already knows it has a
    /// file, so it should not have to spell it in a syntax that can mean
    /// something else. See [`crate::dlc`].
    ///
    /// # Errors
    ///
    /// The file not opening, or its directory not parsing.
    pub fn open_file(path: &std::path::Path) -> Result<Self> {
        Self::from_source(BlobSource::open_file(path)?, path.display().to_string())
    }

    pub(crate) fn from_source(mut source: BlobSource, label: String) -> Result<Self> {
        let header = source.read(0, wad::HEADER_LEN as u64)?;
        let count = Directory::peek_entry_count(&header).map_err(|source| Error::BadDirectory {
            archive: label.clone(),
            source,
        })?;

        let bytes = source.read(0, Directory::directory_len(count))?;
        let directory =
            Directory::parse(&bytes, Some(source.len())).map_err(|source| Error::BadDirectory {
                archive: label.clone(),
                source,
            })?;

        Ok(Self {
            source,
            label,
            directory,
        })
    }

    /// How this archive was named, for error messages.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Total size of the archive itself: the file's length, or the disc
    /// entry's.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.source.len()
    }

    /// Whether the archive is empty. Always `false`: a zero-length file
    /// would have failed to parse a directory in [`Archive::open`].
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The parsed directory.
    #[must_use]
    pub fn directory(&self) -> &Directory {
        &self.directory
    }

    /// Index of the entry with this name hash.
    #[must_use]
    pub fn index_of_hash(&self, hash: u32) -> Option<usize> {
        self.directory
            .entries
            .iter()
            .position(|e| e.name_hash == hash)
    }

    /// Index of the entry with this name.
    #[must_use]
    pub fn index_of_name(&self, name: &str) -> Option<usize> {
        self.index_of_hash(wad::hash_name(name))
    }

    /// Whether an entry with this name exists.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.index_of_name(name).is_some()
    }

    /// Reads and decompresses entry `index`.
    pub fn read(&mut self, index: usize) -> Result<Vec<u8>> {
        let entry = *self.entry(index)?;
        let raw = self
            .source
            .read(u64::from(entry.offset), u64::from(entry.size))?;
        self.decode(index, &entry, raw)
    }

    /// Reads entry `index` exactly as stored, without decompressing.
    ///
    /// For diagnostics that need the compressed bytes themselves, such as
    /// checking where an LZSS stream's reader actually stopped.
    pub fn read_raw(&mut self, index: usize) -> Result<Vec<u8>> {
        let entry = *self.entry(index)?;
        self.source
            .read(u64::from(entry.offset), u64::from(entry.size))
    }

    /// Reads the first `len` bytes of entry `index` exactly as stored, never
    /// decompressing and never clamping to the entry's own size.
    ///
    /// Unlike [`Archive::peek`], this never falls back to a full decompressed
    /// read for a compressed entry: it is for callers that specifically want
    /// the stored bytes, such as inspecting a type tag that lives at the
    /// start of the compressed stream. Reading past a short entry into the
    /// next blob's padding is deliberate, not a bug: it matches what a naive
    /// fixed-size peek at a raw offset actually sees.
    pub fn peek_raw(&mut self, index: usize, len: u64) -> Result<Vec<u8>> {
        let entry = *self.entry(index)?;
        self.source.read(u64::from(entry.offset), len)
    }

    /// Reads and decompresses the entry with this name hash.
    pub fn read_hash(&mut self, hash: u32) -> Result<Vec<u8>> {
        let index = self.index_of_hash(hash).ok_or_else(|| Error::NoSuchEntry {
            archive: self.label.clone(),
            hash,
            name: None,
        })?;
        self.read(index)
    }

    /// Reads and decompresses the entry with this name.
    ///
    /// Names use the game's own spelling, backslashes included, for example
    /// `Data\Movies\Intro.PMF`.
    pub fn read_name(&mut self, name: &str) -> Result<Vec<u8>> {
        let index = self.index_for_name(name)?;
        self.read(index)
    }

    /// Whether reading `name` costs a decode: the entry is stored compressed, or the archive
    /// sits on a compressed disc image (a CHD's hunks). `false` for a name it does not hold.
    #[must_use]
    pub fn costs_decode(&self, name: &str) -> bool {
        self.index_of_name(name)
            .and_then(|index| self.directory.entries.get(index))
            .is_some_and(|entry| entry.is_compressed() || self.source.compressed_image())
    }

    /// [`Archive::peek`] by name.
    ///
    /// # Errors
    ///
    /// As [`Archive::read_name`].
    pub fn peek_name(&mut self, name: &str, len: u64) -> Result<Vec<u8>> {
        let index = self.index_for_name(name)?;
        self.peek(index, len)
    }

    /// Reads `len` bytes starting `offset` bytes into entry `index`.
    ///
    /// [`Archive::peek`] answers "what is at the start of this blob"; this
    /// answers "what is at *this point* in it", which is what streaming a blob
    /// too large to hold needs. The `.PMF` movies are the case in reach: `peek`
    /// gets the 2048-byte header that says what the stream is, and this gets a
    /// chunk from the middle of the megabytes that follow without holding the
    /// whole movie. It works on them because every entry in every PSP archive
    /// is stored verbatim; the PS2 archives are LZSS throughout, and are what
    /// the compression error below exists for.
    ///
    /// `offset` counts from the start of the entry's own bytes, not from the
    /// start of the archive. Following [`oag_disc::DiscImage::read_entry_range`],
    /// which this ends up calling for a disc-backed archive, a range running
    /// past the end of the entry is a short read rather than an error, and an
    /// `offset` past the end returns an empty vector. Clamping happens against
    /// the *entry*, so unlike [`Archive::peek_raw`] this never runs on into the
    /// next blob.
    ///
    /// # Errors
    ///
    /// A compressed entry is refused outright with
    /// [`Error::RangeIntoCompressed`], before any I/O happens: an LZSS stream
    /// has no meaning at a byte offset, and returning the bytes stored there
    /// would be returning noise.
    pub fn read_range(&mut self, index: usize, offset: u64, len: u64) -> Result<Vec<u8>> {
        let entry = *self.entry(index)?;
        if entry.compression != Compression::None {
            return Err(Error::RangeIntoCompressed {
                archive: self.label.clone(),
                index,
                compression: entry.compression.to_string(),
            });
        }
        if offset >= u64::from(entry.size) {
            return Ok(Vec::new());
        }
        let len = len.min(u64::from(entry.size) - offset);
        self.source.read(u64::from(entry.offset) + offset, len)
    }

    /// Reads `len` bytes starting `offset` bytes into the entry with this name.
    ///
    /// The named form of [`Archive::read_range`]; the same rules about
    /// clamping and compression apply.
    pub fn read_range_name(&mut self, name: &str, offset: u64, len: u64) -> Result<Vec<u8>> {
        let index = self.index_for_name(name)?;
        self.read_range(index, offset, len)
    }

    /// Reads the first `len` bytes of an entry, decompressed.
    ///
    /// The point of this is headers. A `.PMF`'s parameters live in its first
    /// 2048 bytes and the file is megabytes long, so peeking is worth a
    /// dedicated call. A stored entry reads only those bytes, and an LZSS one
    /// (every blob in the PS2's archives) decodes only as much of its stream as
    /// they take: a literal costs nine bits and a match at least six a byte, so
    /// `len` bytes never need more than `ceil(9 * len / 8) + 1` of it. A zlib
    /// entry is read whole. A corrupt stream past the bytes asked for is not
    /// seen here; [`Archive::read`] still refuses it.
    pub fn peek(&mut self, index: usize, len: u64) -> Result<Vec<u8>> {
        let entry = *self.entry(index)?;
        match entry.compression {
            Compression::None => self
                .source
                .read(u64::from(entry.offset), len.min(u64::from(entry.size))),
            Compression::Lzss => {
                let want = len.min(u64::from(entry.size_uncompressed));
                let need = (want * 9).div_ceil(8) + 1;
                let raw = self
                    .source
                    .read(u64::from(entry.offset), need.min(u64::from(entry.size)))?;
                oag_formats::lzss::decompress(&raw, want as usize).map_err(|e| Error::BadBlob {
                    archive: self.label.clone(),
                    index,
                    message: e.to_string(),
                })
            }
            Compression::Zlib => {
                let all = self.read(index)?;
                let take = usize::try_from(len).unwrap_or(usize::MAX).min(all.len());
                Ok(all[..take].to_vec())
            }
        }
    }

    /// [`Archives::stored_in_image`](crate::Archives::stored_in_image) for this archive.
    pub(crate) fn stored_in_image(&self, name: &str) -> Option<(u64, u64)> {
        let entry = self.entry(self.index_of_name(name)?).ok()?;
        if !matches!(entry.compression, Compression::None) {
            return None;
        }
        let at = self.source.image_offset()? + u64::from(entry.offset);
        Some((at, u64::from(entry.size)))
    }

    /// Uncompressed length of an entry, from the directory.
    pub fn entry_len(&self, index: usize) -> Result<u32> {
        Ok(self.entry(index)?.size_uncompressed)
    }

    /// Resolves a name to an index, reporting the name as well as the hash it
    /// failed to match. A directory holds no names, so the caller's spelling is
    /// the only clue an error message can offer.
    fn index_for_name(&self, name: &str) -> Result<usize> {
        let hash = wad::hash_name(name);
        self.index_of_hash(hash).ok_or_else(|| Error::NoSuchEntry {
            archive: self.label.clone(),
            hash,
            name: Some(name.to_string()),
        })
    }

    fn entry(&self, index: usize) -> Result<&wad::Entry> {
        self.directory
            .entries
            .get(index)
            .ok_or_else(|| Error::NoSuchIndex {
                archive: self.label.clone(),
                count: self.directory.entries.len(),
                index,
            })
    }

    fn decode(&self, index: usize, entry: &wad::Entry, raw: Vec<u8>) -> Result<Vec<u8>> {
        match entry.compression {
            Compression::None => Ok(raw),
            Compression::Lzss => {
                let want = entry.size_uncompressed as usize;
                let out =
                    oag_formats::lzss::decompress(&raw, want).map_err(|e| Error::BadBlob {
                        archive: self.label.clone(),
                        index,
                        message: e.to_string(),
                    })?;
                // A length mismatch means the decoder is wrong even though it
                // did not error, which is the failure worth catching.
                if out.len() != want {
                    return Err(Error::BadBlob {
                        archive: self.label.clone(),
                        index,
                        message: format!("produced {} bytes, declared {want}", out.len()),
                    });
                }
                Ok(out)
            }
            Compression::Zlib => {
                let want = entry.size_uncompressed as usize;
                let out = wad::decompress_zlib(&raw).map_err(|message| Error::BadBlob {
                    archive: self.label.clone(),
                    index,
                    message,
                })?;
                if out.len() != want {
                    return Err(Error::BadBlob {
                        archive: self.label.clone(),
                        index,
                        message: format!("produced {} bytes, declared {want}", out.len()),
                    });
                }
                Ok(out)
            }
        }
    }
}

/// Splits `<image>:<path>`, or returns `None` for a plain path.
#[must_use]
pub fn split_disc_spec(spec: &str) -> Option<(&str, &str)> {
    let (image, inner) = spec.rsplit_once(':')?;
    // A bare Windows drive letter is not a disc spec.
    if image.len() < 2 || inner.is_empty() {
        return None;
    }
    Some((image, inner))
}

#[cfg(test)]
mod tests;

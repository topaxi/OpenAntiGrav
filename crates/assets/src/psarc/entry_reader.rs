//! One entry of a PSARC read by offset, on a handle of its own: a movie played without
//! holding it.

use std::sync::Arc;

use oag_formats::psarc;
use oag_video::mp4::ReadAt;

use super::{Archive, Parsed};
use crate::blob_source::BlobSource;
use crate::{Error, Result};

/// [`Archive::entry_reader`]'s reader. Keeps the last block it inflated.
pub struct EntryReader {
    source: BlobSource,
    parsed: Arc<Parsed>,
    index: usize,
    size: u64,
    block: Option<(usize, Vec<u8>)>,
}

impl std::fmt::Debug for EntryReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryReader")
            .field("index", &self.index)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Archive {
    /// A reader of entry `index` that shares nothing mutable with this archive, so it can be
    /// read on another thread while this one is in use.
    ///
    /// # Errors
    ///
    /// An index the archive does not have, or its file not opening again.
    pub fn entry_reader(&self, index: usize) -> Result<EntryReader> {
        let entry =
            self.parsed
                .directory
                .entries
                .get(index)
                .ok_or_else(|| Error::BadPsarcDirectory {
                    archive: self.label.clone(),
                    source: psarc::Error::NoSuchEntry {
                        index,
                        entries: self.parsed.directory.len(),
                    },
                })?;
        Ok(EntryReader {
            size: entry.size,
            source: self.source.reopen()?,
            parsed: Arc::clone(&self.parsed),
            index,
            block: None,
        })
    }
}

impl EntryReader {
    /// Blocks `first..first + count`, inflated.
    fn blocks(&mut self, first: usize, count: usize) -> std::result::Result<Vec<u8>, String> {
        let directory = &self.parsed.directory;
        let (offset, len) = directory
            .entry_span_range(self.index, first, count)
            .map_err(|e| e.to_string())?;
        let stored = self.source.read(offset, len).map_err(|e| e.to_string())?;
        directory
            .read_entry_span(self.index, first, count, &stored)
            .map_err(|e| e.to_string())
    }
}

impl ReadAt for EntryReader {
    fn len(&self) -> u64 {
        self.size
    }

    fn read_at(&mut self, offset: u64, len: usize) -> std::result::Result<Vec<u8>, String> {
        let end = offset
            .checked_add(len as u64)
            .filter(|&end| end <= self.size)
            .ok_or_else(|| format!("{len} bytes at {offset} are outside the entry"))?;
        let mut out = Vec::with_capacity(len);
        if len == 0 {
            return Ok(out);
        }
        let block_size = u64::from(self.parsed.directory.header.block_size.max(1));
        let first = (offset / block_size) as usize;
        let last = ((end - 1) / block_size) as usize;
        let mut lead = (offset % block_size) as usize;
        let mut from = first;
        // A read that starts in the block the last one ended in does not read it again.
        if let Some((held, bytes)) = &self.block
            && *held == first
        {
            let take = (bytes.len() - lead).min(len);
            out.extend_from_slice(&bytes[lead..lead + take]);
            lead = 0;
            from += 1;
        }
        if from <= last {
            let bytes = self.blocks(from, last - from + 1)?;
            let take = (len - out.len()).min(bytes.len().saturating_sub(lead));
            out.extend_from_slice(&bytes[lead..lead + take]);
            let tail = (last - from) * block_size as usize;
            self.block = Some((last, bytes[tail.min(bytes.len())..].to_vec()));
        }
        if out.len() != len {
            return Err(format!(
                "{len} bytes at {offset} came back as {}",
                out.len()
            ));
        }
        Ok(out)
    }
}

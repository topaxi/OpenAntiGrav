//! A movie read a piece at a time: its index out of the `moov` box alone, through [`ReadAt`],
//! so a player never holds the file.

use std::ops::Range;

use super::{Error, Header, RawBox, parse_avcc, parse_moov, ranges_of, sample_table_in};

fn refused(e: Error) -> String {
    e.to_string()
}

/// The bytes of a movie, read by offset.
pub trait ReadAt: std::fmt::Debug + Send {
    /// The file's length.
    fn len(&self) -> u64;

    /// Whether it is empty.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `len` bytes at `offset`.
    ///
    /// # Errors
    ///
    /// A range outside the file, or a read that fails, with why.
    fn read_at(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, String>;
}

impl ReadAt for Vec<u8> {
    fn len(&self) -> u64 {
        Vec::len(self) as u64
    }

    fn read_at(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, String> {
        usize::try_from(offset)
            .ok()
            .and_then(|at| self.get(at..at.checked_add(len)?))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| format!("{len} bytes at {offset} are outside the file"))
    }
}

/// What a movie holds, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    pub header: Header,
    /// The video track's `avcC` body, an H.264 decoder's setup.
    pub avcc: Vec<u8>,
    /// Each video sample's byte range in the file, in decode order.
    pub samples: Vec<Range<u64>>,
}

/// The longest `moov` read: the disc's are under 1 MiB.
const MOOV_LIMIT: u64 = 16 << 20;

/// Reads a movie's [`Index`]: the top-level box headers, then the `moov` box. Nothing of
/// `mdat` is read.
///
/// # Errors
///
/// A read that fails, or what [`super::parse`] and [`super::video_samples`] refuse.
pub fn index(reader: &mut dyn ReadAt) -> Result<Index, String> {
    let file_len = reader.len();
    let file = usize::try_from(file_len).map_err(|_| refused(Error::BoxTruncated { at: 0 }))?;
    if file < 8 {
        return Err(refused(Error::TooShort { got: file }));
    }
    let mut at = 0u64;
    let mut moov = None;
    while at < file_len {
        let left = file_len - at;
        let head = reader.read_at(at, left.min(16) as usize)?;
        let (size, kind) = box_size(&head, left)
            .ok_or_else(|| refused(Error::BoxTruncated { at: at as usize }))?;
        if at == 0 && &kind != b"ftyp" {
            return Err(refused(Error::NotMp4));
        }
        if &kind == b"moov" {
            moov = Some((at, size));
        }
        at += size;
    }
    let (at, size) = moov.ok_or_else(|| refused(Error::MissingBox(*b"moov")))?;
    if size > MOOV_LIMIT {
        return Err(refused(Error::BoxTruncated { at: at as usize }));
    }
    let blob = reader.read_at(at, size as usize)?;
    let header_len = if blob.starts_with(&1u32.to_be_bytes()) {
        16
    } else {
        8
    };
    let moov = RawBox {
        kind: *b"moov",
        start: 0,
        body_start: header_len,
        body_end: blob.len(),
    };
    let header = parse_moov(&blob, &moov).map_err(refused)?;
    let stbl = sample_table_in(&blob, &moov, b"vide")
        .map_err(refused)?
        .ok_or_else(|| refused(Error::NoVideoTrack))?;
    let avcc = super::find(&blob, &stbl, b"stsd")
        .and_then(|stsd| parse_avcc(&blob, &stsd))
        .map_err(refused)?;
    let samples = ranges_of(&blob, &stbl, file)
        .map_err(refused)?
        .into_iter()
        .map(|r| r.start as u64..r.end as u64)
        .collect();
    Ok(Index {
        header,
        avcc,
        samples,
    })
}

/// A box's declared size and kind from its first bytes, `left` being what the file has from
/// the box's start; `None` for a size that does not fit (ISO/IEC 14496-12 §4.2).
fn box_size(head: &[u8], left: u64) -> Option<(u64, [u8; 4])> {
    let size32 = u32::from_be_bytes(head.get(0..4)?.try_into().ok()?);
    let kind: [u8; 4] = head.get(4..8)?.try_into().ok()?;
    let (size, header) = match size32 {
        1 => (u64::from_be_bytes(head.get(8..16)?.try_into().ok()?), 16),
        0 => (left, 8),
        n => (u64::from(n), 8),
    };
    (size >= header && size <= left).then_some((size, kind))
}

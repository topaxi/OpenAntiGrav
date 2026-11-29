//! An MPEG-1/2 video elementary stream (ISO/IEC 13818-2), as far as a decoder
//! needs it cut: where each picture's bytes start and end, and what the first
//! sequence header declares. The PS2's `.PSS` carries one in its `0xe0` stream
//! (`docs/formats/pss.md`).
//!
//! No picture is decoded here.

use std::ops::Range;

/// `sequence_header_code`'s last byte.
const SEQUENCE_HEADER: u8 = 0xb3;
/// `sequence_end_code`'s last byte.
const SEQUENCE_END: u8 = 0xb7;

/// What a stream's first sequence header declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sequence {
    /// `horizontal_size_value`.
    pub width: u32,
    /// `vertical_size_value`.
    pub height: u32,
    /// The rate `frame_rate_code` names (Table 6-4), numerator first.
    pub frame_rate: (u64, u64),
}

/// Every start code's position (of its `00 00 01`) and the byte after it.
fn start_codes(es: &[u8]) -> impl Iterator<Item = (usize, u8)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        while at + 3 < es.len() {
            if es[at] == 0 && es[at + 1] == 0 && es[at + 2] == 1 {
                let found = (at, es[at + 3]);
                at += 4;
                return Some(found);
            }
            at += 1;
        }
        None
    })
}

/// Reads the first sequence header; `None` when there is none or it names a
/// forbidden frame rate.
#[must_use]
pub fn sequence(es: &[u8]) -> Option<Sequence> {
    let (at, _) = start_codes(es).find(|&(_, code)| code == SEQUENCE_HEADER)?;
    let b = es.get(at + 4..at + 8)?;
    let width = (u32::from(b[0]) << 4) | (u32::from(b[1]) >> 4);
    let height = ((u32::from(b[1]) & 0x0f) << 8) | u32::from(b[2]);
    let frame_rate = match b[3] & 0x0f {
        1 => (24_000, 1001),
        2 => (24, 1),
        3 => (25, 1),
        4 => (30_000, 1001),
        5 => (30, 1),
        6 => (50, 1),
        7 => (60_000, 1001),
        8 => (60, 1),
        _ => return None,
    };
    Some(Sequence {
        width,
        height,
        frame_rate,
    })
}

/// Cuts the stream into one range per coded picture, the way FFmpeg's
/// `mpegvideo` parser does: a picture runs from where the previous one ended
/// through its last slice, and ends at the first start code after a slice that
/// is not one (a picture, GOP or sequence header, user data, an extension).
/// A `sequence_end_code` stays on the picture before it.
///
/// Headers between two pictures go with the second, which is where a decoder
/// reads them. Field pictures, which this disc does not carry, would come out
/// one range per field.
#[must_use]
pub fn pictures(es: &[u8]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_slices = false;
    for (at, code) in start_codes(es) {
        let slice = (0x01..=0xaf).contains(&code);
        if in_slices && !slice {
            let end = if code == SEQUENCE_END { at + 4 } else { at };
            out.push(start..end);
            start = end;
            in_slices = false;
        } else if slice {
            in_slices = true;
        }
    }
    if in_slices {
        out.push(start..es.len());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A two-picture stream: sequence header, GOP, picture, slice, picture,
    /// slice, sequence end.
    fn stream() -> Vec<u8> {
        let mut es = Vec::new();
        // 480x272, aspect 1, frame_rate_code 3 (25 Hz).
        es.extend_from_slice(&[0, 0, 1, 0xb3, 0x1e, 0x01, 0x10, 0x13, 0xff]);
        es.extend_from_slice(&[0, 0, 1, 0xb8, 0x00, 0x08]);
        es.extend_from_slice(&[0, 0, 1, 0x00, 0x00, 0x0f]);
        es.extend_from_slice(&[0, 0, 1, 0x01, 0xaa, 0xbb]);
        es.extend_from_slice(&[0, 0, 1, 0x00, 0x00, 0x4f]);
        es.extend_from_slice(&[0, 0, 1, 0x01, 0xcc]);
        es.extend_from_slice(&[0, 0, 1, 0xb7]);
        es
    }

    #[test]
    fn the_sequence_header_gives_size_and_rate() {
        assert_eq!(
            sequence(&stream()),
            Some(Sequence {
                width: 480,
                height: 272,
                frame_rate: (25, 1),
            })
        );
    }

    #[test]
    fn each_picture_ends_at_the_first_header_after_its_slices() {
        let es = stream();
        let pictures = pictures(&es);
        assert_eq!(pictures, [0..27, 27..42]);
        assert_eq!(&es[27..31], [0, 0, 1, 0x00]);
        assert!(es[..42].ends_with(&[0, 0, 1, 0xb7]));
    }
}

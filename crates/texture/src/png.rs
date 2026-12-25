//! A PNG writer for what this engine saves: screenshots, photos and decoded assets.
//!
//! The picture goes through the `png` crate. [`Level::Fast`] gives a fifth to two fifths of the
//! raw RGBA size on 1080p and 4K race frames and is what [`encode_rgba`] and
//! [`encode_rgba_with`] use. [`Level::Balanced`] is 8 to 20% smaller still and ten times slower,
//! for a caller that does not wait for the file ([`encode_rgba_at`];
//! `docs/formats/shot-png.md`, "Compression").
//!
//! A file can carry **extra chunks** ([`encode_rgba_with`]) and be read back chunk by chunk
//! ([`chunks`]): a screenshot's metadata travels in an `iTXt` text chunk ([`itxt`]) and a
//! private ancillary one.

/// How hard the picture is deflated. Both are lossless.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// For a caller that waits for the file.
    Fast,
    /// Smaller and about ten times slower, for a write off the caller's thread.
    Balanced,
}

/// Encodes RGBA8888 pixels as a PNG at [`Level::Fast`].
///
/// `pixels` must be `width * height * 4` bytes, row-major from the top left.
///
/// # Panics
///
/// Panics if `pixels` is the wrong length, or either dimension is zero.
#[must_use]
pub fn encode_rgba(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    encode_rgba_with(width, height, pixels, &[])
}

/// [`encode_rgba`], with `extra` chunks written between `IDAT` and `IEND` as `(type, data)`.
///
/// A reader that does not know a chunk skips it when its type is ancillary (first letter
/// lowercase), which is what every extra chunk here must be.
///
/// # Panics
///
/// As [`encode_rgba`]; and on an `extra` type whose first letter is uppercase, which a decoder
/// would be bound to refuse.
#[must_use]
pub fn encode_rgba_with(
    width: u32,
    height: u32,
    pixels: &[u8],
    extra: &[([u8; 4], Vec<u8>)],
) -> Vec<u8> {
    encode_rgba_at(width, height, pixels, extra, Level::Fast)
}

/// [`encode_rgba_with`] at the given [`Level`].
///
/// # Panics
///
/// As [`encode_rgba_with`].
#[must_use]
pub fn encode_rgba_at(
    width: u32,
    height: u32,
    pixels: &[u8],
    extra: &[([u8; 4], Vec<u8>)],
    level: Level,
) -> Vec<u8> {
    assert!(width > 0 && height > 0, "zero-sized image");
    assert_eq!(
        pixels.len(),
        width as usize * height as usize * 4,
        "pixel buffer does not match the given dimensions"
    );

    for (kind, _) in extra {
        assert!(
            kind[0].is_ascii_lowercase(),
            "an extra chunk must be ancillary"
        );
    }
    write(width, height, pixels, extra, level).expect("writing a PNG into memory cannot fail")
}

fn write(
    width: u32,
    height: u32,
    pixels: &[u8],
    extra: &[([u8; 4], Vec<u8>)],
    level: Level,
) -> Result<Vec<u8>, ::png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut out, width, height);
    encoder.set_color(::png::ColorType::Rgba);
    encoder.set_depth(::png::BitDepth::Eight);
    encoder.set_compression(match level {
        Level::Fast => ::png::Compression::Fast,
        Level::Balanced => ::png::Compression::Balanced,
    });
    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels)?;
    for (kind, data) in extra {
        writer.write_chunk(::png::chunk::ChunkType(*kind), data)?;
    }
    writer.finish()?;
    Ok(out)
}

/// The `iTXt` chunk's type.
pub const ITXT: [u8; 4] = *b"iTXt";

/// An uncompressed, untranslated UTF-8 `iTXt` chunk's data: `keyword`, then `text`.
///
/// # Panics
///
/// On a keyword that is empty, over 79 bytes, or holds a NUL.
#[must_use]
pub fn itxt(keyword: &str, text: &str) -> Vec<u8> {
    assert!(
        !keyword.is_empty() && keyword.len() <= 79 && !keyword.contains('\0'),
        "a PNG text keyword is 1 to 79 bytes with no NUL"
    );
    let mut data = Vec::with_capacity(keyword.len() + text.len() + 5);
    data.extend(keyword.as_bytes());
    // NUL, compression flag 0 (text is stored as it stands), method 0, an empty language tag,
    // an empty translated keyword.
    data.extend([0, 0, 0, 0, 0]);
    data.extend(text.as_bytes());
    data
}

/// The text of an uncompressed `iTXt` chunk whose keyword is `keyword`, from [`chunks`]'s data.
#[must_use]
pub fn itxt_text<'a>(data: &'a [u8], keyword: &str) -> Option<&'a str> {
    let rest = data.strip_prefix(keyword.as_bytes())?.strip_prefix(&[0])?;
    let (&[compressed, _method], rest) = rest.split_first_chunk::<2>()?;
    if compressed != 0 {
        return None;
    }
    let rest = &rest[rest.iter().position(|&b| b == 0)? + 1..];
    let rest = &rest[rest.iter().position(|&b| b == 0)? + 1..];
    std::str::from_utf8(rest).ok()
}

/// Why [`chunks`] stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkError {
    /// Not a PNG: the eight signature bytes are missing.
    Signature,
    /// A chunk runs past the end of the file.
    Truncated,
    /// A chunk's CRC does not match its bytes.
    Crc,
}

impl std::fmt::Display for ChunkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Signature => "not a PNG (bad signature)",
            Self::Truncated => "the PNG is cut short",
            Self::Crc => "a PNG chunk fails its checksum",
        })
    }
}

impl std::error::Error for ChunkError {}

/// A chunk read back: its type and data.
pub type Chunk<'a> = ([u8; 4], &'a [u8]);

/// Every chunk of `png` in order as `(type, data)`, each checked against its CRC.
///
/// # Errors
///
/// [`ChunkError`] for a file that is not a whole PNG; nothing is returned of a damaged one.
pub fn chunks(png: &[u8]) -> Result<Vec<Chunk<'_>>, ChunkError> {
    let mut rest = png
        .strip_prefix(b"\x89PNG\r\n\x1a\n")
        .ok_or(ChunkError::Signature)?;
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (head, after) = rest.split_first_chunk::<8>().ok_or(ChunkError::Truncated)?;
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind = [head[4], head[5], head[6], head[7]];
        if after.len() < len + 4 {
            return Err(ChunkError::Truncated);
        }
        let (data, after) = after.split_at(len);
        let (stored, after) = after
            .split_first_chunk::<4>()
            .ok_or(ChunkError::Truncated)?;
        let mut crc = Crc32::new();
        crc.update(&kind);
        crc.update(data);
        if crc.finish().to_be_bytes() != *stored {
            return Err(ChunkError::Crc);
        }
        out.push((kind, data));
        rest = after;
    }
    Ok(out)
}

/// The text of the first `iTXt` chunk whose keyword is `keyword`, stored or compressed. `None`
/// for a file that carries none, or is not a whole PNG.
///
/// # Errors
///
/// In words, for text over `limit` bytes (counted after decompression), or that will not
/// decompress or is not UTF-8.
#[must_use]
pub fn text_chunk(png: &[u8], keyword: &str, limit: usize) -> Option<Result<String, &'static str>> {
    let found = chunks(png).ok()?;
    let data = found.iter().find_map(|(kind, data)| {
        (*kind == ITXT)
            .then(|| data.strip_prefix(keyword.as_bytes())?.strip_prefix(&[0]))
            .flatten()
    })?;
    Some(itxt_body(data, limit))
}

/// The text after an `iTXt` chunk's keyword.
fn itxt_body(rest: &[u8], limit: usize) -> Result<String, &'static str> {
    use std::io::Read as _;
    const BAD: &str = "its text chunk is malformed";
    let (&[compressed, method], rest) = rest.split_first_chunk::<2>().ok_or(BAD)?;
    let after_nul = |bytes: &[u8]| bytes.iter().position(|&b| b == 0).map(|at| at + 1);
    let rest = &rest[after_nul(rest).ok_or(BAD)?..];
    let rest = &rest[after_nul(rest).ok_or(BAD)?..];
    let text = match (compressed, method) {
        (0, _) => rest.to_vec(),
        (1, 0) => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(rest)
                .take(limit as u64 + 1)
                .read_to_end(&mut out)
                .map_err(|_| "its text chunk will not decompress")?;
            out
        }
        _ => return Err(BAD),
    };
    if text.len() > limit {
        return Err("its text chunk is too long");
    }
    String::from_utf8(text).map_err(|_| "its text chunk is not UTF-8")
}

/// `png` carrying `text` in an uncompressed `iTXt` chunk under `keyword`, before the picture
/// data and in place of any text already under that keyword. Every other chunk is kept byte for
/// byte, so no pixel is encoded again.
///
/// # Errors
///
/// [`ChunkError`] for a file that is not a whole PNG.
///
/// # Panics
///
/// As [`itxt`].
pub fn with_text_chunk(png: &[u8], keyword: &str, text: &str) -> Result<Vec<u8>, ChunkError> {
    let found = chunks(png)?;
    let mut out = png[..8].to_vec();
    let mut at = 8;
    let mut written = false;
    for (kind, data) in found {
        let whole = &png[at..at + data.len() + 12];
        at += whole.len();
        let ours = (kind == ITXT || kind == *b"tEXt" || kind == *b"zTXt")
            && data
                .strip_prefix(keyword.as_bytes())
                .is_some_and(|rest| rest.first() == Some(&0));
        if kind == *b"IDAT" && !written {
            chunk(&mut out, &ITXT, &itxt(keyword, text));
            written = true;
        }
        if !ours {
            out.extend_from_slice(whole);
        }
    }
    Ok(out)
}

/// `png` with every ancillary chunk left out: the picture alone, so two files of the same pixels
/// are the same bytes whatever description each carries. A file that is not a whole PNG comes
/// back as it was.
#[must_use]
pub fn picture_only(png: &[u8]) -> Vec<u8> {
    let Ok(found) = chunks(png) else {
        return png.to_vec();
    };
    let mut out = png[..8].to_vec();
    for (kind, data) in found {
        if kind[0].is_ascii_uppercase() {
            chunk(&mut out, &kind, data);
        }
    }
    out
}

/// Writes a length-prefixed, CRC-suffixed PNG chunk.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);

    let mut crc = Crc32::new();
    crc.update(kind);
    crc.update(data);
    out.extend(crc.finish().to_be_bytes());
}

/// CRC-32 as PNG uses it: reflected, polynomial `0xEDB88320`, initialised to
/// all ones.
///
/// Differs from `oag_formats::wad::hash_name` only in its initial value.
struct Crc32(u32);

impl Crc32 {
    fn new() -> Self {
        Self(0xFFFF_FFFF)
    }

    fn update(&mut self, data: &[u8]) {
        for &byte in data {
            let mut v = (self.0 ^ u32::from(byte)) & 0xff;
            for _ in 0..8 {
                v = if v & 1 != 0 {
                    (v >> 1) ^ 0xEDB8_8320
                } else {
                    v >> 1
                };
            }
            self.0 = v ^ (self.0 >> 8);
        }
    }

    fn finish(&self) -> u32 {
        !self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_well_formed_header() {
        let png = encode_rgba(2, 2, &[0u8; 16]);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..20], &2u32.to_be_bytes());
        assert_eq!(&png[20..24], &2u32.to_be_bytes());
        assert!(png.ends_with(b"IEND\xae\x42\x60\x82"), "IEND CRC is fixed");
    }

    #[test]
    fn a_text_chunk_goes_in_before_the_picture_and_nothing_else_changes() {
        let pixels: Vec<u8> = (0..16u8).collect();
        let png = encode_rgba_with(2, 2, &pixels, &[(*b"oaGs", vec![1, 2, 3])]);
        let once = with_text_chunk(&png, "k", "name = \"a\"\n").expect("a whole file");
        let twice = with_text_chunk(&once, "k", "name = \"b\"\n").expect("a whole file");

        let kinds: Vec<_> = chunks(&twice)
            .expect("whole")
            .iter()
            .map(|(kind, _)| *kind)
            .collect();
        assert_eq!(kinds, [*b"IHDR", ITXT, *b"IDAT", *b"oaGs", *b"IEND"]);
        assert_eq!(
            text_chunk(&twice, "k", 64),
            Some(Ok("name = \"b\"\n".to_string()))
        );
        assert_eq!(text_chunk(&twice, "other", 64), None);
        assert_eq!(text_chunk(&png, "k", 64), None);
        let without = |png: &[u8]| -> Vec<u8> {
            let text = chunks(png).expect("whole")[1].1.len() + 12;
            let mut out = png.to_vec();
            out.drain(33..33 + text);
            out
        };
        assert_eq!(without(&twice), png, "every other chunk byte for byte");
    }

    #[test]
    fn a_compressed_text_is_bounded_after_decompression() {
        use std::io::Write as _;
        let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(&[b'a'; 4000]).expect("into memory");
        let mut data = b"k\0\x01\0\0\0".to_vec();
        data.extend(packed.finish().expect("into memory"));
        let png = encode_rgba_with(1, 1, &[0; 4], &[(ITXT, data)]);

        assert_eq!(
            text_chunk(&png, "k", 4000).map(|t| t.map(|t| t.len())),
            Some(Ok(4000))
        );
        assert_eq!(
            text_chunk(&png, "k", 3999),
            Some(Err("its text chunk is too long"))
        );
    }

    #[test]
    fn matches_the_known_crc32_test_vector() {
        // "123456789" -> 0xCBF43926 is the standard CRC-32 check value.
        let mut c = Crc32::new();
        c.update(b"123456789");
        assert_eq!(c.finish(), 0xCBF4_3926);
    }

    /// A picture like a race frame in kind: gradients under a repeated texture with hard
    /// edges. Neither noise (nothing compresses it) nor a flat fill (anything does).
    fn textured(width: u32, height: u32) -> Vec<u8> {
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let tile = u8::from((x / 16 + y / 16) % 2 == 0) * 40;
                let grain = ((x / 3 + y / 2) % 3) as u8;
                pixels.extend([
                    (x * 200 / width) as u8 + tile,
                    (y * 200 / height) as u8 + grain,
                    tile + grain,
                    255,
                ]);
            }
        }
        pixels
    }

    #[test]
    fn a_textured_picture_is_a_third_of_its_raw_size_and_decodes_to_the_same_pixels() {
        let pixels = textured(640, 360);
        let png = encode_rgba(640, 360, &pixels);
        assert!(
            png.len() * 3 <= pixels.len(),
            "{} bytes for {} of pixels",
            png.len(),
            pixels.len()
        );
        let image = crate::replacer::decode_png(&png).expect("an ordinary decoder takes it");
        assert_eq!((image.width, image.height), (640, 360));
        assert_eq!(image.rgba, pixels);
    }

    #[test]
    fn extra_chunks_round_trip_and_the_picture_still_decodes() {
        let pixels: Vec<u8> = (0..16u8).collect();
        let text = itxt("oag", "title = \"x\"\n");
        let png = encode_rgba_with(
            2,
            2,
            &pixels,
            &[(ITXT, text.clone()), (*b"oaGs", vec![1, 2, 3])],
        );
        let found = chunks(&png).expect("a whole file");
        let kinds: Vec<_> = found.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            kinds,
            [*b"IHDR", *b"IDAT", ITXT, *b"oaGs", *b"IEND"],
            "extras sit between the picture and the end"
        );
        assert_eq!(found[2].1, &text[..]);
        assert_eq!(itxt_text(found[2].1, "oag"), Some("title = \"x\"\n"));
        assert_eq!(itxt_text(found[2].1, "other"), None);
        assert_eq!(found[3].1, &[1, 2, 3]);
        let image = crate::replacer::decode_png(&png).expect("an ordinary decoder takes it");
        assert_eq!(image.rgba, pixels, "the extras leave the pixels alone");
    }

    #[test]
    fn the_picture_alone_is_the_same_bytes_whatever_the_description() {
        let plain = encode_rgba(2, 2, &[7; 16]);
        let described = encode_rgba_with(2, 2, &[7; 16], &[(ITXT, itxt("oag", "a = 1"))]);
        assert_ne!(plain, described);
        assert_eq!(picture_only(&described), plain);
        assert_eq!(picture_only(b"not a png"), b"not a png");
    }

    #[test]
    fn a_damaged_chunk_is_refused() {
        let whole = encode_rgba_with(1, 1, &[0; 4], &[(*b"oaGs", vec![9; 8])]);
        assert_eq!(
            chunks(&whole[..whole.len() - 3]),
            Err(ChunkError::Truncated)
        );
        let mut png = whole;
        let at = png.windows(4).position(|w| w == b"oaGs").unwrap() + 5;
        png[at] ^= 1;
        assert_eq!(chunks(&png), Err(ChunkError::Crc));
        assert_eq!(chunks(b"nope"), Err(ChunkError::Signature));
    }

    #[test]
    #[should_panic(expected = "ancillary")]
    fn a_critical_extra_chunk_is_refused() {
        let _ = encode_rgba_with(1, 1, &[0; 4], &[(*b"OAGS", vec![])]);
    }

    #[test]
    #[should_panic(expected = "does not match")]
    fn rejects_a_mismatched_pixel_buffer() {
        let _ = encode_rgba(4, 4, &[0u8; 16]);
    }
}

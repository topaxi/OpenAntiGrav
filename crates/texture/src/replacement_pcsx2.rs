//! PCSX2's texture-replacement name: what a PCSX2 pack's PNG files are indexed by.
//!
//! A PCSX2 pack (`textures/<serial>/replacements/**/<name>.png`, any folder
//! depth) names a texture by hashes of what the GS holds when the texture is
//! drawn, not by anything in the file. `docs/formats/pcsx2-texture-pack.md` has
//! the law, its source and the census.
//!
//! ```text
//! TTTTTTTTTTTTTTTT-CCCCCCCCCCCCCCCC-BBBBBBBB.png
//! texture hash     palette hash     TEX0 bits
//! ```
//!
//! - `T`: XXH3-64 over the texture's **GS blocks** in block raster order, the
//!   bytes as the GS memory holds them (swizzled within the block), for a
//!   texture at least one block wide and tall; otherwise over the texels read
//!   back row by row.
//! - `C`: XXH3-64 over the palette's 16 or 256 entries, logical order, each
//!   four bytes as the GS stores them (alpha on the 0-128 scale).
//! - `B`: `PSM | TW << 6 | TH << 10` (the TEXA fields are zero for a palette
//!   format).
//!
//! A Pulse PS2 texture blob is the upload packet, so the GS memory is rebuilt by
//! writing the packet's texels the way the GS receives them and reading the
//! blocks back the way the draw does.

use crate::ps2_texture::{self, Layout};
use crate::xxh3::xxh3_64;

/// `PSMT8`, the value of `TEX0.PSM`.
const PSMT8: u32 = 0x13;
/// `PSMT4`.
const PSMT4: u32 = 0x14;

const PAGE_BYTES: usize = 8192;
const BLOCK_BYTES: usize = 256;

const BLOCK_TABLE: [u8; 32] = [
    0, 1, 4, 5, 16, 17, 20, 21, 2, 3, 6, 7, 18, 19, 22, 23, 8, 9, 12, 13, 24, 25, 28, 29, 10, 11,
    14, 15, 26, 27, 30, 31,
];

const COLUMN_TABLE_32: [u8; 64] = [
    0, 1, 4, 5, 8, 9, 12, 13, 2, 3, 6, 7, 10, 11, 14, 15, 16, 17, 20, 21, 24, 25, 28, 29, 18, 19,
    22, 23, 26, 27, 30, 31, 32, 33, 36, 37, 40, 41, 44, 45, 34, 35, 38, 39, 42, 43, 46, 47, 48, 49,
    52, 53, 56, 57, 60, 61, 50, 51, 54, 55, 58, 59, 62, 63,
];

const COLUMN_TABLE_8: [u8; 256] = [
    0, 4, 16, 20, 32, 36, 48, 52, 2, 6, 18, 22, 34, 38, 50, 54, 8, 12, 24, 28, 40, 44, 56, 60, 10,
    14, 26, 30, 42, 46, 58, 62, 33, 37, 49, 53, 1, 5, 17, 21, 35, 39, 51, 55, 3, 7, 19, 23, 41, 45,
    57, 61, 9, 13, 25, 29, 43, 47, 59, 63, 11, 15, 27, 31, 96, 100, 112, 116, 64, 68, 80, 84, 98,
    102, 114, 118, 66, 70, 82, 86, 104, 108, 120, 124, 72, 76, 88, 92, 106, 110, 122, 126, 74, 78,
    90, 94, 65, 69, 81, 85, 97, 101, 113, 117, 67, 71, 83, 87, 99, 103, 115, 119, 73, 77, 89, 93,
    105, 109, 121, 125, 75, 79, 91, 95, 107, 111, 123, 127, 128, 132, 144, 148, 160, 164, 176, 180,
    130, 134, 146, 150, 162, 166, 178, 182, 136, 140, 152, 156, 168, 172, 184, 188, 138, 142, 154,
    158, 170, 174, 186, 190, 161, 165, 177, 181, 129, 133, 145, 149, 163, 167, 179, 183, 131, 135,
    147, 151, 169, 173, 185, 189, 137, 141, 153, 157, 171, 175, 187, 191, 139, 143, 155, 159, 224,
    228, 240, 244, 192, 196, 208, 212, 226, 230, 242, 246, 194, 198, 210, 214, 232, 236, 248, 252,
    200, 204, 216, 220, 234, 238, 250, 254, 202, 206, 218, 222, 193, 197, 209, 213, 225, 229, 241,
    245, 195, 199, 211, 215, 227, 231, 243, 247, 201, 205, 217, 221, 233, 237, 249, 253, 203, 207,
    219, 223, 235, 239, 251, 255,
];

const BLOCK_TABLE_4: [u8; 32] = [
    0, 2, 8, 10, 1, 3, 9, 11, 4, 6, 12, 14, 5, 7, 13, 15, 16, 18, 24, 26, 17, 19, 25, 27, 20, 22,
    28, 30, 21, 23, 29, 31,
];

/// A texture's name in a PCSX2 pack, without the extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name {
    /// XXH3-64 of the texture data.
    pub texture_hash: u64,
    /// XXH3-64 of the palette.
    pub palette_hash: u64,
    /// `TEX0.PSM | TW << 6 | TH << 10`.
    pub bits: u32,
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:016x}-{:016x}-{:08x}",
            self.texture_hash, self.palette_hash, self.bits
        )
    }
}

/// Why a blob has no name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The blob is not a readable PS2 texture.
    Blob(ps2_texture::Error),
    /// A shape the GS model here does not cover.
    Unsupported,
}

impl From<ps2_texture::Error> for Error {
    fn from(e: ps2_texture::Error) -> Self {
        Self::Blob(e)
    }
}

/// The GS local memory of one texture's pages.
struct Gs {
    mem: Vec<u8>,
    /// Pages per row of the texture's buffer.
    pages_per_row: usize,
}

impl Gs {
    fn new(width: usize, height: usize, page_w: usize, page_h: usize) -> Self {
        let pages_per_row = width.div_ceil(page_w).max(1);
        let rows = height.div_ceil(page_h).max(1);
        Self {
            mem: vec![0; pages_per_row * rows * PAGE_BYTES],
            pages_per_row,
        }
    }

    /// A `PSMCT32` host-to-local transfer of `width` x `height` pixels, raster
    /// order, four bytes each.
    fn write_ct32(&mut self, width: usize, height: usize, texels: &[u8]) {
        for v in 0..height {
            for u in 0..width {
                let page = (v / 32) * self.pages_per_row + u / 64;
                let block = usize::from(BLOCK_TABLE[((v % 32) / 8) * 8 + (u % 64) / 8]);
                let word = usize::from(COLUMN_TABLE_32[(v % 8) * 8 + u % 8]);
                let at = ((page * 32 + block) * 64 + word) * 4;
                let from = (v * width + u) * 4;
                self.mem[at..at + 4].copy_from_slice(&texels[from..from + 4]);
            }
        }
    }

    /// A `PSMT8` host-to-local transfer, raster order, one byte per pixel.
    fn write_t8(&mut self, width: usize, height: usize, texels: &[u8]) {
        for y in 0..height {
            for x in 0..width {
                let at = self.t8_at(x, y);
                self.mem[at] = texels[y * width + x];
            }
        }
    }

    fn t8_at(&self, x: usize, y: usize) -> usize {
        let page = (y / 64) * self.pages_per_row + x / 128;
        let block = usize::from(BLOCK_TABLE[((y % 64) / 16) * 8 + (x % 128) / 16]);
        (page * 32 + block) * BLOCK_BYTES + usize::from(COLUMN_TABLE_8[(y % 16) * 16 + x % 16])
    }

    fn t8_block(&self, bx: usize, by: usize) -> &[u8] {
        let page = (by / 4) * self.pages_per_row + bx / 8;
        let block = usize::from(BLOCK_TABLE[(by % 4) * 8 + bx % 8]);
        let at = (page * 32 + block) * BLOCK_BYTES;
        &self.mem[at..at + BLOCK_BYTES]
    }

    fn t4_block(&self, bx: usize, by: usize) -> &[u8] {
        let page = (by / 8) * self.pages_per_row + bx / 4;
        let block = usize::from(BLOCK_TABLE_4[(by % 8) * 4 + bx % 4]);
        let at = (page * 32 + block) * BLOCK_BYTES;
        &self.mem[at..at + BLOCK_BYTES]
    }
}

/// The name PCSX2 looks a replacement for this texture blob up by.
///
/// # Errors
///
/// [`Error::Blob`] when the blob does not parse, [`Error::Unsupported`] for a
/// 4-bit texture too small for a whole block.
pub fn name(blob: &[u8]) -> Result<Name, Error> {
    let parts = ps2_texture::parts(blob)?;
    let head = parts.header;
    let (w, h) = (usize::from(head.width), usize::from(head.height));
    let (psm, block_w, block_h) = if head.bits_per_pixel == 8 {
        (PSMT8, 16, 16)
    } else {
        (PSMT4, 32, 16)
    };

    let texture_hash = match (head.layout, head.bits_per_pixel) {
        (Layout::Linear, 8) => {
            let mut gs = Gs::new(w, h, 128, 64);
            gs.write_t8(w, h, parts.texels);
            if w < block_w || h < block_h {
                xxh3_64(parts.texels)
            } else {
                xxh3_64(&t8_blocks(&gs, w / 16, h / 16))
            }
        }
        (Layout::Psmt8, _) => {
            let mut gs = Gs::new(w, h, 128, 64);
            gs.write_ct32(w / 2, h / 2, parts.texels);
            if w < block_w || h < block_h {
                let mut out = Vec::with_capacity(w * h);
                for y in 0..h {
                    for x in 0..w {
                        out.push(gs.mem[gs.t8_at(x, y)]);
                    }
                }
                xxh3_64(&out)
            } else {
                xxh3_64(&t8_blocks(&gs, w / 16, h / 16))
            }
        }
        (Layout::Psmt4, _) => {
            if w < block_w || h < block_h {
                return Err(Error::Unsupported);
            }
            let mut gs = Gs::new(w, h, 128, 128);
            gs.write_ct32(w / 2, h / 4, parts.texels);
            let mut out = Vec::with_capacity(w * h / 2);
            for by in 0..h / 16 {
                for bx in 0..w / 32 {
                    out.extend_from_slice(gs.t4_block(bx, by));
                }
            }
            xxh3_64(&out)
        }
        (Layout::Linear, _) => return Err(Error::Unsupported),
    };

    let palette: Vec<u8> = ps2_texture::unswizzle_clut(parts.palette, head.bits_per_pixel)
        .iter()
        .flatten()
        .copied()
        .collect();
    Ok(Name {
        texture_hash,
        palette_hash: xxh3_64(&palette),
        bits: psm | (head.width.ilog2() << 6) | (head.height.ilog2() << 10),
    })
}

fn t8_blocks(gs: &Gs, blocks_x: usize, blocks_y: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(blocks_x * blocks_y * BLOCK_BYTES);
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            out.extend_from_slice(gs.t8_block(bx, by));
        }
    }
    out
}

/// The palette indices a `PSMT8` texture's GS memory holds, in raster order:
/// what the draw reads back. Used to check the memory model against the decoder.
///
/// # Errors
///
/// [`Error::Blob`] when the blob does not parse, [`Error::Unsupported`] unless
/// it is a 8-bit texture.
pub fn read_back_t8(blob: &[u8]) -> Result<Vec<u8>, Error> {
    let parts = ps2_texture::parts(blob)?;
    let head = parts.header;
    if head.bits_per_pixel != 8 {
        return Err(Error::Unsupported);
    }
    let (w, h) = (usize::from(head.width), usize::from(head.height));
    let mut gs = Gs::new(w, h, 128, 64);
    match head.layout {
        Layout::Linear => gs.write_t8(w, h, parts.texels),
        _ => gs.write_ct32(w / 2, h / 2, parts.texels),
    }
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            out.push(gs.mem[gs.t8_at(x, y)]);
        }
    }
    Ok(out)
}

/// The bit PCSX2 clears from a pack file's `bits` field when it parses the
/// name: the old `TEX0.TCC`, still set in names an earlier PCSX2 dumped.
pub const UNUSED_TCC_BIT: u32 = 1 << 14;

/// What a pack file is looked up by: `(texture hash, palette hash, bits)`.
pub type Key = (u64, u64, u32);

impl Name {
    /// The lookup key: the three fields, as PCSX2's own map holds them.
    #[must_use]
    pub fn key(&self) -> Key {
        (
            self.texture_hash,
            self.palette_hash,
            self.bits & !UNUSED_TCC_BIT,
        )
    }
}

/// The key a pack file's stem (its name without `.png`) names, as PCSX2 parses it:
/// `%llx-%llx-%08x`, so an older dump's hash with its leading zeros dropped is the same
/// number, and [`UNUSED_TCC_BIT`] is cleared. `None` for any other form (a region name
/// `...-r64x64-...`, a texture with no palette hash, a mip level), which this build does
/// not look up.
#[must_use]
pub fn parse_stem(stem: &str) -> Option<Key> {
    let mut parts = stem.split('-');
    let (tex, clut, bits) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || bits.len() != 8 {
        return None;
    }
    Some((
        u64::from_str_radix(tex, 16).ok()?,
        u64::from_str_radix(clut, 16).ok()?,
        u32::from_str_radix(bits, 16).ok()? & !UNUSED_TCC_BIT,
    ))
}

/// A pack file's stem in the canonical text of a [`Name`] ([`parse_stem`] printed back),
/// so two spellings of one key compare equal; a stem that is not that form comes back
/// unchanged.
#[must_use]
pub fn normalise(stem: &str) -> String {
    parse_stem(stem).map_or_else(
        || stem.to_string(),
        |(t, c, b)| format!("{t:016x}-{c:016x}-{b:08x}"),
    )
}

#[cfg(test)]
mod tests;

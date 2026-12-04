//! Wipeout 2048's `track.probes`: per-probe 6-face IBL cubes and `64x32` BC1 paraboloid
//! reflection maps.
//!
//! Layout (little-endian):
//! - `0x00`: `count: u32`
//! - `0x04`: `version: u32` (`2`)
//! - `0x08..0x10`: 8 bytes (unused)
//! - `count * [f32; 4]`: probe world positions `(x, y, z, 0)`
//! - `count * [[f32; 3]; 6]`: 6-face RGB IBL cube (`+X, -X, +Y, -Y, +Z, -Z`)
//! - `count * [u8; 1024]`: `64x32` BC1 (DXT1) paraboloid reflection texture

use std::fmt;

const HEADER: usize = 16;
const VERSION: u32 = 2;
const POS_BYTES: usize = 16;
const IBL_BYTES: usize = 72;
const BC1_BYTES: usize = 1024;
const RECORD_BYTES: usize = POS_BYTES + IBL_BYTES + BC1_BYTES;
pub const REFLECTION_WIDTH: usize = 64;
pub const REFLECTION_HEIGHT: usize = 32;

/// Why a 2048 `track.probes` file was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Truncated,
    Version(u32),
    Length { expected: usize, found: usize },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "2048 probes: shorter than 16-byte header"),
            Self::Version(v) => write!(f, "2048 probes: version {v}, expected {VERSION}"),
            Self::Length { expected, found } => {
                write!(f, "2048 probes: {found} bytes, expected {expected}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// Every probe of a 2048 circuit's `track.probes`.
#[derive(Debug, Clone)]
pub struct Psp2Probes {
    positions: Vec<[f32; 3]>,
    ibl: Vec<[[f32; 3]; 6]>,
    reflection_bc1: Vec<u8>,
}

impl Psp2Probes {
    /// Parses a 2048 `track.probes` blob.
    ///
    /// # Errors
    ///
    /// [`Error`] when the header, version, or byte length disagrees with the layout.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < HEADER {
            return Err(Error::Truncated);
        }
        let count = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if version != VERSION {
            return Err(Error::Version(version));
        }
        let expected = HEADER + count.saturating_mul(RECORD_BYTES);
        if bytes.len() != expected {
            return Err(Error::Length {
                expected,
                found: bytes.len(),
            });
        }
        let mut positions = Vec::with_capacity(count);
        let mut off = HEADER;
        for _ in 0..count {
            let x = f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
            let y = f32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap());
            let z = f32::from_le_bytes(bytes[off + 8..off + 12].try_into().unwrap());
            positions.push([x, y, z]);
            off += POS_BYTES;
        }
        let mut ibl = Vec::with_capacity(count);
        for _ in 0..count {
            let mut cube = [[0.0f32; 3]; 6];
            for face in &mut cube {
                for ch in face.iter_mut() {
                    *ch = f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
                    off += 4;
                }
            }
            ibl.push(cube);
        }
        let reflection_bc1 = bytes[off..].to_vec();
        Ok(Self {
            positions,
            ibl,
            reflection_bc1,
        })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Index of the probe nearest `position`.
    #[must_use]
    pub fn nearest(&self, position: [f32; 3]) -> usize {
        let mut best_i = 0;
        let mut best_d2 = f32::MAX;
        for (i, p) in self.positions.iter().enumerate() {
            let dx = p[0] - position[0];
            let dy = p[1] - position[1];
            let dz = p[2] - position[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 < best_d2 {
                best_d2 = d2;
                best_i = i;
            }
        }
        best_i
    }

    /// The 6-face IBL cube of probe `index`.
    #[must_use]
    pub fn ibl(&self, index: usize) -> [[f32; 3]; 6] {
        self.ibl.get(index).copied().unwrap_or([[0.0; 3]; 6])
    }

    /// The raw `1024`-byte `64x32` reflection map of probe `index`.
    #[must_use]
    pub fn reflection_raw(&self, index: usize) -> Option<&[u8]> {
        self.reflection_bc1
            .get(index * BC1_BYTES..(index + 1) * BC1_BYTES)
    }

    /// Decodes probe `index`'s `64x32` BC1 paraboloid reflection map and upscales 2x to `128x64`
    /// RGBA8 (`ENV_PROBE_SIZE`) with bilinear filtering.
    #[must_use]
    pub fn reflection_rgba8_128x64(&self, index: usize) -> Vec<u8> {
        let Some(bc1) = self
            .reflection_bc1
            .get(index * BC1_BYTES..(index + 1) * BC1_BYTES)
        else {
            return vec![0; 128 * 64 * 4];
        };
        let src = decode_bc1(bc1, REFLECTION_WIDTH, REFLECTION_HEIGHT);
        upscale_2x(&src, REFLECTION_WIDTH, REFLECTION_HEIGHT)
    }
}

fn decode_bc1(bytes: &[u8], width: usize, height: usize) -> Vec<u8> {
    let blocks_x = width / 4;
    let mut out = vec![255u8; width * height * 4];
    for (block_idx, block) in bytes.as_chunks::<8>().0.iter().enumerate() {
        let bx = block_idx % blocks_x;
        let by = block_idx / blocks_x;
        let c0_raw = u16::from_le_bytes([block[0], block[1]]);
        let c1_raw = u16::from_le_bytes([block[2], block[3]]);
        let c0 = rgb565(c0_raw);
        let c1 = rgb565(c1_raw);
        let mut palette = [[0u8; 3]; 4];
        palette[0] = c0;
        palette[1] = c1;
        if c0_raw > c1_raw {
            for ch in 0..3 {
                palette[2][ch] = ((2 * u16::from(c0[ch]) + u16::from(c1[ch]) + 1) / 3) as u8;
                palette[3][ch] = ((u16::from(c0[ch]) + 2 * u16::from(c1[ch]) + 1) / 3) as u8;
            }
        } else {
            for ch in 0..3 {
                palette[2][ch] = ((u16::from(c0[ch]) + u16::from(c1[ch])) / 2) as u8;
                palette[3][ch] = 0;
            }
        }
        let bits = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
        for t in 0..16 {
            let idx = ((bits >> (2 * t)) & 3) as usize;
            let px = bx * 4 + (t % 4);
            let py = by * 4 + (t / 4);
            let at = (py * width + px) * 4;
            out[at..at + 3].copy_from_slice(&palette[idx]);
            out[at + 3] = 255;
        }
    }
    out
}

fn rgb565(v: u16) -> [u8; 3] {
    let r = ((v >> 11) & 0x1f) as u8;
    let g = ((v >> 5) & 0x3f) as u8;
    let b = (v & 0x1f) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
    ]
}

fn upscale_2x(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let dw = w * 2;
    let dh = h * 2;
    let mut dst = vec![255u8; dw * dh * 4];
    for y in 0..dh {
        let sy = (y as f32 + 0.5) * 0.5 - 0.5;
        let y0 = sy.floor().clamp(0.0, (h - 1) as f32) as usize;
        let y1 = (y0 + 1).min(h - 1);
        let fy = (sy - y0 as f32).clamp(0.0, 1.0);
        for x in 0..dw {
            let sx = (x as f32 + 0.5) * 0.5 - 0.5;
            let x0 = sx.floor().clamp(0.0, (w - 1) as f32) as usize;
            let x1 = (x0 + 1).min(w - 1);
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);
            let i00 = (y0 * w + x0) * 4;
            let i10 = (y0 * w + x1) * 4;
            let i01 = (y1 * w + x0) * 4;
            let i11 = (y1 * w + x1) * 4;
            let out = (y * dw + x) * 4;
            for c in 0..3 {
                let top = f32::from(src[i00 + c]) * (1.0 - fx) + f32::from(src[i10 + c]) * fx;
                let bot = f32::from(src[i01 + c]) * (1.0 - fx) + f32::from(src[i11 + c]) * fx;
                dst[out + c] = (top * (1.0 - fy) + bot * fy + 0.5) as u8;
            }
        }
    }
    dst
}

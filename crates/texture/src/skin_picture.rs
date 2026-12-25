//! A player's skin picture: a square RGBA image of three hull textures, in the layout the
//! community's skin editor writes (`docs/gameplay/player-skins.md`, "The picture").
//!
//! Top left is the hull's `texture1`, top right `texture2`, bottom left `texture3`, each drawn
//! upside down relative to the texture. The bottom right quarter is not read: the editor keeps
//! a preview and its own data there. A picture is 256 pixels square, or two, four or eight times
//! that.

use crate::replacer::{Image, decode_png};

/// The smallest picture: the original's three 128x128 textures.
pub const SIDE: u32 = 256;

/// The largest picture read.
pub const MAX_SIDE: u32 = 2048;

/// The largest file read.
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Why a picture is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Longer than [`MAX_BYTES`].
    TooLarge { bytes: u64 },
    /// Not a PNG, or one that will not decode.
    NotAPng,
    /// Not a square of [`SIDE`] times 1, 2, 4 or 8.
    Size { width: u32, height: u32 },
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { bytes } => write!(f, "{bytes} bytes, over {MAX_BYTES}"),
            Self::NotAPng => write!(f, "not a readable PNG"),
            Self::Size { width, height } => write!(
                f,
                "{width}x{height}, want a square of 256, 512, 1024 or 2048 pixels"
            ),
        }
    }
}

impl std::error::Error for Refused {}

/// A picture that passed the checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    side: u32,
    rgba: Vec<u8>,
}

/// The width and height a PNG's `IHDR` declares, read before anything is decoded.
fn header_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let head = bytes.get(..24)?;
    if head[..8] != *b"\x89PNG\r\n\x1a\n" || head[12..16] != *b"IHDR" {
        return None;
    }
    let word = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().expect("four bytes"));
    Some((word(16), word(20)))
}

impl Picture {
    /// Reads a PNG. Every pixel is opaque, whatever the file's alpha says: no hull texture has
    /// any.
    ///
    /// # Errors
    ///
    /// [`Refused`] for a file that is too long, no PNG, or of the wrong size. The size is read
    /// off the header, so an oversized picture is never decoded.
    pub fn parse(bytes: &[u8]) -> Result<Self, Refused> {
        let len = bytes.len() as u64;
        if len > MAX_BYTES {
            return Err(Refused::TooLarge { bytes: len });
        }
        let (width, height) = header_size(bytes).ok_or(Refused::NotAPng)?;
        let fits = width == height
            && (SIDE..=MAX_SIDE).contains(&width)
            && width % SIDE == 0
            && (width / SIDE).is_power_of_two();
        if !fits {
            return Err(Refused::Size { width, height });
        }
        let image = decode_png(bytes).ok_or(Refused::NotAPng)?;
        if (image.width, image.height) != (width, height) {
            return Err(Refused::NotAPng);
        }
        let mut rgba = image.rgba;
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok(Self { side: width, rgba })
    }

    /// The picture's side in pixels.
    #[must_use]
    pub fn side(&self) -> u32 {
        self.side
    }

    /// The upright `width` by `height` texture (in the sizes of a [`SIDE`] picture) at the top left
    /// of quarter `index` (0 top left, 1 top right, 2 bottom left, 3 bottom right), as large as
    /// this picture holds it. Cut to the quarter.
    #[must_use]
    pub fn quarter(&self, index: usize, width: u32, height: u32) -> Image {
        let (tile, scale) = (self.side / 2, self.side / SIDE);
        let at = ((index % 2) as u32 * tile, (index / 2) as u32 * tile);
        let size = (
            (width.max(1) * scale).min(tile),
            (height.max(1) * scale).min(tile),
        );
        cut_rect(&self.rgba, self.side, at, size)
    }

    /// Hull textures 1 to 3, the right way up, each half the picture's side.
    #[must_use]
    pub fn textures(&self) -> [Image; 3] {
        let half = self.side / 2;
        [(0, 0), (1, 0), (0, 1)].map(|(column, row)| {
            flipped(&cut(
                &self.rgba,
                self.side,
                (column * half, row * half),
                half,
            ))
        })
    }
}

/// The `side`-square of a `width`-wide RGBA picture whose top left corner is `at`.
fn cut(rgba: &[u8], width: u32, at: (u32, u32), side: u32) -> Image {
    cut_rect(rgba, width, at, (side, side))
}

/// The `size` rectangle of a `width`-wide RGBA picture whose top left corner is `at`.
fn cut_rect(rgba: &[u8], width: u32, at: (u32, u32), size: (u32, u32)) -> Image {
    let row = size.0 as usize * 4;
    let mut out = Vec::with_capacity(row * size.1 as usize);
    for y in 0..size.1 {
        let start = ((at.1 + y) * width + at.0) as usize * 4;
        out.extend_from_slice(&rgba[start..start + row]);
    }
    Image {
        width: size.0,
        height: size.1,
        rgba: out,
    }
}

/// The `side`-square quadrant at `(column, row)` of `image`.
#[must_use]
pub fn cut_tile(image: &Image, (column, row): (u32, u32), side: u32) -> Image {
    cut(&image.rgba, image.width, (column * side, row * side), side)
}

/// `image` upside down.
#[must_use]
pub fn flipped(image: &Image) -> Image {
    let row = image.width as usize * 4;
    Image {
        width: image.width,
        height: image.height,
        rgba: image.rgba.rchunks(row).flatten().copied().collect(),
    }
}

/// Copies `tile` into `into` with its top left corner at `at`. Both must fit.
pub fn paste(into: &mut Image, tile: &Image, at: (u32, u32)) {
    let row = tile.width as usize * 4;
    for y in 0..tile.height {
        let start = ((at.1 + y) * into.width + at.0) as usize * 4;
        let from = y as usize * row;
        into.rgba[start..start + row].copy_from_slice(&tile.rgba[from..from + row]);
    }
}

/// `image` at `side` pixels square: a box filter when it shrinks by a whole factor, the nearest
/// pixel otherwise.
#[must_use]
pub fn resized(image: &Image, side: u32) -> Image {
    let (width, height) = (image.width, image.height);
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    let factor = (width / side.max(1)).max(1);
    let shrinking = width > side && width % side == 0 && height == width;
    for y in 0..side {
        for x in 0..side {
            if shrinking {
                let mut sum = [0u32; 4];
                for dy in 0..factor {
                    for dx in 0..factor {
                        let at = ((y * factor + dy) * width + x * factor + dx) as usize * 4;
                        for (total, &value) in sum.iter_mut().zip(&image.rgba[at..at + 4]) {
                            *total += u32::from(value);
                        }
                    }
                }
                let count = factor * factor;
                out.extend(sum.map(|total| ((total + count / 2) / count) as u8));
            } else {
                let at = ((y * height / side) * width + x * width / side) as usize * 4;
                out.extend_from_slice(&image.rgba[at..at + 4]);
            }
        }
    }
    Image {
        width: side,
        height: side,
        rgba: out,
    }
}

/// The quarter atlas the original composes for the fourth slot (`Skin_ComposeQuarterAtlas`,
/// `ship-skin.md`): `texture3` top left, `texture1` bottom left, `texture2` bottom right, each a
/// quarter of its own side. The top right, which the original never writes, is `base`'s.
#[must_use]
pub fn quarter_atlas(textures: &[Image; 3], base: &Image) -> Image {
    let side = textures[0].width / 2;
    let mut atlas = resized(base, side);
    let half = side / 2;
    for (texture, at) in [
        (&textures[2], (0, 0)),
        (&textures[0], (0, half)),
        (&textures[1], (half, half)),
    ] {
        paste(&mut atlas, &resized(texture, half), at);
    }
    atlas
}

/// The picture whose [`Picture::textures`] are `textures`, at [`SIDE`], with a clear bottom right
/// quarter.
#[must_use]
pub fn compose(textures: &[Image; 3]) -> Image {
    let half = SIDE / 2;
    let mut out = Image {
        width: SIDE,
        height: SIDE,
        rgba: vec![0; (SIDE * SIDE * 4) as usize],
    };
    for (texture, at) in textures.iter().zip([(0, 0), (half, 0), (0, half)]) {
        paste(&mut out, &flipped(&resized(texture, half)), at);
    }
    out
}

/// The [`SIDE`] picture whose [`Picture::quarter`]s are `textures`, opaque, the rest clear.
/// A texture larger than a quarter is cut.
#[must_use]
pub fn compose_quarters(textures: &[Image]) -> Image {
    let half = SIDE / 2;
    let mut out = Image {
        width: SIDE,
        height: SIDE,
        rgba: vec![0; (SIDE * SIDE * 4) as usize],
    };
    for (index, texture) in textures.iter().enumerate().take(4) {
        let size = (texture.width.min(half), texture.height.min(half));
        let mut tile = cut_rect(&texture.rgba, texture.width, (0, 0), size);
        for pixel in tile.rgba.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        let at = ((index % 2) as u32 * half, (index / 2) as u32 * half);
        paste(&mut out, &tile, at);
    }
    out
}

#[cfg(test)]
mod tests;

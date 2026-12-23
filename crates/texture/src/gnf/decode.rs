//! Pixel decoding for a linear `.gnf` surface, and a micro-tiled
//! (`TileMode(13)`, `Thin_1DThin`) BC1 or BC7 one; a BC7 one only while its base level
//! carries no invalid-mode block.
//!
//! Every sampled `.gnf` declares `TileMode(13)`, `Thin_1DThin` (GFD-Studio's
//! `TileMode.cs`), micro-tiled. AMD's micro-tile-only address formula
//! (`EgBasedLib::ComputeSurfaceAddrFromCoordMicroTiled`, Mesa's MIT `addrlib`)
//! matches oracle-paired textures exactly on an isolated single-tile image and
//! over many consecutive tiles on larger ones. `docs/formats/gnf.md`'s "Tiling"
//! section closes the open question: the "bad" regions of the ship-livery oracle
//! pair are not a wrong tile order but the PSARC-level missing/garbage-content
//! population `docs/formats/psarc.md`'s "Block data location" documents
//! family-wide.
//!
//! **What this still refuses, by design.** Per the rule against inventing what
//! the assets author: draw nothing rather than a picture with silent garbage
//! patches. [`decode`] scans the *base level's* block grid (the descriptor's
//! `width`/`height` are the base level's, so smaller mips' tile padding is
//! excluded) for any block whose byte 0 carries no valid BC7 mode (a real
//! encoder never emits an all-zero mode field) and refuses the whole surface
//! with [`Error::CorruptBlocks`]. A whole-file census
//! (`crates/texture/examples/gnf_frontend_census.rs`) over-counts, since it walks
//! every later mip's padding too; at the base level alone most of the front
//! end's sprite sheet is clean - see `docs/formats/gnf.md`'s "Tiling" section.
//!
//! A `Display_LinearAligned`/`Display_LinearGeneral` surface (none found in the
//! corpus) decodes through the plain row-major path below unconditionally.

use super::{Error, Result, SurfaceFormat, Texture};

pub(super) fn decode(texture: &Texture, blob: &[u8]) -> Result<Vec<[u8; 4]>> {
    if texture.is_linear() {
        return decode_linear(texture, blob);
    }
    if texture.tile_mode.0 == super::TileMode::THIN_1D_THIN {
        return decode_micro_tiled(texture, blob);
    }
    Err(Error::Tiled {
        tile_mode: texture.tile_mode.0,
    })
}

fn decode_linear(texture: &Texture, blob: &[u8]) -> Result<Vec<[u8; 4]>> {
    let data = blob
        .get(texture.data_offset..)
        .ok_or(Error::DataOutOfBounds {
            need: texture.data_offset,
            got: blob.len(),
        })?;

    match texture.surface_format {
        SurfaceFormat::Bc1 => row_major_blocks(data, texture.width, texture.height, 8, |b| {
            crate::bcn::dxt1(b.try_into().expect("checked length"))
        }),
        SurfaceFormat::Bc3 => row_major_blocks(data, texture.width, texture.height, 16, |b| {
            crate::bcn::dxt45(b.try_into().expect("checked length"))
        }),
        SurfaceFormat::Bc7 => row_major_blocks(data, texture.width, texture.height, 16, |b| {
            crate::bcn::bc7(b.try_into().expect("checked length"))
        }),
        other => Err(Error::UnsupportedFormat { format: other }),
    }
}

/// `Lib::ComputePixelIndexWithinMicroTile`, `addrlib1.cpp`, the
/// `ADDR_NON_DISPLAYABLE` ("Thin") ordering for a 128-bit element:
/// `pixelBit0..5 = x0,y0,x1,y1,x2,y2`. Verified against a real oracle pair - see
/// `docs/formats/gnf.md`'s "Tiling" section. Mirrors
/// `crates/texture/src/gnf/oracle_tests.rs::micro_tile_index` rather than
/// importing it (test-only tree).
fn micro_tile_pixel_index(bx: u32, by: u32) -> u32 {
    let x0 = bx & 1;
    let x1 = (bx >> 1) & 1;
    let x2 = (bx >> 2) & 1;
    let y0 = by & 1;
    let y1 = (by >> 1) & 1;
    let y2 = (by >> 2) & 1;
    x0 | (y0 << 1) | (x1 << 2) | (y1 << 3) | (x2 << 4) | (y2 << 5)
}

/// Bytes one micro tile (8x8 blocks, one block being one element of `block_bytes`) occupies
/// on disk.
const fn micro_tile_bytes(block_bytes: usize) -> u64 {
    64 * block_bytes as u64
}

/// Byte offset of block `(bx, by)`, tile-row width `tiles_x` tiles, from
/// [`Texture::data_offset`].
fn micro_tiled_block_offset(bx: u32, by: u32, tiles_x: u32, block_bytes: usize) -> u64 {
    let tile_index = u64::from((by / 8) * tiles_x + (bx / 8));
    let pixel_index = micro_tile_pixel_index(bx % 8, by % 8);
    let element_offset = u64::from(pixel_index) * block_bytes as u64;
    tile_index * micro_tile_bytes(block_bytes) + element_offset
}

/// The base mip level's block grid: the descriptor's `width` x `height` are the
/// base level's and GNM lays a chain out largest-first, tile-aligned, so the base
/// occupies `tiles_x * tiles_y` tiles from [`Texture::data_offset`] whatever
/// follows.
fn base_level_tile_grid(texture: &Texture) -> (u32, u32, u32, u32) {
    let width_blocks = texture.width.div_ceil(4);
    let height_blocks = texture.height.div_ceil(4);
    let pitch_blocks = texture.pitch.max(texture.width).div_ceil(4);
    let tiles_x = pitch_blocks.div_ceil(8);
    let tiles_y = height_blocks.div_ceil(8);
    (width_blocks, height_blocks, tiles_x, tiles_y)
}

/// A BC7 mode field is unary (`N` zero bits then a one bit) over the first byte
/// for modes 0-7; byte `0x00` has no such bit and no real encoder emits it. See
/// `docs/formats/gnf.md`'s "Tiling" for why this is the corruption check.
fn has_valid_bc7_mode(byte0: u8) -> bool {
    byte0 != 0x00
}

/// One level's blocks, untiled into plain row-major order.
///
/// `offset` is the level's first byte from [`Texture::data_offset`]. Counts
/// blocks with no valid mode bit and reports the count beside the bytes, so a
/// caller can refuse a level without a second pass.
///
/// Walks the file's own order, tile by tile and inside a tile block by block,
/// so the read is sequential and each write lands in a run of eight blocks of
/// one output row. A level whose bytes stop short of a tile it needs takes
/// [`untile_level_by_block`], which names the first block that is missing.
fn untile_level(
    texture: &Texture,
    blob: &[u8],
    offset: usize,
    grid: (u32, u32, u32),
    block_bytes: usize,
) -> Result<(Vec<u8>, usize)> {
    let (width_blocks, height_blocks, tiles_x) = grid;
    let (wb, hb) = (width_blocks as usize, height_blocks as usize);
    let tiles_y = hb.div_ceil(8);
    let tile_bytes = micro_tile_bytes(block_bytes) as usize;
    let base = texture.data_offset + offset;
    let Some(span) = (tiles_x as usize)
        .checked_mul(tiles_y)
        .and_then(|tiles| tiles.checked_mul(tile_bytes))
        .and_then(|bytes| base.checked_add(bytes))
    else {
        return untile_level_by_block(texture, blob, offset, grid, block_bytes);
    };
    if span > blob.len() || wb.div_ceil(8) > tiles_x as usize {
        return untile_level_by_block(texture, blob, offset, grid, block_bytes);
    }

    let bc7 = texture.surface_format == SurfaceFormat::Bc7;
    let tiles = (tiles_y, wb.div_ceil(8), tiles_x as usize);
    let (out, corrupt) = match block_bytes {
        8 => untile_tiles::<8>(blob, base, tiles, (wb, hb), bc7),
        16 => untile_tiles::<16>(blob, base, tiles, (wb, hb), bc7),
        _ => return untile_level_by_block(texture, blob, offset, grid, block_bytes),
    };
    Ok((out, corrupt))
}

/// Where each of a tile's 64 stored blocks belongs inside it, as (x, y).
fn tile_places() -> [(usize, usize); 64] {
    std::array::from_fn(|slot| {
        let bit = |n: usize| (slot >> n) & 1;
        (
            bit(0) | (bit(2) << 1) | (bit(4) << 2),
            bit(1) | (bit(3) << 1) | (bit(5) << 2),
        )
    })
}

/// [`untile_level`]'s walk for a block of `B` bytes, so each block moves as one fixed-size copy
/// and not a call to `memcpy` with a length known only at run time. `tiles` is
/// `(tile rows, tile columns used, tile columns stored)`, `blocks` is `(width, height)` in blocks.
fn untile_tiles<const B: usize>(
    blob: &[u8],
    base: usize,
    (tiles_y, tiles_used, tiles_stored): (usize, usize, usize),
    (wb, hb): (usize, usize),
    bc7: bool,
) -> (Vec<u8>, usize) {
    let place = tile_places();
    let mut slots_of_row = [[0u8; 8]; 8];
    for (slot, &(x, y)) in place.iter().enumerate() {
        slots_of_row[y][x] = slot as u8;
    }
    let mut out = vec![0u8; wb * hb * B];
    let blocks_out = out.as_chunks_mut::<B>().0;
    let mut corrupt = 0usize;
    for tile_y in 0..tiles_y {
        for tile_x in 0..tiles_used {
            let start = base + (tile_y * tiles_stored + tile_x) * 64 * B;
            let tile = blob[start..start + 64 * B].as_chunks::<B>().0;
            // A tile whole inside the level, which is nearly every one: each output row is one
            // run of eight blocks, so no block needs a bounds check of its own.
            if (tile_x + 1) * 8 <= wb && (tile_y + 1) * 8 <= hb {
                let tile: &[[u8; B]; 64] = tile.try_into().expect("a tile is 64 blocks");
                if bc7 {
                    corrupt += tile
                        .iter()
                        .map(|block| usize::from(!has_valid_bc7_mode(block[0])))
                        .sum::<usize>();
                }
                for (y, slots) in slots_of_row.iter().enumerate() {
                    let at = (tile_y * 8 + y) * wb + tile_x * 8;
                    let run: &mut [[u8; B]; 8] = (&mut blocks_out[at..at + 8])
                        .try_into()
                        .expect("eight blocks");
                    for (block, &slot) in run.iter_mut().zip(slots) {
                        *block = tile[usize::from(slot) & 63];
                    }
                }
                continue;
            }
            for (slot, block) in tile.iter().enumerate() {
                let (x, y) = place[slot];
                let (bx, by) = (tile_x * 8 + x, tile_y * 8 + y);
                if bx >= wb || by >= hb {
                    continue;
                }
                corrupt += usize::from(bc7 && !has_valid_bc7_mode(block[0]));
                blocks_out[by * wb + bx] = *block;
            }
        }
    }
    (out, corrupt)
}

/// [`untile_level`] one block at a time in row-major order, which is the order
/// a missing block is reported in.
fn untile_level_by_block(
    texture: &Texture,
    blob: &[u8],
    offset: usize,
    (width_blocks, height_blocks, tiles_x): (u32, u32, u32),
    block_bytes: usize,
) -> Result<(Vec<u8>, usize)> {
    let bc7 = texture.surface_format == SurfaceFormat::Bc7;
    let mut out = Vec::with_capacity((width_blocks * height_blocks) as usize * block_bytes);
    let mut corrupt = 0usize;
    for by in 0..height_blocks {
        for bx in 0..width_blocks {
            let start = texture.data_offset
                + offset
                + micro_tiled_block_offset(bx, by, tiles_x, block_bytes) as usize;
            let block = blob
                .get(start..start + block_bytes)
                .ok_or(Error::DataOutOfBounds {
                    need: start + block_bytes,
                    got: blob.len(),
                })?;
            corrupt += usize::from(bc7 && !has_valid_bc7_mode(block[0]));
            out.extend_from_slice(block);
        }
    }
    Ok((out, corrupt))
}

/// Bytes per block of a surface this module untiles: BC1 (8) and BC7 (16).
fn micro_tiled_block_bytes(texture: &Texture) -> Result<usize> {
    match texture.surface_format {
        SurfaceFormat::Bc1 => Ok(8),
        SurfaceFormat::Bc7 => Ok(16),
        format => Err(Error::UnsupportedFormat { format }),
    }
}

fn decode_micro_tiled(texture: &Texture, blob: &[u8]) -> Result<Vec<[u8; 4]>> {
    let block_bytes = micro_tiled_block_bytes(texture)?;
    let (width_blocks, height_blocks, tiles_x, _tiles_y) = base_level_tile_grid(texture);
    let (blocks, corrupt) = untile_level(
        texture,
        blob,
        0,
        (width_blocks, height_blocks, tiles_x),
        block_bytes,
    )?;
    if corrupt > 0 {
        return Err(Error::CorruptBlocks { count: corrupt });
    }
    if texture.surface_format == SurfaceFormat::Bc1 {
        return row_major_blocks(&blocks, texture.width, texture.height, 8, |b| {
            crate::bcn::dxt1(b.try_into().expect("checked length"))
        });
    }
    row_major_blocks(&blocks, texture.width, texture.height, 16, |b| {
        crate::bcn::bc7(b.try_into().expect("checked length"))
    })
}

pub(super) fn bc7_level(blocks: &[u8], width: u32, height: u32) -> Option<Vec<[u8; 4]>> {
    row_major_blocks(blocks, width, height, 16, |b| {
        crate::bcn::bc7(b.try_into().expect("checked length"))
    })
    .ok()
}

/// Every mip level's BC7 blocks, untiled and row-major, base level first.
///
/// Levels follow one another, each padded to whole 8x8-block micro tiles:
/// `ceil(wb/8) * ceil(hb/8) * 1024` bytes for a level `wb` x `hb` blocks. That
/// accounts for every byte past the header of 15,413 of the 15,4xx BC7 `.gnf`
/// files on disc - see `docs/formats/gnf.md`.
pub(super) fn block_levels(texture: &Texture, blob: &[u8]) -> Result<Vec<Vec<u8>>> {
    let block_bytes = micro_tiled_block_bytes(texture)?;
    if texture.tile_mode.0 != super::TileMode::THIN_1D_THIN {
        return Err(Error::Tiled {
            tile_mode: texture.tile_mode.0,
        });
    }
    let count = usize::from(
        texture
            .last_mip_level
            .saturating_sub(texture.base_mip_level),
    ) + 1;
    let grids: Vec<(u32, u32, u32, u32)> = (0..count)
        .map(|level| level_tile_grid(texture, level))
        .collect();
    let expected: usize = grids
        .iter()
        .enumerate()
        .map(|(level, &(_, _, tx, _))| {
            (tx * level_tile_rows(texture, level)) as usize * micro_tile_bytes(block_bytes) as usize
        })
        .sum();
    // Exact, not "at least": a cubemap or array carries more than one chain, and
    // reading its first as the only one would be a wrong picture.
    let found = blob.len().saturating_sub(texture.data_offset);
    if found != expected {
        return Err(Error::ChainLayout { expected, found });
    }
    let mut levels = Vec::with_capacity(count);
    let mut offset = 0usize;
    let mut corrupt = 0usize;
    for (level, (width_blocks, height_blocks, tiles_x, _)) in grids.into_iter().enumerate() {
        let (blocks, bad) = untile_level(
            texture,
            blob,
            offset,
            (width_blocks, height_blocks, tiles_x),
            block_bytes,
        )?;
        corrupt += bad;
        levels.push(blocks);
        offset += (tiles_x * level_tile_rows(texture, level)) as usize
            * micro_tile_bytes(block_bytes) as usize;
    }
    if corrupt > 0 {
        return Err(Error::CorruptBlocks { count: corrupt });
    }
    Ok(levels)
}

/// Level `level`'s visible block grid and the tiles one of its rows stores, as
/// `(blocks across, blocks down, tiles across, tiles down)`.
///
/// A power-of-two-padded surface (`is_pow2_pad`) keeps each level's row pitch at
/// the base pitch halved, not at the level's own width. `docs/formats/gnf.md`,
/// "Padded mip levels".
fn level_tile_grid(texture: &Texture, level: usize) -> (u32, u32, u32, u32) {
    if level == 0 {
        return base_level_tile_grid(texture);
    }
    let width = (texture.width >> level).max(1);
    let wb = width.div_ceil(4);
    let hb = (texture.height >> level).max(1).div_ceil(4);
    let pitch = if texture.is_pow2_pad {
        (texture.pitch >> level).max(width)
    } else {
        width
    };
    (
        wb,
        hb,
        pitch.div_ceil(4).div_ceil(8),
        level_tile_rows(texture, level),
    )
}

/// Rows of micro tiles level `level` occupies on disc: under `is_pow2_pad` its
/// height is rounded up to a power of two first.
fn level_tile_rows(texture: &Texture, level: usize) -> u32 {
    let height = (texture.height >> level).max(1);
    let stored = if texture.is_pow2_pad {
        height.next_power_of_two()
    } else {
        height
    };
    stored.div_ceil(4).div_ceil(8)
}

/// Walks a row-major grid of 4x4 blocks, `unit_len` bytes each, decoding each
/// with `decode_block` into an RGBA8 raster of `width` x `height`. Only reached
/// for a linear surface, so block index `by * blocks_x + bx` is the byte order.
fn row_major_blocks(
    data: &[u8],
    width: u32,
    height: u32,
    unit_len: usize,
    decode_block: impl Fn(&[u8]) -> [[u8; 4]; 16],
) -> Result<Vec<[u8; 4]>> {
    let blocks_x = width.div_ceil(4);
    let blocks_y = height.div_ceil(4);
    let mut out = vec![[0u8; 4]; (width * height) as usize];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let index = (by * blocks_x + bx) as usize;
            let start = index * unit_len;
            let block = data
                .get(start..start + unit_len)
                .ok_or(Error::DataOutOfBounds {
                    need: start + unit_len,
                    got: data.len(),
                })?;
            let texels = decode_block(block);
            if (bx + 1) * 4 <= width && (by + 1) * 4 <= height {
                // A block inside the picture: four rows of four.
                for (ty, row) in texels.as_chunks::<4>().0.iter().enumerate() {
                    let at = ((by * 4 + ty as u32) * width + bx * 4) as usize;
                    out[at..at + 4].copy_from_slice(row);
                }
                continue;
            }
            for ty in 0..4 {
                for tx in 0..4 {
                    let px = bx * 4 + tx;
                    let py = by * 4 + ty;
                    if px < width && py < height {
                        out[(py * width + px) as usize] = texels[(ty * 4 + tx) as usize];
                    }
                }
            }
        }
    }
    Ok(out)
}

pub(super) fn half_floats(texture: &Texture, blob: &[u8]) -> Result<Vec<u16>> {
    if texture.surface_format != SurfaceFormat::Format16
        || texture.channel_type != super::ChannelType::Float
    {
        return Err(Error::UnsupportedFormat {
            format: texture.surface_format,
        });
    }
    if texture.tile_mode.0 != super::TileMode::THIN_1D_THIN {
        return Err(Error::Tiled {
            tile_mode: texture.tile_mode.0,
        });
    }
    let (w, h) = (texture.width, texture.height);
    let tiles_x = w.div_ceil(8);
    let mut out = vec![0u16; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let at = texture.data_offset + micro_tiled_block_offset(x, y, tiles_x, 2) as usize;
            let bytes = blob.get(at..at + 2).ok_or(Error::DataOutOfBounds {
                need: at + 2,
                got: blob.len(),
            })?;
            out[(y * w + x) as usize] = u16::from_le_bytes([bytes[0], bytes[1]]);
        }
    }
    Ok(out)
}

/// Bytes one slice of level `level` occupies in a square BC7 cube array: whole micro tiles of
/// `ceil(w/4)` blocks a side, so at least one tile.
fn cube_slice_bytes(width: u32, level: u32) -> usize {
    let blocks = (width >> level).max(1).div_ceil(4);
    let tiles = blocks.div_ceil(8) as usize;
    tiles * tiles * micro_tile_bytes(16) as usize
}

pub(super) fn cube_faces(
    texture: &Texture,
    blob: &[u8],
    level: u32,
    cube: u32,
) -> Result<[Vec<[u8; 4]>; 6]> {
    if texture.surface_format != SurfaceFormat::Bc7 {
        return Err(Error::UnsupportedFormat {
            format: texture.surface_format,
        });
    }
    if texture.tile_mode.0 != super::TileMode::THIN_1D_THIN {
        return Err(Error::Tiled {
            tile_mode: texture.tile_mode.0,
        });
    }
    let slices = u32::from(
        texture
            .last_array_slice
            .saturating_sub(texture.base_array_slice),
    ) + 1;
    let stored = slices.next_power_of_two() as usize;
    let levels = u32::from(
        texture
            .last_mip_level
            .saturating_sub(texture.base_mip_level),
    ) + 1;
    let expected: usize = (0..levels)
        .map(|k| stored * cube_slice_bytes(texture.width, k))
        .sum();
    let found = blob.len().saturating_sub(texture.data_offset);
    if found != expected {
        return Err(Error::ChainLayout { expected, found });
    }
    if level >= levels || 6 * (cube + 1) > slices {
        return Err(Error::DataOutOfBounds {
            need: expected + 1,
            got: found,
        });
    }
    let side = (texture.width >> level).max(1);
    let blocks = side.div_ceil(4);
    let base: usize = (0..level)
        .map(|k| stored * cube_slice_bytes(texture.width, k))
        .sum();
    let slice_bytes = cube_slice_bytes(texture.width, level);
    let mut faces: [Vec<[u8; 4]>; 6] = Default::default();
    for (face, out) in faces.iter_mut().enumerate() {
        let offset = base + (6 * cube as usize + face) * slice_bytes;
        let grid = (blocks, blocks, blocks.div_ceil(8));
        let (raw, corrupt) = untile_level(texture, blob, offset, grid, 16)?;
        if corrupt > 0 {
            return Err(Error::CorruptBlocks { count: corrupt });
        }
        *out = bc7_level(&raw, side, side).ok_or(Error::DataOutOfBounds {
            need: raw.len() + 1,
            got: raw.len(),
        })?;
    }
    Ok(faces)
}

#[cfg(test)]
mod tests;

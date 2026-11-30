//! Wipeout Pure's open sea: the `sea` node's reference height and the three `blob` textures
//! its passes read (`docs/rendering/water.md`, "Pure: the `sea` node").
//!
//! A `sea` payload is a mesh payload, so its geometry is read by the mesh builder; this module
//! reads what the mesh reader does not.

use oag_bytes::le;

use crate::vex::{self, EmbeddedTexture, Error, Node, Result, StoredTexture};

/// The offset of a mesh payload's bounding-box minimum `y`.
const BOX_MIN_Y: usize = 0x14;

/// A `blob` payload's header: the dimensions, depth, level count and flags, then the palette.
const BLOB_WIDTH: usize = 0x10;
const BLOB_HEIGHT: usize = 0x12;
const BLOB_BITS: usize = 0x14;
const BLOB_LEVELS: usize = 0x16;
const BLOB_FLAGS: usize = 0x17;
const BLOB_PALETTE: usize = 0x20;

/// How many `blob` nodes a file with a sea carries: one per role.
const BLOBS: usize = 3;

/// A file's open sea, as far as the mesh reader does not read it.
#[derive(Debug, Clone)]
pub struct Sea {
    /// The `sea` nodes' indices in [`vex::nodes`]' list.
    pub nodes: Vec<usize>,
    /// The lowest authored bounding-box `y` of those nodes: the height the glint's coordinate
    /// is measured from.
    pub floor: f32,
    /// The surface picture, the first `blob`: both scrolled layers.
    pub surface: EmbeddedTexture,
    /// The second `blob`: its alpha cuts the glint's full-strength mask.
    pub mask: EmbeddedTexture,
    /// The third `blob`: the glint.
    pub glint: EmbeddedTexture,
}

/// The open sea of a `.vex`, or `None` where it authors no `sea` node.
///
/// # Errors
///
/// A tree that will not walk, or a file with a `sea` node whose bounds or three `blob`
/// textures do not decode.
pub fn read(data: &[u8]) -> Result<Option<Sea>> {
    let classes = vex::classes_of(data)?;
    let (Some(sea_class), Some(blob_class)) = (classes.sea, classes.blob) else {
        return Ok(None);
    };
    let tree = vex::nodes(data)?;
    let mut nodes = Vec::new();
    let mut floor = f32::MAX;
    for (index, node) in tree.iter().enumerate() {
        if node.class_id != sea_class {
            continue;
        }
        let payload = &data[node.payload()];
        let y = le::f32_at(payload, BOX_MIN_Y).ok_or(Error::OutOfBounds {
            what: "sea node bounds",
            end: BOX_MIN_Y + 4,
            len: payload.len(),
        })?;
        floor = floor.min(y);
        nodes.push(index);
    }
    if nodes.is_empty() {
        return Ok(None);
    }
    let blobs: Vec<&Node> = tree.iter().filter(|n| n.class_id == blob_class).collect();
    let [surface, mask, glint]: [&Node; BLOBS] =
        blobs
            .as_slice()
            .try_into()
            .map_err(|_| Error::OutOfBounds {
                what: "the sea's three blob nodes",
                end: BLOBS,
                len: blobs.len(),
            })?;
    Ok(Some(Sea {
        nodes,
        floor,
        surface: blob(data, surface)?,
        mask: blob(data, mask)?,
        glint: blob(data, glint)?,
    }))
}

/// One `blob` payload as a texture: a palette and a swizzled texel chain, laid out as a
/// `Texture` node's block is.
fn blob(data: &[u8], node: &Node) -> Result<EmbeddedTexture> {
    let payload = &data[node.payload()];
    let short = |end: usize| Error::OutOfBounds {
        what: "blob texture",
        end,
        len: payload.len(),
    };
    if payload.len() < BLOB_PALETTE {
        return Err(short(BLOB_PALETTE));
    }
    let bits_per_pixel = payload[BLOB_BITS];
    if !matches!(bits_per_pixel, 4 | 8) {
        return Err(short(BLOB_BITS + 1));
    }
    let texels_at = BLOB_PALETTE + 4 * (1usize << bits_per_pixel);
    let (Some(width), Some(height)) = (
        le::u16_at(payload, BLOB_WIDTH),
        le::u16_at(payload, BLOB_HEIGHT),
    ) else {
        return Err(short(BLOB_PALETTE));
    };
    let base = vex::texture_row_stride(width, bits_per_pixel) * usize::from(height);
    if payload.len() < texels_at + base {
        return Err(short(texels_at + base));
    }
    let stored = StoredTexture {
        width,
        height,
        bits_per_pixel,
        mip_count: payload[BLOB_LEVELS],
        flags: payload[BLOB_FLAGS],
        palette: &payload[BLOB_PALETTE..texels_at],
        texels: &payload[texels_at..],
        node,
    };
    Ok(vex::decode_indexed(&stored, None))
}

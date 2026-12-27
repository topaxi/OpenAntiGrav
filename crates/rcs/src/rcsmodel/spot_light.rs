//! A circuit's authored spot lights: the table the header's `+0x28` word
//! points at in an HD `.rcsmodel`, and the indices each chunk lists.
//!
//! The record layout and the per-chunk list are read from the program in
//! `docs/rendering/hd-spot-lights.md`.

use oag_bytes::ByteOrder;

use super::{Error, Result};

/// Bytes of one record.
const RECORD_LEN: usize = 0x120;

/// How many lights one draw samples: the programs stop at `Spot2`.
pub const SPOTS_PER_CHUNK: usize = 2;

/// The `+0x28` header word, which names the table's four-word header.
const TABLE_WORD: usize = 0x28;

const PROJ: usize = 0x40;
const COLOUR: usize = 0x30;
const FALLOFF: usize = 0xe0;
const COOKIE: usize = 0xf8;
const ID: usize = 0x118;

/// The render-block fields a chunk lists its lights in.
const LIST_COUNT: usize = 0x08;
const LIST: usize = 0x0c;

/// One authored spot light.
#[derive(Debug, Clone, PartialEq)]
pub struct SpotLight {
    /// World position.
    pub position: [f32; 3],
    /// The world-to-light-texture matrix, row-vector convention: the cookie's
    /// coordinate is `(p, 1) * proj` as `xy / w`, lit only where `w >= 0`.
    pub proj: [[f32; 4]; 4],
    /// Colour before `Lighting.Spotlight colour scale`.
    pub colour: [f32; 3],
    /// The distance past which the light adds nothing.
    pub outer: f32,
    /// `1 / (outer - inner)`: the light's strength is
    /// `saturate((outer - distance) * inverse_range)`.
    pub inverse_range: f32,
    /// The cone's full angle in radians.
    pub cone_angle: f32,
    /// The gobo texture the file names.
    pub cookie: String,
    /// The `.vex` `wospot` node's ID word.
    pub id: u32,
}

/// Reads the table an HD `.rcsmodel` header names, empty where it names none.
///
/// # Errors
///
/// [`Error::OutOfBounds`] when a header word, record or string leaves the file.
pub fn spot_lights(data: &[u8]) -> Result<Vec<SpotLight>> {
    let big = ByteOrder::Big;
    let need = |end: usize, what: &'static str| {
        if end > data.len() {
            Err(Error::OutOfBounds {
                what,
                end,
                len: data.len(),
            })
        } else {
            Ok(())
        }
    };
    need(TABLE_WORD + 4, "the spot-light table word")?;
    let table = big.u32(data, TABLE_WORD) as usize;
    if table == 0 {
        return Ok(Vec::new());
    }
    need(table + 0x10, "the spot-light table header")?;
    let count = big.u32(data, table + 8) as usize;
    let records = big.u32(data, table + 0xc) as usize;
    let vec3 = |at: usize| -> [f32; 3] { std::array::from_fn(|i| big.f32(data, at + 4 * i)) };
    (0..count)
        .map(|k| {
            let r = records + k * RECORD_LEN;
            need(r + RECORD_LEN, "a spot-light record")?;
            let path = big.u32(data, r + COOKIE) as usize;
            need(path, "a spot light's cookie path")?;
            let end = data[path..]
                .iter()
                .position(|&b| b == 0)
                .map_or(data.len(), |n| path + n);
            Ok(SpotLight {
                position: vec3(r),
                proj: std::array::from_fn(|row| {
                    std::array::from_fn(|col| big.f32(data, r + PROJ + 16 * row + 4 * col))
                }),
                colour: vec3(r + COLOUR),
                outer: big.f32(data, r + FALLOFF),
                inverse_range: big.f32(data, r + FALLOFF + 4),
                cone_angle: big.f32(data, r + FALLOFF + 8),
                cookie: String::from_utf8_lossy(&data[path..end]).into_owned(),
                id: big.u32(data, r + ID),
            })
        })
        .collect()
}

/// The lights the chunk whose render-block record sits at `record` lists, in
/// file order, `None` past the count.
pub(super) fn listed(data: &[u8], record: usize) -> [Option<u8>; SPOTS_PER_CHUNK] {
    let count = ByteOrder::Big.u32(data, record + LIST_COUNT) as usize;
    std::array::from_fn(|k| {
        (k < count)
            .then(|| ByteOrder::Big.u32(data, record + LIST + 4 * k))
            .and_then(|i| u8::try_from(i).ok())
    })
}

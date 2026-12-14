//! The skin weights and bone indices of a skinned vertex record, on both widths.

use super::vertex_decl::{self, VertexDecl};

type Skin = (Vec<[f32; 4]>, Vec<[u8; 4]>);

/// The four weights and bone indices of every vertex of a record whose declaration names both
/// [`vertex_decl::SKIN_WEIGHTS_HASH`] and [`vertex_decl::SKIN_INDICES_HASH`] in the types the
/// platform writes; two empty lists otherwise. A Vita index past 255 empties both.
pub(super) fn read(
    decl: Option<&VertexDecl>,
    ps4: bool,
    file: &[u8],
    vertex_at: usize,
    stride: usize,
    vertex_count: usize,
) -> Skin {
    let (weight_type, weight_bytes, index_type, index_bytes) = if ps4 {
        (vertex_decl::PS4_USHORT4_NORM, 2, vertex_decl::PS4_UBYTE4, 1)
    } else {
        (
            vertex_decl::VITA_UBYTE4_NORM,
            1,
            vertex_decl::VITA_USHORT4,
            2,
        )
    };
    let of = |hash, kind| {
        decl?
            .attribute(hash)
            .filter(|a| a.components == 4 && a.gxm_type == kind)
            .map(|a| usize::from(a.offset))
    };
    let (Some(w), Some(i)) = (
        of(vertex_decl::SKIN_WEIGHTS_HASH, weight_type),
        of(vertex_decl::SKIN_INDICES_HASH, index_type),
    ) else {
        return Skin::default();
    };
    if stride < w + 4 * weight_bytes || stride < i + 4 * index_bytes {
        return Skin::default();
    }
    let word = |at: usize, bytes: usize| -> u32 {
        (0..bytes).map(|b| u32::from(file[at + b]) << (8 * b)).sum()
    };
    let scale = if ps4 { 65535.0 } else { 255.0 };
    let mut weights = Vec::with_capacity(vertex_count);
    let mut indices = Vec::with_capacity(vertex_count);
    for v in 0..vertex_count {
        let at = vertex_at + v * stride;
        weights.push(std::array::from_fn(|k| {
            word(at + w + k * weight_bytes, weight_bytes) as f32 / scale
        }));
        let mut four = [0u8; 4];
        for (k, out) in four.iter_mut().enumerate() {
            let Ok(index) = u8::try_from(word(at + i + k * index_bytes, index_bytes)) else {
                return Skin::default();
            };
            *out = index;
        }
        indices.push(four);
    }
    (weights, indices)
}

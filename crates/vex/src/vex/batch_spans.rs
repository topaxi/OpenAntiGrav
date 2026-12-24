//! A batch as the file lays it out: its header, and where its vertices are.

use super::*;

/// One batch of [`mesh_batch_spans`].
#[derive(Debug, Clone)]
pub struct BatchSpan {
    /// The header's fields; [`Batch::vertices`] is empty.
    pub batch: Batch,
    /// The vertex count of the block drawn: the alternate one where the header has it.
    pub vertex_count: usize,
    /// Where in the mesh payload the vertices are: raw GE vertices on PSP, the VIF
    /// packet on PS2.
    pub vertex_bytes: std::ops::Range<usize>,
}

/// The batches of one list of a mesh payload, without decoding a vertex, for a renderer
/// that hands the bytes to the hardware as they are.
pub fn mesh_batch_spans(payload: &[u8], batch_list: u8) -> Result<Vec<BatchSpan>> {
    if payload.len() < 0x30 {
        return Err(Error::TooShort { got: payload.len() });
    }

    let header_u16 = |at: usize| {
        le::u16_at(payload, at).expect("the loop condition keeps a 0x40-byte header in range")
    };
    let header_f32 = |at: usize| {
        le::f32_at(payload, at).expect("the loop condition keeps a 0x40-byte header in range")
    };

    // File offsets from the payload start (the loader relocates them to pointers).
    let list_offset = le::u32_at(payload, if batch_list == 0 { 4 } else { 8 })
        .expect("the length check above covers the 0x30-byte header")
        as usize;
    let terminator = if batch_list == 0 { 1u16 } else { 2 };

    let mut out = Vec::new();
    let mut at = list_offset;

    while at + 0x40 <= payload.len() {
        let pass_mask = header_u16(at);
        if pass_mask & terminator == 0 {
            break;
        }

        let flags = payload[at + 3];
        let header_size = if flags & 0x40 != 0 { 0x80 } else { 0x40 };

        let use_alternate = header_u16(at + 6) != 0;
        let vertex_count = usize::from(header_u16(at + if use_alternate { 6 } else { 4 }));
        let primitive_type = payload[at + if use_alternate { 9 } else { 8 }];
        let vertex_type = header_u16(at + 0x0a);
        let payload_size = usize::from(header_u16(at + 0x0c));
        let alternate_offset = usize::from(header_u16(at + 0x0e));
        let scale = header_f32(at + 0x10);

        // A PS2 batch's payload is a VIF packet, with float bounds already in
        // position space. See `is_vif_batch`.
        let (vertices, bounds) = if is_vif_batch(vertex_type) {
            if at + 0x3c > payload.len() {
                return Err(Error::OutOfBounds {
                    what: "batch bounds",
                    end: at + 0x3c,
                    len: payload.len(),
                });
            }
            let corner = |off: usize| {
                [
                    header_f32(at + off),
                    header_f32(at + off + 4),
                    header_f32(at + off + 8),
                ]
            };
            (
                at + header_size..at + header_size + payload_size,
                (corner(0x20), corner(0x30)),
            )
        } else {
            let layout = VertexLayout::from_vertex_type(vertex_type)?;

            let base = at + header_size + if use_alternate { alternate_offset } else { 0 };
            let end = base + vertex_count * layout.stride;
            if end > payload.len() {
                return Err(Error::OutOfBounds {
                    what: "batch vertices",
                    end,
                    len: payload.len(),
                });
            }

            let corner = |off: usize| {
                let mut v = [0.0f32; 3];
                for (i, c) in v.iter_mut().enumerate() {
                    let raw = i16::from_le_bytes([
                        payload[at + off + i * 2],
                        payload[at + off + i * 2 + 1],
                    ]);
                    *c = f32::from(raw) / POSITION_DIVISOR * scale;
                }
                v
            };
            (base..end, (corner(0x18), corner(0x20)))
        };

        let depth_bias = batch_flags::depth_bias(vertex_type, pass_mask, payload[at + 0x29]);
        let batch = Batch {
            pass_mask,
            material_index: payload[at + 2],
            primitive_type,
            vertex_type,
            scale,
            vertices: Vec::new(),
            declared_vertex_count: header_u16(at + 4),
            bounds,
            header_flags: flags,
            depth_bias,
        };
        out.push(BatchSpan {
            batch,
            vertex_count,
            vertex_bytes: vertices,
        });

        // `payload_size` covers the vertex data only.
        let step = header_size + payload_size;
        if step == 0 {
            break;
        }
        at += step;
    }

    Ok(out)
}

/// [`mesh_batches`]' view of one span.
pub(super) fn decode(payload: &[u8], span: BatchSpan) -> Result<Batch> {
    let BatchSpan {
        mut batch,
        vertex_count,
        vertex_bytes,
    } = span;
    batch.vertices = if is_vif_batch(batch.vertex_type) {
        vif_vertices(
            payload,
            vertex_bytes.start,
            vertex_bytes.len(),
            batch.vertex_type,
            batch.primitive_type,
        )?
    } else {
        let layout = VertexLayout::from_vertex_type(batch.vertex_type)?;
        (0..vertex_count)
            .map(|i| {
                let at = vertex_bytes.start + i * layout.stride;
                decode_vertex(payload, at, &layout, batch.scale)
            })
            .collect()
    };
    Ok(batch)
}

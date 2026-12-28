//! Whether a `.vex` file's render geometry is in the file or beside it.
//!
//! Its own module because the test grew a second half when Wipeout 2048
//! arrived. Here rather than in `oag_mesh` because it reads the node tree and
//! nothing else, and a race with nothing to draw still asks it.

use crate::vex;

/// Whether this `.vex`'s render geometry lives outside the file.
///
/// True for a PS3 `.vex`, and that is the whole of the test: **Wipeout HD moved
/// its meshes into a `.rcsmodel` beside each `.vex`** - 643 of them, 686 MiB,
/// undecoded - and left the node tree, the transforms, the spline, the collision
/// soup and the pad volumes exactly where they were. So an HD model parses
/// perfectly and yields no triangles, which is indistinguishable from a decoder
/// bug unless something says so.
///
/// Byte order used to be the whole of the test, on the reasoning that a
/// big-endian `.vex` is a PS3 one and no PSP or PS2 pressing ships one. **That
/// is still true and is no longer sufficient**: Wipeout 2048 exports the same
/// way on a little-endian console, so a byte-order test answers `false` for a
/// file whose geometry is every bit as external as HD's, and the `.vex` then
/// goes to a batch decoder that fails on the first header with
/// `unsupported GU vertex type 0x0000`.
///
/// So the second half asks the file rather than the console: **a mesh batch
/// declaring vertex type `0` declares no vertex format**, which is what an
/// exporter writes when the vertices are somewhere else. Checked on the first
/// mesh node the tree carries, because the export decision is per file.
/// A tree with no mesh node at all answers by its first speed pad, whose payload is a
/// mesh's: Omega's `zone_3` arena is one, and keeps every mesh in its `.rcsmodel`.
///
/// The byte-order half is kept ahead of it rather than replaced by it: an HD
/// `.vex` answers `true` on either test, and keeping the cheap one first means
/// this cannot start disagreeing with the twenty-eight circuits already
/// measured through it.
#[must_use]
pub fn geometry_is_external(data: &[u8]) -> bool {
    if !vex::has_magic(data) {
        return false;
    }
    if vex::byte_order(data) == oag_bytes::ByteOrder::Big {
        return true;
    }
    let Ok(nodes) = vex::nodes(data) else {
        return false;
    };
    let Ok(classes) = vex::classes_of(data) else {
        return false;
    };
    let Some(mesh) = classes.mesh else {
        return false;
    };
    let first = |class| nodes.iter().find(|node| node.class_id == class);
    first(mesh)
        .or_else(|| first(classes.speedup_pad?))
        .and_then(|node| vex::mesh_first_vertex_type(&data[node.payload()]))
        == Some(0)
}

/// Where an external-geometry mesh payload carries the hash its geometry is
/// found by, and where its material array starts, four bytes past the
/// in-file form's.
const HASH_AT: usize = 0x30;
const MATERIALS_AT: usize = 0x34;

/// The hash a little-endian external-geometry mesh payload names its geometry
/// by: the word a Vita or PS4 `.rcsmodel` mesh object repeats at its `+0x04`.
///
/// Omega's `Billboard_ConstructResource` (`0x016e53a0`) joins a `Mesh_Importer`
/// node to a model mesh by exactly this pair
/// (`docs/ghidra/functions/ps4-omega-eu/billboards.md`, "The UV keys").
#[must_use]
pub fn external_mesh_hash(payload: &[u8]) -> Option<u32> {
    if payload.len() < MATERIALS_AT {
        return None;
    }
    oag_bytes::le::u32_at(payload, HASH_AT)
}

/// Every material's texture-transform block of a little-endian
/// external-geometry mesh payload, in material order: Pulse's keyframe block
/// ([`vex::mesh_tex_transforms`]) behind a material array that starts at
/// `+0x34`.
///
/// Wipeout 2048 and the Omega Collection author their billboards' UV motion
/// here, where Wipeout HD's `.rcsmodel` carries an Edge Animation curve. Read
/// off Omega's `Mesh_Importer` loader and its per-frame update
/// (`docs/ghidra/functions/ps4-omega-eu/billboards.md`, "The UV keys").
#[must_use]
pub fn external_mesh_tex_transforms(payload: &[u8]) -> Vec<Option<vex::TexTransform>> {
    if payload.len() < MATERIALS_AT {
        return Vec::new();
    }
    let material_count = usize::from(
        oag_bytes::le::u16_at(payload, 2).expect("the length check above covers the header"),
    );
    (0..material_count)
        .map(|i| vex::mesh_tex_transform_at(payload, MATERIALS_AT, i))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version 6 file of childless nodes, each a mesh payload of one batch with the vertex type
    /// given beside its class.
    fn file(nodes: &[(u32, u16)]) -> Vec<u8> {
        const HEADER: u16 = 0x20;
        let mut tree = Vec::new();
        for &(class, vertex_type) in nodes {
            let mut payload = vec![0u8; 0x80];
            payload[4..8].copy_from_slice(&0x40u32.to_le_bytes());
            payload[0x40..0x42].copy_from_slice(&1u16.to_le_bytes());
            payload[0x4a..0x4c].copy_from_slice(&vertex_type.to_le_bytes());
            let mut header = vec![0u8; usize::from(HEADER)];
            header[0..4].copy_from_slice(&class.to_le_bytes());
            header[4..6].copy_from_slice(&HEADER.to_le_bytes());
            header[8..12].copy_from_slice(&(payload.len() as u32).to_le_bytes());
            tree.extend(header);
            tree.extend(payload);
        }
        let mut out = vec![0u8; 16];
        out[0] = 6;
        out[4..8].copy_from_slice(&(tree.len() as u32).to_le_bytes());
        out[12..16].copy_from_slice(b"VEXX");
        out.extend(tree);
        out
    }

    /// The mesh node decides where there is one, and a speed pad only where there is none.
    #[test]
    fn a_tree_without_a_mesh_answers_by_its_speed_pad() {
        const HERE: u16 = 0x0123;
        let (mesh, pad) = (vex::CLASS_MESH, vex::CLASS_SPEEDUP_PAD);
        assert!(geometry_is_external(&file(&[(mesh, 0)])));
        assert!(!geometry_is_external(&file(&[(mesh, HERE)])));
        assert!(!geometry_is_external(&file(&[(pad, 0), (mesh, HERE)])));
        assert!(geometry_is_external(&file(&[(pad, 0)])));
        assert!(!geometry_is_external(&file(&[(pad, HERE)])));
        assert!(!geometry_is_external(&file(&[])));
    }
}

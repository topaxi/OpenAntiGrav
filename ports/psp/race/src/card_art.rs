//! A card's model kept small: of its file, the vertices alone. An advert's file is mostly
//! nodes, names and textures already copied out of it.

use alloc::vec::Vec;

use oag_vex::vex;

use super::{Aligned, Circuit};

impl Circuit {
    /// Lets the file go but for the pieces' vertices, and says how many bytes of it are
    /// kept. For a model with no sky.
    pub fn keep_vertices_alone(&mut self) -> usize {
        let mut kept = Vec::new();
        for piece in &mut self.pieces {
            let Ok(layout) = vex::VertexLayout::from_vertex_type(piece.kind as u16) else {
                continue;
            };
            let len = piece.count * layout.stride;
            let at = kept.len();
            // SAFETY: the batch's own vertices, inside the file's copy.
            kept.extend_from_slice(unsafe {
                core::slice::from_raw_parts(self.file.at(piece.at), len)
            });
            kept.resize(kept.len().next_multiple_of(16), 0);
            piece.at = at;
        }
        self.file = Aligned::new(&kept);
        // SAFETY: the copy just made, alive as long as `self`.
        unsafe {
            psp::sys::sceKernelDcacheWritebackRange(self.file.at(0).cast(), kept.len() as u32)
        };
        kept.len()
    }

    /// Whether no node and no texture moves: every time draws the same picture.
    pub fn is_still(&self) -> bool {
        self.nodes.is_empty() && self.scrolls.is_empty()
    }
}

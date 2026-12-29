//! The billboard cards' half of a circuit: which quads show which target, which of them are
//! in view, and a card's model kept small.

use alloc::vec;
use alloc::vec::Vec;

use glam::Mat4;
use oag_vex::vex;

use super::{Aligned, Circuit};
use crate::{camera, gu};

/// By texture, the target it shows in place of itself and the card's bit, for a card's
/// placeholder.
pub(super) type Targets = Vec<Option<(usize, u8)>>;

impl Circuit {
    /// The quads that bind a card's textures show the target that many bytes into video
    /// memory, each card by its place here. Before [`Circuit::record`].
    pub fn set_cards(&mut self, cards: Vec<(Vec<usize>, usize)>) {
        let mut targets: Targets = vec![None; self.textures.len()];
        for (bit, (textures, target)) in cards.into_iter().enumerate() {
            for t in textures {
                if let Some(at) = targets.get_mut(t) {
                    *at = Some((target, bit as u8));
                }
            }
        }
        for piece in &mut self.pieces {
            piece.card = piece
                .texture
                .is_some_and(|t| targets.get(t).is_some_and(Option::is_some));
        }
        self.cards = targets;
        self.near_to = None;
    }

    fn card_of(&self, texture: Option<usize>) -> Option<(usize, u8)> {
        texture.and_then(|t| self.cards.get(t).copied().flatten())
    }

    /// Binds the card `texture` stands for, if it stands for one.
    pub(super) fn bind_card(&self, screen: &mut gu::Gpu, texture: Option<usize>) -> bool {
        let Some((target, _)) = self.card_of(texture) else {
            return false;
        };
        screen.card_texture(target);
        true
    }

    /// The cards [`Circuit::draw`] would draw a quad of, a bit each.
    pub fn cards_in_sight(&mut self, view: &Mat4, tan: (f32, f32), in_sight: u64) -> u32 {
        self.look(in_sight);
        let mut seen = 0_u32;
        for &at in &self.near_cards {
            let Some((_, bit)) = self.card_of(self.pieces[self.near[at].piece].texture) else {
                continue;
            };
            if seen & (1 << bit) == 0 {
                let (centre, radius) = self.stands(&self.bounds[at]);
                if camera::sees_in(view, tan.0, tan.1, centre, radius) {
                    seen |= 1 << bit;
                }
            }
        }
        seen
    }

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

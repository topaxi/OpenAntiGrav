//! The circuit's advert cards, as the gantry's is drawn (`gantry.rs`): each advert's model
//! through its own camera into a 128 x 128 target that its slots' quads show, placed by the
//! scenery's clock as the desktop's are (`docs/rendering/advert-cards.md`).

use alloc::string::String;
use alloc::vec::Vec;

use glam::Mat4;
use n3ds_drive::gantry::{adverts, model};
use oag_assets::Archives;

use crate::scene::Weight;
use crate::{disc, gantry, gu};

struct Card {
    art: disc::Circuit,
    view_projection: Mat4,
    /// Where in video memory the target lies.
    target: usize,
    /// Its bit in [`disc::Circuit::cards_in_sight`].
    bit: u32,
    /// The placing of everything that moves, as last painted; empty before the first.
    painted: Vec<u32>,
}

#[derive(Default)]
pub struct Cards {
    cards: Vec<Card>,
    /// The placing now, held from picture to picture.
    placing: Vec<u32>,
    /// Targets painted so far.
    pub paints: u32,
}

/// A card's target and the textures of the circuit that show it.
pub type Binding = (Vec<usize>, usize);

impl Cards {
    /// The adverts of the circuit `road`, their targets taken from `room`, with what the
    /// circuit binds to each, after `bound` cards already there. What does not read or has
    /// no room is said and left out, its quads drawn with the circuit's own texture.
    #[inline(never)]
    pub fn load(
        archives: &mut Archives,
        title: &oag_title::Title,
        (track, road): (&str, &[u8]),
        (room, bound): (&mut gu::VideoRoom, usize),
        mut say: impl FnMut(String),
    ) -> (Self, Vec<Binding>) {
        let loaded = adverts(archives, title, track, road, &mut say).unwrap_or_else(|error| {
            say(alloc::format!("adverts not drawn: {error}"));
            Vec::new()
        });
        let mut cards = Self::default();
        let mut bindings = Vec::new();
        for advert in loaded {
            match model(archives, &advert.name).and_then(|model| card(title, &model)) {
                Ok((mut card, kept)) => {
                    let Some(target) = room.target(gu::CARD_BYTES) else {
                        say(alloc::format!("{} not drawn: no video memory", advert.name));
                        continue;
                    };
                    card.target = target;
                    card.bit = 1 << (bound + bindings.len());
                    say(alloc::format!(
                        "advert {}: slots {:?}, {} B of vertices, {} draws of {} vertices, {}",
                        advert.name,
                        advert.slots,
                        kept,
                        card.art.batches(),
                        card.art.vertices,
                        if card.art.is_still() {
                            "still"
                        } else {
                            "moving"
                        }
                    ));
                    // Both placings have their room before the first picture.
                    cards.placing.clear();
                    cards.placing.push(u32::MAX);
                    card.art.placing(&mut cards.placing);
                    card.painted.reserve_exact(cards.placing.len());
                    cards.cards.push(card);
                    bindings.push((advert.textures, target));
                }
                Err(error) => say(alloc::format!("{} not drawn: {error}", advert.name)),
            }
        }
        (cards, bindings)
    }

    /// Paints each card `seen` has a bit for whose picture at `seconds` differs from the one
    /// in its target. Call every frame in [`gu::Gpu::begin_frame_with`].
    pub fn paint(&mut self, screen: &mut gu::Gpu, seconds: f32, seen: u32) {
        for card in &mut self.cards {
            let still = card.art.is_still();
            if seen & card.bit == 0 || (still && !card.painted.is_empty()) {
                continue;
            }
            card.art.animate(seconds, disc::EVERYWHERE);
            self.placing.clear();
            self.placing.push(u32::MAX);
            card.art.placing(&mut self.placing);
            if self.placing == card.painted {
                continue;
            }
            card.painted.clone_from(&self.placing);
            self.paints += 1;
            let art = &card.art;
            screen.card(card.target, card.view_projection, |screen| {
                // An advert's parts lie over one another, out of draw order, so they are
                // tested against each other as on the desktop. The square's depth is
                // cleared again with the frame's.
                screen.clear_depth();
                // SAFETY: a state call inside a frame.
                unsafe { psp::sys::sceGuEnable(psp::sys::GuState::DepthTest) };
                art.draw_pieces(screen, &[], &mut Weight::default());
            });
        }
    }
}

fn card(title: &oag_title::Title, model: &[u8]) -> Result<(Card, usize), String> {
    let Some(spec) = title.adverts else {
        return Err("the title draws no cards".into());
    };
    let view_projection = gantry::camera(model, spec)?;
    let mut art = disc::Circuit::from_vex(model, false)?;
    art.prelit_white();
    let kept = art.keep_vertices_alone();
    // Composed once, so that nothing is allocated as the card moves.
    art.animate(0.0, disc::EVERYWHERE);
    let card = Card {
        art,
        view_projection,
        target: 0,
        bit: 0,
        painted: Vec::new(),
    };
    Ok((card, kept))
}

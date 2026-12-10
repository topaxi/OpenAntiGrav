//! Page kind `5` of the HD and Fury cells' card (`FUN_8104eb54`, 2048's `eboot.elf`): the
//! target's wording over the difficulty's badge, and the medal row with what each medal takes.
//! `docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`, "The grid cell's card".

use super::{CardPaint, Draw, MapEvent};
use crate::frontend::Align;

/// What the target page says, resolved to text by the caller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardTarget {
    /// The cell's mode glyph in the header's right corner (`callout/<Mode>_HDMode`): HD's own
    /// set, not 2048's.
    pub mode_icon: String,
    /// `TARGET (SKILLED)`, `TARGET LAP TIME (NOVICE)`, `TARGET 200 (ELITE)`.
    pub title: String,
    /// The difficulty's badge in the box (`callout/HD_target_*`).
    pub badge: String,
    /// Gold, silver and bronze: the medal's hex (`callout/HD_<medal>_<difficulty>`) and the
    /// value that takes it.
    pub medals: [(String, String); 3],
}

impl CardTarget {
    /// The textures the page draws, for the caller to place on its sheet.
    pub fn textures(&self) -> impl Iterator<Item = &str> {
        [self.mode_icon.as_str(), self.badge.as_str()]
            .into_iter()
            .chain(self.medals.iter().map(|(art, _)| art.as_str()))
    }
}

/// A cell card's target page at each difficulty, and the one showing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardTargets {
    /// Easy, Medium, Hard.
    pub rungs: [CardTarget; 3],
    /// The index into [`Self::rungs`] the card shows, the profile's difficulty.
    pub rung: usize,
}

impl CardTargets {
    /// The page for the difficulty showing.
    #[must_use]
    pub fn shown(&self) -> &CardTarget {
        &self.rungs[self.rung.min(2)]
    }

    /// The textures of every difficulty, so a change of it draws without a load.
    pub fn textures(&self) -> impl Iterator<Item = &str> {
        self.rungs.iter().flat_map(CardTarget::textures)
    }
}

/// The badge's box, `Blue2048`: a tap on it turns the difficulty on.
pub(super) const BOX: [f32; 4] = [510.0, 242.0, 122.0, 100.0];
const TITLE_Y: f32 = 212.0;
const MEDAL_X: f32 = 788.0;
const MEDAL_Y: f32 = 210.0;
const MEDAL_PITCH: f32 = 65.0;
const MEDAL_SIZE: f32 = 65.0;
/// Where a medal's value stands against its hex: right-aligned 16 left of it, 16 down.
const VALUE_OFFSET: (f32, f32) = (-16.0, 16.0);
const TEXT_SCALE: f32 = 0.7;

impl CardPaint<'_> {
    pub(super) fn draw_target_page(&self, event: &MapEvent, out: &mut Vec<Draw>) {
        let Some(target) = event.card.target.as_ref().map(CardTargets::shown) else {
            return;
        };
        let blue = self.global_colour("Blue2048");
        let white = [1.0, 1.0, 1.0, 1.0];
        out.push(Draw::Fill {
            rect: BOX,
            color: blue,
        });
        if let Some(badge) = self.placed(&target.badge) {
            let (w, h) = (badge.width as f32, badge.height as f32);
            self.card_sprite(
                &target.badge,
                [
                    BOX[0] + (BOX[2] - w) * 0.5,
                    BOX[1] + (BOX[3] - h) * 0.5,
                    w,
                    h,
                ],
                white,
                out,
            );
        }
        out.push(self.bold_text(
            &target.title,
            BOX[0] + BOX[2] * 0.5,
            TITLE_Y,
            TEXT_SCALE,
            blue,
        ));
        for (row, (art, value)) in target.medals.iter().enumerate() {
            let y = MEDAL_Y + MEDAL_PITCH * row as f32;
            self.card_sprite(art, [MEDAL_X, y, MEDAL_SIZE, MEDAL_SIZE], white, out);
            let mut label = self.bold_text(
                value,
                MEDAL_X + VALUE_OFFSET.0,
                y + VALUE_OFFSET.1,
                TEXT_SCALE,
                blue,
            );
            if let Draw::Text { align, .. } | Draw::FacedText { align, .. } = &mut label {
                *align = Align::Right;
            }
            out.push(label);
        }
    }
}

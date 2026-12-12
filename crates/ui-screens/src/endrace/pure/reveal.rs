//! Wipeout Pure's `Show Unlocks` reveal, the screen a race is left through
//! (`docs/formats/pure-campaign.md`, "What the original reveals after a race").
//!
//! `Show Unlocks Root` in the front end's `Skin.xml` authors the picture, the
//! heading (`Congratulations!`), `You Have Unlocked:`, one `Text` the engine
//! fills with the entry on show and the `Confirm` legend. One page per entry,
//! each left by Confirm; past the last the caller goes on to the main menu.

use oag_ui::frontend::{Draw, Placed};
use oag_ui::screen::argb_to_rgba;

use super::{Layout, text_draw};

/// The screen's name in `Skin.xml`.
pub const SCREEN: &str = "Show Unlocks Root";

/// The widget the entry's words are written into.
const ENTRY_WIDGET: &str = "Text";

/// The pages of one reveal and the one on show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reveal {
    pages: Vec<String>,
    at: usize,
}

impl Reveal {
    /// A reveal of `pages`, each the words of one entry. `None` when there is nothing to show.
    #[must_use]
    pub fn new(pages: Vec<String>) -> Option<Self> {
        (!pages.is_empty()).then_some(Self { pages, at: 0 })
    }

    /// The words on show.
    #[must_use]
    pub fn page(&self) -> &str {
        &self.pages[self.at]
    }

    /// How many pages there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Always false: a reveal has at least one page.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Confirm: the next page, or `true` when the last one was left.
    pub fn confirm(&mut self) -> bool {
        self.at += 1;
        self.at >= self.pages.len()
    }

    /// A click anywhere confirms: the screen authors no menu.
    pub fn click(&mut self, pointer: &oag_ui::pointer::Pointer) -> bool {
        pointer.clicked && self.confirm()
    }
}

/// The reveal's draw list: the white ground, the picture, and every text of the
/// screen with the entry on show in `Text`.
#[must_use]
pub fn draw_list(
    reveal: &Reveal,
    layout: &Layout,
    sprites: &dyn Fn(&str) -> Option<Placed>,
) -> Vec<Draw> {
    let scale = layout.scale;
    let mut out = Vec::new();
    for fill in &layout.screen.fills {
        out.push(Draw::Fill {
            rect: [
                fill.x * scale[0],
                fill.y * scale[1],
                fill.width.unwrap_or(480.0) * scale[0],
                fill.height.unwrap_or(272.0) * scale[1],
            ],
            color: argb_to_rgba(fill.color),
        });
    }
    for image in &layout.screen.images {
        let Some(placed) = sprites(&image.src) else {
            continue;
        };
        let mut draw = image.sprite_draw(placed, image.x, image.y, image.color);
        if let Draw::Sprite { rect, .. } | Draw::TiledSprite { rect, .. } = &mut draw {
            *rect = [
                rect[0] * scale[0],
                rect[1] * scale[1],
                rect[2] * scale[0],
                rect[3] * scale[1],
            ];
        }
        out.push(draw);
    }
    for text in &layout.screen.texts {
        let words = if text.name.as_deref() == Some(ENTRY_WIDGET) {
            Some(reveal.page().to_string())
        } else {
            text.string.clone()
        };
        if let Some(words) = words {
            out.push(text_draw(text, &words, layout));
        }
    }
    out
}

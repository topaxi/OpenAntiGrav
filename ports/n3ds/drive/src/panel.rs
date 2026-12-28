//! The track panel over the flight as both ports draw it: laid out once, because from one
//! picture to the next only its fade and its wipe move.

use oag_raceplay::track_panel::Assets;
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::quads::HudStretch;
use oag_ui_screens::track_panel::Progress;

use crate::ui::Screen;

/// What moves: the alpha over every colour, and the grid `x` the name and the paragraph stop at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub alpha: f32,
    pub right: f32,
}

impl From<Progress> for Shown {
    fn from(progress: Progress) -> Self {
        Self {
            alpha: progress.alpha(),
            right: progress.right(),
        }
    }
}

/// The panel's triangles at full alpha. A picture multiplies [`Shown::alpha`] into each corner's
/// own colour, as [`Draw::fade`] does; no port reads the outline's alpha.
#[derive(Debug)]
pub struct Laid {
    /// What it was laid out from, besides the layout every circuit shares.
    texts: [String; 2],
    /// The lower bar, in the `Menu` face.
    pub bottom: Screen,
    /// The upper bar and the circuit's name, in the `Menu` face.
    pub top: Screen,
    /// The paragraph, in the `Default` face.
    pub body: Screen,
}

impl Laid {
    /// `assets`' panel on a screen of `viewport` pixels.
    #[must_use]
    pub fn new(assets: &Assets, viewport: (f32, f32, f32, f32)) -> Self {
        let lists = assets.draw_lists(Progress::UP).anchored(viewport);
        let screen = |list: &[Draw], atlas: &Atlas| {
            let mut screen = Screen::default();
            screen.list(list, atlas, 0, HudStretch::default());
            screen.settle();
            screen
        };
        Self {
            texts: [assets.name().to_owned(), assets.description().to_owned()],
            bottom: screen(&lists.bottom, &assets.menu_font),
            top: screen(&lists.top, &assets.menu_font),
            body: screen(&lists.body, &assets.default_font),
        }
    }

    /// Whether this is `assets`' panel still: another circuit or language has other texts.
    #[must_use]
    pub fn is_of(&self, assets: &Assets) -> bool {
        self.texts[0] == assets.name() && self.texts[1] == assets.description()
    }
}

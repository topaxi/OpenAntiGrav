//! The track panel over the flight, drawn by the menu's own painter in the panel's two faces.
//! The layout, the wipe and the fade are `n3ds_drive`'s and the desktop's.
//!
//! A copy per console: the draw calls are the PSP's GE (sceGu), which neither the other console nor wgpu
//! has. What is drawn and when is shared code (`docs/architecture/console-targets.md`,
//! "Draw code per console").

use alloc::boxed::Box;
use alloc::vec::Vec;

use n3ds_drive::field::Field;
use n3ds_drive::panel::Laid;
use n3ds_drive::ui::Screen;
use oag_raceplay::track_panel::Assets;
use psp::sys;

use crate::gu;
use crate::pages::{self, Band, Kept, glyph_bands, sheet_bands};

/// The grid the panel is authored on, which is the screen.
const GRID: (f32, f32) = (480.0, 272.0);
const VIEWPORT: (f32, f32, f32, f32) = (0.0, 0.0, GRID.0, GRID.1);

pub struct Panel {
    /// First, so it is dropped before what the GE reads.
    _waits: gu::Waits,
    /// The lower bar, the upper with the name, and the paragraph, made as the panel is wholly
    /// faded in.
    kept: Option<[Kept; 3]>,
    sheet: Vec<Band>,
    /// The `Menu` face of the bars and the name, then the `Default` face of the paragraph.
    faces: [Vec<Band>; 2],
    laid: Laid,
}

impl Panel {
    fn new(assets: &Assets) -> Result<Self, std::string::String> {
        Ok(Self {
            _waits: gu::Waits,
            kept: None,
            sheet: sheet_bands(&assets.sheet)?,
            faces: [
                glyph_bands(&assets.menu_font)?,
                glyph_bands(&assets.default_font)?,
            ],
            laid: Laid::new(assets, VIEWPORT),
        })
    }

    /// Lets the panel go once the field has, or has another's. Call outside the frame.
    // Out of the race's own function, whose jumps reach only so far.
    #[inline(never)]
    pub fn tidy(kept: &mut Option<Box<Self>>, field: &Field) {
        let shown = |panel: &Self| field.panel.as_deref().is_some_and(|a| panel.laid.is_of(a));
        if kept.as_deref().is_some_and(|panel| !shown(panel)) {
            *kept = None;
        }
    }

    /// Draws this picture's panel, making its textures for the first one. Call inside the
    /// frame, over the HUD.
    // As above.
    #[inline(never)]
    pub fn draw(kept: &mut Option<Box<Self>>, field: &Field) {
        let Some(assets) = field.panel.as_deref() else {
            return;
        };
        let Some(shown) = field.panel_shown() else {
            return;
        };
        if kept.is_none() {
            *kept = Self::new(assets).ok().map(Box::new);
        }
        let Some(panel) = kept else { return };
        let edge = shown.right.clamp(0.0, GRID.0) as i32;
        panel.list(0, shown.alpha);
        // The name and the paragraph stop at the wipe.
        // SAFETY: state calls inside the frame.
        unsafe { sys::sceGuScissor(0, 0, edge, gu::HEIGHT as i32) };
        panel.list(1, shown.alpha);
        panel.list(2, shown.alpha);
        // SAFETY: as above.
        unsafe { sys::sceGuScissor(0, 0, gu::WIDTH as i32, gu::HEIGHT as i32) };
    }

    /// Draws one of the three lists of [`Self::kept`].
    fn list(&mut self, at: usize, alpha: f32) {
        let [menu, body] = &self.faces;
        let pages = |at: usize| -> [&[Band]; 4] {
            let face = if at == 2 { body } else { menu };
            [&self.sheet, face, &[], &[]]
        };
        let screens: [&Screen; 3] = [&self.laid.bottom, &self.laid.top, &self.laid.body];
        if alpha < 1.0 {
            pages::submit_faded(screens[at], alpha, GRID, pages(at));
            return;
        }
        let kept = self.kept.get_or_insert_with(|| {
            core::array::from_fn(|at| Kept::new(screens[at], GRID, pages(at)))
        });
        kept[at].submit(pages(at));
    }
}

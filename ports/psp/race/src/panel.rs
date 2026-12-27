//! The track panel over the flight, drawn by the menu's own painter in the panel's two faces.
//! The layout, the wipe and the fade are `n3ds_drive`'s and the desktop's.
//!
//! A copy per console: the draw calls are the PSP's GE (sceGu), which neither the other console nor wgpu
//! has. What is drawn and when is shared code (`docs/architecture/console-targets.md`,
//! "Draw code per console").

use alloc::boxed::Box;
use alloc::vec::Vec;

use n3ds_drive::field::Field;
use n3ds_drive::ui::Screen;
use oag_raceplay::track_panel::Assets;
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};
use psp::sys;

use crate::gu;
use crate::pages::{self, Band, glyph_bands, sheet_bands};

/// The grid the panel is authored on, which is the screen.
const GRID: (f32, f32) = (480.0, 272.0);
/// Pictures a list may still be in flight after the race let the panel go.
const IN_FLIGHT: u8 = 2;

pub struct Panel {
    sheet: Vec<Band>,
    /// The `Menu` face of the name, then the `Default` face of the paragraph.
    faces: [Vec<Band>; 2],
    screen: Screen,
    idle: u8,
}

impl Panel {
    fn new(assets: &Assets) -> Result<Self, std::string::String> {
        Ok(Self {
            sheet: sheet_bands(&assets.sheet)?,
            faces: [
                glyph_bands(&assets.menu_font)?,
                glyph_bands(&assets.default_font)?,
            ],
            screen: Screen::default(),
            idle: 0,
        })
    }

    /// Draws this picture's panel, making its textures for the first one and letting them go
    /// after the field's. Call inside the frame, over the HUD.
    pub fn draw(kept: &mut Option<Box<Self>>, field: &Field) {
        let Some(assets) = field.panel.as_deref() else {
            if let Some(panel) = kept {
                panel.idle += 1;
                if panel.idle > IN_FLIGHT {
                    *kept = None;
                }
            }
            return;
        };
        let viewport = (0.0, 0.0, GRID.0, GRID.1);
        let Some(lists) = field.panel_lists(viewport) else {
            return;
        };
        if kept.is_none() {
            *kept = Self::new(assets).ok().map(Box::new);
        }
        let Some(panel) = kept else { return };
        panel.idle = 0;
        let edge = lists.right.clamp(0.0, GRID.0) as i32;
        panel.list(&lists.bottom, &assets.menu_font, 0);
        // The name and the paragraph stop at the wipe.
        // SAFETY: state calls inside the frame.
        unsafe { sys::sceGuScissor(0, 0, edge, gu::HEIGHT as i32) };
        panel.list(&lists.top, &assets.menu_font, 0);
        panel.list(&lists.body, &assets.default_font, 1);
        // SAFETY: as above.
        unsafe { sys::sceGuScissor(0, 0, gu::WIDTH as i32, gu::HEIGHT as i32) };
    }

    fn list(&mut self, list: &[Draw], atlas: &Atlas, face: usize) {
        let none = Substitution::none();
        let faces = Faces {
            atlas,
            face_atlas: None,
            face_role: None,
            buttons_atlas: None,
            buttons_role: "",
            substitution: &none,
            hud: HudStretch::default(),
        };
        self.screen.clear();
        self.screen.set(list, &faces, 0);
        pages::submit(
            &self.screen,
            GRID,
            [&self.sheet, &self.faces[face], &[], &[]],
        );
    }
}

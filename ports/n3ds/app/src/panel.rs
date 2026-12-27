//! The track panel over the flight, drawn by the menu's own painter in the panel's two faces.
//! The layout, the wipe and the fade are `n3ds_drive`'s and the desktop's.
//!
//! A copy per console: the draw calls are citro3d, which neither the other console nor wgpu
//! has. What is drawn and when is shared code (`docs/architecture/console-targets.md`,
//! "Draw code per console").

use n3ds_drive::field::Field;
use oag_raceplay::track_panel::Assets;
use oag_ui::font::Atlas;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};

use crate::gpu;
use crate::menu_gpu::Pages;

/// The top screen.
const SCREEN: (f32, f32, f32, f32) = (0.0, 0.0, 400.0, 240.0);
/// The grid the panel is authored on.
const GRID: (f32, f32) = (480.0, 272.0);
/// Buffers of one list: one is written while the GPU may still read the other. The textures
/// stay as many pictures after the race let the panel go.
const FRAMES: usize = 2;

pub(crate) struct Panel {
    /// The bars and the name, in the `Menu` face: the upper list's slots, then the lower's.
    name: Pages,
    /// The paragraph, in the `Default` face.
    body: Pages,
    next: usize,
    /// The screen pixel the wipe has reached, while this frame's panel is up.
    edge: Option<f32>,
    idle: u8,
}

impl Panel {
    fn new(assets: &Assets) -> Option<Self> {
        let of = |font: &Atlas, slots| Pages::of(&assets.sheet, [Some(font), None, None], slots);
        Some(Self {
            name: of(&assets.menu_font, FRAMES * 2)?,
            body: of(&assets.default_font, FRAMES)?,
            next: 0,
            edge: None,
            idle: 0,
        })
    }

    /// Lays this frame's panel out, making its textures for the first one and letting them go
    /// with the field's. Call once a frame, before drawing either eye.
    pub(crate) fn lay(kept: &mut Option<Box<Self>>, field: &Field) {
        let Some(assets) = field.panel.as_deref() else {
            if let Some(panel) = kept {
                panel.edge = None;
                panel.idle += 1;
                if usize::from(panel.idle) > FRAMES {
                    *kept = None;
                }
            }
            return;
        };
        if let Some(panel) = kept {
            panel.edge = None;
        }
        let Some(lists) = field.panel_lists(SCREEN) else {
            return;
        };
        if kept.is_none() {
            *kept = Self::new(assets).map(Box::new);
        }
        let Some(panel) = kept else { return };
        let none = Substitution::none();
        let faces = |atlas| Faces {
            atlas,
            face_atlas: None,
            face_role: None,
            buttons_atlas: None,
            buttons_role: "",
            substitution: &none,
            hud: HudStretch::default(),
        };
        panel.idle = 0;
        panel.next = (panel.next + 1) % FRAMES;
        let at = panel.next;
        panel
            .name
            .lay_slot(at * 2, GRID, &lists.top, &faces(&assets.menu_font));
        panel
            .name
            .lay_slot(at * 2 + 1, GRID, &lists.bottom, &faces(&assets.menu_font));
        panel
            .body
            .lay_slot(at, GRID, &lists.body, &faces(&assets.default_font));
        let scale = (SCREEN.2 / GRID.0).min(SCREEN.3 / GRID.1);
        panel.edge = Some((SCREEN.2 - GRID.0 * scale) / 2.0 + lists.right * scale);
    }

    /// Over everything an eye has drawn. The name and the paragraph stop at the wipe.
    pub(crate) fn draw(&mut self, screen: &mut gpu::Gpu) {
        let Some(edge) = self.edge else { return };
        let at = self.next;
        self.name.draw_slot(at * 2 + 1, screen);
        screen.clip_right(Some(edge));
        self.name.draw_slot(at * 2, screen);
        self.body.draw_slot(at, screen);
        screen.clip_right(None);
    }
}

//! The track panel over the flight, drawn by the menu's own painter in the panel's two faces.
//! The layout, the wipe and the fade are `n3ds_drive`'s and the desktop's.
//!
//! A copy per console: the draw calls are citro3d, which neither the other console nor wgpu
//! has. What is drawn and when is shared code (`docs/architecture/console-targets.md`,
//! "Draw code per console").

use n3ds_drive::field::Field;
use n3ds_drive::panel::Laid;
use oag_raceplay::track_panel::Assets;
use oag_ui::font::Atlas;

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
    laid: Laid,
    /// The alpha each frame's buffers hold the panel at.
    held: [Option<f32>; FRAMES],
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
            laid: Laid::new(assets, SCREEN),
            held: [None; FRAMES],
            next: 0,
            edge: None,
            idle: 0,
        })
    }

    /// Fills this frame's buffers where the panel has faded since, making its textures for the
    /// first one and letting them go with the field's. Call once a frame, before drawing either eye.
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
        let Some(shown) = field.panel_shown() else {
            return;
        };
        if kept.is_none() {
            *kept = Self::new(assets).map(Box::new);
        }
        let Some(panel) = kept else { return };
        panel.idle = 0;
        if !panel.laid.is_of(assets) {
            panel.laid = Laid::new(assets, SCREEN);
            panel.held = [None; FRAMES];
        }
        panel.next = (panel.next + 1) % FRAMES;
        let (at, alpha) = (panel.next, shown.alpha);
        if panel.held[at].replace(alpha) != Some(alpha) {
            let Laid {
                top, bottom, body, ..
            } = &panel.laid;
            panel.name.lay_screen(at * 2, GRID, top, alpha);
            panel.name.lay_screen(at * 2 + 1, GRID, bottom, alpha);
            panel.body.lay_screen(at, GRID, body, alpha);
        }
        let scale = (SCREEN.2 / GRID.0).min(SCREEN.3 / GRID.1);
        panel.edge = Some((SCREEN.2 - GRID.0 * scale) / 2.0 + shown.right * scale);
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

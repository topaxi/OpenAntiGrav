//! Pure's storage warning on the desktop: [`crate::storage_warning`] and the save icon.

use super::*;
use crate::storage_warning::{self, ICON};

impl Frontend {
    /// The storage warning, at the disc's own geometry.
    pub(super) fn draw_storage_warning(&self, out: &mut Vec<Draw>) {
        self.draw_storage_warning_icon(out);
        storage_warning::draw(&self.screens.globals, &self.strings, self.space.size.0, out);
    }

    /// The save icon where the original's notice has it, pulsing; nothing where the sheet holds
    /// no icon.
    fn draw_storage_warning_icon(&self, out: &mut Vec<Draw>) {
        let Some((_, placed)) = self
            .placements
            .iter()
            .find(|(src, _)| src == crate::save_notice::SHEET_ICON)
        else {
            return;
        };
        let (width, height) = (placed.width as f32, placed.height as f32);
        let ticks = (self.on_screen_for * 60.0) as u32;
        out.push(crate::save_notice::draw_icon(
            ICON,
            placed.sheet_rect([0.0, 0.0, width, height]),
            storage_warning::icon_alpha(ticks),
        ));
    }
}

//! The save notice on the desktop: [`crate::storage_warning`] and the save icon.

use super::*;
use crate::storage_warning;

impl Frontend {
    /// The notice, where its layout has each part.
    pub(super) fn draw_storage_warning(&self, out: &mut Vec<Draw>) {
        let Some(notice) = self.open_notice() else {
            return;
        };
        storage_warning::draw(
            &self.screens.globals,
            &self.strings,
            self.space.size,
            &notice.what.layout,
            notice.choice.selected(),
            notice.icon,
            out,
        );
        if notice.icon {
            self.draw_storage_warning_icon(notice.what.layout.icon, out);
        }
    }

    /// The save icon in `rect`, pulsing; nothing where the sheet holds no icon.
    fn draw_storage_warning_icon(&self, rect: [f32; 4], out: &mut Vec<Draw>) {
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
            storage_warning::scaled(rect, self.space.size),
            placed.sheet_rect([0.0, 0.0, width, height]),
            storage_warning::icon_alpha(ticks),
        ));
    }
}

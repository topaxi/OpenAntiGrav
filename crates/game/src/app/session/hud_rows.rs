//! HUD WIDTH and HUD HEIGHT in a running session: what an untouched row shows follows the
//! window's shape ([`crate::settings::hud_rows`]).

use oag_display::space::Space;
use oag_hud::anchor;
use oag_ui::menu::Value;

use super::Session;
use crate::settings::hud_rows;

impl Session {
    /// The grid's shape and the window it is drawn in, for the source in use. `None` before
    /// any source is open.
    fn hud_shape(&self) -> Option<(Space, (f32, f32))> {
        let platform = self
            .shell
            .as_ref()
            .map(|shell| shell.platform)
            .or(self.race_platform)?;
        let rect = self.scene_rect(self.gpu.output.size());
        Some((Space::of(platform), (rect.2, rect.3)))
    }

    /// Takes a HUD WIDTH or HUD HEIGHT row stepped to `percent`.
    pub(super) fn set_hud_row(&mut self, setting: &str, percent: u8) {
        if let Some((space, target)) = self.hud_shape() {
            let span = &mut self.settings.graphics.hud_span;
            hud_rows::set(span, setting, percent, space, target);
        }
    }

    /// Takes off the HUD WIDTH row the values this window's shape does not draw, when a menu
    /// is built.
    pub(super) fn floor_hud_width(&self, model: &mut oag_ui::menu::Menu) {
        if let Some((space, target)) = self.hud_shape() {
            model.floor_choice(hud_rows::WIDTH, anchor::lowest_width(space, target));
        }
    }

    /// What the HUD WIDTH row of an open menu shows, after the menu is built or the window
    /// changes shape.
    pub(crate) fn hud_width_row(&self) -> Option<Value> {
        let (space, target) = self.hud_shape()?;
        let span = self.settings.graphics.hud_span;
        let shown = hud_rows::shown(span, hud_rows::WIDTH, space, target);
        Some(Value::Text(shown.to_string()))
    }

    /// Puts [`Self::hud_width_row`] on the menu that is up.
    pub(crate) fn reseed_hud_width(&mut self) {
        if let Some(value) = self.hud_width_row()
            && let Some(stage) = self.stack.menus_mut()
        {
            stage.menu.seed(hud_rows::WIDTH, &value);
        }
    }
}

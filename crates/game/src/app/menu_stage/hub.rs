//! The OPTIONS page of tiles over a paused race (`oag_ui_screens::options_hub`): whether it is
//! what the menus show, and its draw.

use oag_ui::menu;
use oag_ui_screens::options_hub::HubView;

use super::MenuStage;

impl MenuStage {
    /// Whether the page on screen is drawn as the hub. Settled by [`Self::sync_hub`].
    pub(crate) fn hub_shown(&self) -> bool {
        self.hub_shown
            && self
                .pause_view
                .as_ref()
                .is_some_and(|view| view.hub.is_some())
    }

    /// Asks the hub whether it stands for the page the tree is on.
    pub(crate) fn sync_hub(&mut self) -> bool {
        self.hub_shown = self
            .pause_view
            .as_mut()
            .and_then(|view| view.hub.as_mut())
            .is_some_and(|hub| hub.active(&mut self.menu));
        self.hub_shown
    }

    pub(super) fn hub_draw(&self) -> Option<menu::Layers> {
        if !self.hub_shown() {
            return None;
        }
        let view = self.pause_view.as_ref()?;
        let hub = view.hub.as_ref()?;
        Some(hub.draw(
            &self.menu,
            &HubView {
                sprites: &|src| {
                    view.sprites
                        .iter()
                        .find(|(path, _)| path == src)
                        .map(|(_, placed)| *placed)
                },
                measure: &oag_ui_screens::shell::fonts::text_ink(&self.text_atlas, self.pens),
                pad_cursor: self.pad_cursor,
            },
        ))
    }
}

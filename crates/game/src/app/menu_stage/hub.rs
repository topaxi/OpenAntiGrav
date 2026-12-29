//! The OPTIONS page of tiles over a paused race (`oag_ui_screens::options_hub`): whether it is
//! what the menus show, and the pause pages' draw.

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

    /// The page on screen drawn from the disc's own pause or confirm screen, when it is one.
    pub(crate) fn pause_draw(
        &self,
        bound_keys: &dyn Fn(crate::input::Button) -> Vec<&'static str>,
    ) -> Option<menu::Layers> {
        if let Some(layers) = self.hub_draw(bound_keys) {
            return Some(layers);
        }
        let (view, screen) = (self.pause_view.as_ref()?, self.pause_screen_on_page()?);
        let card = view.card_draws(screen, Some(&self.text_atlas));
        Some(oag_ui_screens::pause::draw_list_for(
            screen,
            view.table,
            &self.menu,
            &self.skin,
            &self.frame,
            &|src| {
                view.sprites
                    .iter()
                    .find(|(path, _)| path == src)
                    .map(|(_, placed)| *placed)
            },
            oag_ui_screens::pause::TileView {
                pad_cursor: self.pad_cursor,
                card: &card,
            },
        ))
    }

    fn hub_draw(
        &self,
        bound_keys: &dyn Fn(crate::input::Button) -> Vec<&'static str>,
    ) -> Option<menu::Layers> {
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
                bound: bound_keys,
            },
        ))
    }
}

//! The OPTIONS page of tiles (`oag_ui_screens::options_hub`) as the session drives it: its
//! presses and pointer, and the song its AUDIO page names and skips.

use oag_gameplay::input::Button;
use oag_input::Controls;
use oag_ui::menu::MenuEvent;
use oag_ui::pointer::Pointer;

use super::Session;
use crate::app::menu_stage::MenuStage;

/// One tick of presses, on a page [`MenuStage::sync_hub`] said is the hub.
pub(super) fn update(
    stage: &mut MenuStage,
    controls: &mut Controls,
    back: Button,
) -> Vec<MenuEvent> {
    match stage.pause_view.as_mut().and_then(|view| view.hub.as_mut()) {
        Some(hub) => hub.update(&mut stage.menu, controls.buttons_mut(), back),
        None => Vec::new(),
    }
}

/// The pointer on the same page.
pub(super) fn pointer(stage: &mut MenuStage, pointer: &Pointer) -> Vec<MenuEvent> {
    match stage.pause_view.as_mut().and_then(|view| view.hub.as_mut()) {
        Some(hub) => hub.pointer(&mut stage.menu, pointer),
        None => Vec::new(),
    }
}

impl Session {
    /// Names the song playing on the hub's bar.
    pub(super) fn follow_hub_song(&mut self) {
        if !self.stack.menus().is_some_and(MenuStage::hub_shown) {
            return;
        }
        let song = self
            .audio
            .race_playlist(&self.music_discs)
            .and_then(|list| list.titles.get(list.playing).cloned());
        if let Some(hub) = self
            .stack
            .menus_mut()
            .and_then(|stage| stage.pause_view.as_mut())
            .and_then(|view| view.hub.as_mut())
        {
            hub.set_song(song);
        }
    }

    /// SKIP TRACK: the next song of the race playlist, as the pad's music control does.
    pub(super) fn skip_hub_song(&mut self) {
        self.audio.next_race_song();
    }
}

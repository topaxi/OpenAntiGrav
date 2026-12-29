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
        // Between songs there is none, and the bar keeps the last one.
        let Some(song) = self.song_words() else {
            return;
        };
        if let Some(hub) = self
            .stack
            .menus_mut()
            .and_then(|stage| stage.pause_view.as_mut())
            .and_then(|view| view.hub.as_mut())
        {
            hub.set_song(Some(song));
        }
    }

    /// The song playing, worded as the title's race screen words it.
    fn song_words(&self) -> Option<String> {
        let shell = self.shell.as_ref()?;
        let authored = shell.title.music?.now_playing?;
        oag_raceplay::now_playing::song_text(
            &shell.strings,
            authored.title_key,
            shell.title.name,
            authored.separator,
            &self.audio.listed_race_song(&self.music_discs)?,
        )
        .map(|text| text.to_uppercase())
    }

    /// SKIP TRACK: the next song of the race playlist, as the pad's music control does.
    pub(super) fn skip_hub_song(&mut self) {
        if self.audio.next_race_song() {
            return;
        }
        // A parked race has no song playing: the next of its playlist starts on return.
        if let Some(list) = self.audio.race_playlist(&self.music_discs) {
            self.audio
                .pick_race_song((list.playing + 1) % list.titles.len());
        }
    }
}

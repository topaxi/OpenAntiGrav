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
pub(super) fn pointer(
    stage: &mut MenuStage,
    pointer: &Pointer,
    awaiting_binding: &mut Option<Button>,
    controls: &mut Controls,
) -> Vec<MenuEvent> {
    let Some(hub) = stage.pause_view.as_mut().and_then(|view| view.hub.as_mut()) else {
        return Vec::new();
    };
    let events = hub.pointer(&mut stage.menu, pointer);
    // A clicked binding row waits for its key, as the list's does.
    if let Some(button) = hub.take_binding() {
        *awaiting_binding = Some(button);
        controls.release_all();
    }
    events
}

impl Session {
    /// Names the race's song on the hub's bar. Read when the bar has none yet and after a
    /// change in the menus (`changed`): naming walks the whole playlist.
    pub(super) fn follow_hub_song(&mut self, changed: bool) {
        if !self.stack.menus().is_some_and(|stage| {
            stage.hub_shown()
                && (changed
                    || stage
                        .pause_view
                        .as_ref()
                        .and_then(|view| view.hub.as_ref())
                        .is_some_and(|hub| hub.song().is_none()))
        }) {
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
        // A parked race has no song playing: the one picked starts on return.
        self.audio.skip_parked_race_song(&self.music_discs);
    }
}

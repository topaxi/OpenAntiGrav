//! The CONTROLS page's 3D BUTTON row: reading the key, pad button or combination that switches 3D,
//! and switching it (`docs/architecture/menus.md`, "3D BUTTON").
//!
//! It works anywhere, in a race as in the menus, and flips `[stereo] mode` alone: the output,
//! depth and eye order stay what the 3D page says.

use log::error;
use oag_input::Controls;
use oag_input::shortcut::Shortcut;
use oag_ui::menu::Value;
use oag_ui::pointer::Pointer;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, NamedKey};

use crate::app::session::Session;

const SETTING: &str = "stereo.button";

/// Whether the row is waiting for its buttons, which the menus sit still for. A click or a tap
/// gives up and leaves the row as it was: a phone with no pad has nothing else to press.
pub(super) fn holds_the_menu(controls: &mut Controls, pointer: &Pointer) -> bool {
    if pointer.clicked {
        controls.shortcut_mut().stop_reading();
    }
    controls.shortcut().is_reading()
}

impl Session {
    /// The row was confirmed. Every key is let go first, as `Session::maybe_begin_binding`
    /// does and for its reason: the key-ups that follow go to the reading.
    pub(crate) fn read_stereo_button(&mut self) {
        self.controls.release_all();
        self.controls.shortcut_mut().begin_reading();
    }

    /// One keyboard event, ahead of everything else that reads one. Returns whether the
    /// reading took it.
    pub(crate) fn stereo_button_key(&mut self, event: &KeyEvent, synthetic: bool) -> bool {
        if synthetic {
            return false;
        }
        let reading = self.controls.shortcut().is_reading();
        let down = event.state == ElementState::Pressed;
        let leaves = matches!(
            event.logical_key,
            Key::Named(NamedKey::Escape | NamedKey::BrowserBack)
        );
        if reading && leaves {
            if down && !event.repeat {
                self.bind_stereo_button(Shortcut::default());
            }
            return true;
        }
        if !event.repeat {
            self.controls
                .shortcut_mut()
                .key(event.physical_key, &event.logical_key, down);
        }
        reading
    }

    /// Once a tick: takes a finished reading, and switches 3D when the button was pressed.
    pub(crate) fn step_stereo_button(&mut self) {
        if let Some(read) = self.controls.shortcut_mut().take_read() {
            self.finish_stereo_button(read);
            return;
        }
        // A letter typed into a name is not a press.
        if !self.controls.shortcut_mut().take_fired() || self.typing_is_open() {
            return;
        }
        let mode = if self.settings.stereo.mode {
            "off"
        } else {
            "on"
        };
        let mode = Value::Text(mode.to_string());
        self.apply_setting("stereo.mode", &mode);
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.seed("stereo.mode", &mode);
        }
    }

    /// Back alone unbinds. Any other lone button the game uses is not taken, since 3D would
    /// switch with every press of it in a race; the row keeps waiting.
    fn finish_stereo_button(&mut self, read: Shortcut) {
        if let Some(only) = read.is_only()
            && self.controls.plays(only)
        {
            if self.controls.button_of(only) == Some(self.roles().back) {
                self.bind_stereo_button(Shortcut::default());
            } else {
                self.controls.shortcut_mut().begin_reading();
            }
            return;
        }
        self.bind_stereo_button(read);
    }

    fn bind_stereo_button(&mut self, shortcut: Shortcut) {
        self.settings.stereo.button = shortcut.store();
        if let Some(stage) = self.stack.menus_mut() {
            let shown = Value::Text(shortcut.label().unwrap_or_default());
            stage.menu.seed(SETTING, &shown);
        }
        let reader = self.controls.shortcut_mut();
        reader.stop_reading();
        reader.set(shortcut);
        if let Err(e) = self.save_settings() {
            error!("could not save settings: {e:#}");
        }
    }

    /// The line drawn over the page while the row waits.
    pub(super) fn stereo_button_prompt(&self) -> Option<String> {
        const ENGLISH: &str = "HOLD THE BUTTONS YOU WANT, THEN LET GO - BACK FOR NONE";
        self.controls.shortcut().is_reading().then(|| {
            self.shell
                .as_ref()
                .and_then(|shell| shell.strings.get("OAG_STEREO_BUTTON_PROMPT"))
                .unwrap_or(ENGLISH)
                .to_string()
        })
    }
}

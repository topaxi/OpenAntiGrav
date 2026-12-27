//! What a modal prompt over the menus is **for**, and the two lines that keep
//! that out of [`crate::app::menu_stage`].
//!
//! [`oag_ui_screens::prompt`] is the model: a grid of keys, a buffer, a yes/no, and
//! no idea what any of it will be used for. This is the other half - which
//! pilot is being renamed, which file is about to be deleted - and it lives on
//! the binary side because only the composition root knows.
//!
//! **The purpose travels with the prompt, not beside it.** A `Purpose` on
//! [`crate::app::session::Session`] and a model on the stage would be two things to
//! keep in step, and the failure mode is the worst one this feature has: a
//! keyboard accepted against the purpose left over from the last time it was
//! opened, renaming a pilot the player is no longer looking at.

use crate::input::Input;
use oag_ui::frontend::Draw;
use oag_ui::menu::Skin;
use oag_ui_screens::licences::Reader;
use oag_ui_screens::prompt::{Confirm, Edit, Keyboard, Outcome};
use oag_ui_screens::tag_entry::TagEntry;

/// What to do with a prompt the player accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Move `from`'s file to whatever the keyboard ends up holding.
    RenamePilot {
        /// The name the keyboard opened on.
        from: String,
    },
    /// Delete `name`'s file - which **restores** the built-in when `name` is
    /// one of the four the binary ships. See `oag_raceplay::pilots::delete_pilot`.
    DeletePilot {
        /// Whose file.
        name: String,
    },
    /// The campaign editor's campaign name (`session::campaign_editor`).
    CampaignName,
    /// The campaign editor's seed (`session::campaign_editor`).
    CampaignSeed,
    /// The player's name, shared by every title (`session::player_name`).
    PlayerName,
    /// The player's tag, on the titles that use one.
    PlayerTag,
    /// Ask the LAN host list's browser to look at the address typed
    /// (`session::lan`).
    LanAddress,
    /// Whether to take the mods a LAN host races (`session::lan`).
    LanMods,
    /// One answer of the online connect step (`session::online`).
    Online(OnlineField),
    /// Take the seat of an online race back (`session::online_rejoin`).
    RejoinRace,
    /// Whether to host after being told the others learn this machine's address
    /// (`session::online`).
    HostNotice,
    /// Whether to remove a player from the online room (`session::online`).
    KickPlayer {
        /// Whom.
        name: String,
    },
    /// Reading a licence text (`session::licences`): nothing to act on when it closes.
    LicenceText,
    /// Whether to save again what was not saved (`session::save_notice`).
    SaveFailed(oag_ui::save_notice::Source),
}

/// Which text the online connect step is asking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnlineField {
    /// `host:port`.
    Address,
    /// The certificate's 64 hex digits.
    Hash,
    /// The name to go by.
    Name,
}

/// Which text-entry or confirm model is on screen.
///
/// **Two typing shapes, not one** - see `docs/formats/fexml.md`'s `TagInput`
/// section. [`Keyboard`] is this project's own grid, used for a title whose
/// disc authors no `<TagInput>`, or whose authored alphabet cannot spell the
/// text being edited. [`TagEntry`] plays Pulse's own widget - the row of
/// cells the alphabet scrolls through - when the data says it can: see
/// `session::pilot_editor::Session::tag_entry_for_rename`'s own gate.
#[derive(Debug, Clone)]
pub(crate) enum Model {
    /// Typing something, this project's own grid.
    Keyboard(Keyboard),
    /// Typing something, Pulse's own cell row. Boxed: `TagEntry` carries
    /// its own `Geometry` (several `Vec`s), 576 bytes against `Keyboard`'s
    /// 160 - `clippy::large_enum_variant`.
    TagEntry(Box<TagEntry>),
    /// Answering something.
    Confirm(Confirm),
    /// Reading a scrolling text. Boxed for the same reason [`Self::TagEntry`] is.
    Reader(Box<Reader>),
}

/// A prompt on screen, and what accepting it means.
#[derive(Debug, Clone)]
pub(crate) struct Prompt {
    /// What accepting this does.
    pub(crate) purpose: Purpose,
    /// The model taking the input.
    pub(crate) model: Model,
    /// Whether the hint line names keyboard keys rather than pad buttons.
    by_keys: bool,
}

impl Prompt {
    /// Whether this is a question online play asked.
    pub(crate) fn is_online(&self) -> bool {
        matches!(
            self.purpose,
            Purpose::Online(_)
                | Purpose::RejoinRace
                | Purpose::HostNotice
                | Purpose::KickPlayer { .. }
        )
    }

    /// A keyboard prompt: this project's own grid.
    pub(crate) fn typing(purpose: Purpose, keyboard: Keyboard) -> Self {
        Self {
            purpose,
            by_keys: false,
            model: Model::Keyboard(keyboard),
        }
    }

    /// A `TagEntry` prompt: Pulse's own cell row. See [`Model`]'s own doc.
    pub(crate) fn tagging(purpose: Purpose, tag_entry: TagEntry) -> Self {
        Self {
            purpose,
            by_keys: false,
            model: Model::TagEntry(Box::new(tag_entry)),
        }
    }

    /// A scrolling text that only closes.
    pub(crate) fn reading(purpose: Purpose, reader: Reader) -> Self {
        Self {
            purpose,
            by_keys: false,
            model: Model::Reader(Box::new(reader)),
        }
    }

    /// Whether the hint line names keyboard keys.
    pub(crate) fn hints_name_keys(&self) -> bool {
        self.by_keys
    }

    /// Words the hint line under a typing model again, `by_keys` saying which device it names.
    pub(crate) fn set_hint(&mut self, hint: String, by_keys: bool) {
        match &mut self.model {
            Model::Keyboard(keyboard) => keyboard.set_hint(hint),
            Model::TagEntry(tag_entry) => tag_entry.set_hint(hint),
            Model::Confirm(_) | Model::Reader(_) => return,
        }
        self.by_keys = by_keys;
    }

    /// Whether this is a `TagEntry` row, which words its hint line differently.
    pub(crate) fn is_tag_entry(&self) -> bool {
        matches!(self.model, Model::TagEntry(_))
    }

    /// Whether this is drawn instead of the page rather than over it: the page's glow would
    /// show through a backing drawn after it.
    pub(crate) fn covers_screen(&self) -> bool {
        matches!(self.model, Model::Reader(_))
    }

    /// The heading of the text being read and the first line of it on screen.
    pub(crate) fn reading_at(&self) -> Option<(&str, usize)> {
        match &self.model {
            Model::Reader(reader) => Some((reader.title(), reader.top())),
            _ => None,
        }
    }

    /// Lets a flicked text coast on for `dt` seconds.
    pub(crate) fn tick(&mut self, dt: f32) {
        if let Model::Reader(reader) = &mut self.model {
            reader.tick(dt);
        }
    }

    /// A yes/no prompt.
    pub(crate) fn asking(purpose: Purpose, confirm: Confirm) -> Self {
        Self {
            purpose,
            by_keys: false,
            model: Model::Confirm(confirm),
        }
    }

    /// The hints of the line under the keys: the entries that name a button are click targets,
    /// laid over the wrapped line as the renderer breaks it. None for a yes/no, which has none.
    pub(crate) fn hints(
        &self,
        skin: &Skin,
        atlas: &oag_ui::font::Atlas,
        back: crate::input::Button,
    ) -> Vec<oag_ui::hints::Hint> {
        use oag_ui_screens::prompt::hints as words;
        let (line, at, presses) = match &self.model {
            Model::Keyboard(keyboard) => (
                keyboard.hint(),
                Keyboard::hint_place(skin),
                if self.by_keys {
                    words::keyboard_keys_hint_presses().to_vec()
                } else {
                    words::keyboard_hint_presses(back).to_vec()
                },
            ),
            Model::TagEntry(entry) => (
                entry.hint(),
                entry.hint_place(skin),
                if self.by_keys {
                    words::tag_entry_keys_hint_presses().to_vec()
                } else {
                    words::tag_entry_hint_presses(back).to_vec()
                },
            ),
            Model::Confirm(_) | Model::Reader(_) => return Vec::new(),
        };
        let entries = words::legend_entries(line, &presses);
        oag_ui::hints::legend_wrapped(atlas, at, &entries, skin.pens())
    }

    /// Whether a desk key may type `c` into this prompt: the grid's own alphabet, so the two
    /// input paths cannot build different text.
    pub(crate) fn accepts(&self, c: char) -> bool {
        match &self.model {
            Model::Keyboard(keyboard) => keyboard.accepts(c),
            Model::TagEntry(_) => match self.purpose {
                Purpose::PlayerName => oag_ui_screens::player::allowed(c),
                Purpose::PlayerTag => oag_ui_screens::player::allowed_in_tag(c),
                _ => oag_ui_screens::prompt::accepts(c),
            },
            Model::Confirm(_) | Model::Reader(_) => oag_ui_screens::prompt::accepts(c),
        }
    }

    /// Whether this is a typing model (either shape), as opposed to
    /// [`Confirm`] - which has no buffer for a desk key or a live note to
    /// reach.
    pub(crate) fn is_typing(&self) -> bool {
        matches!(self.model, Model::Keyboard(_) | Model::TagEntry(_))
    }

    /// The way out a typing model draws for a finger, saying `word`; empty takes it away.
    pub(crate) fn set_back_word(&mut self, word: &str) {
        match &mut self.model {
            Model::Keyboard(keyboard) => keyboard.set_back_word(word),
            Model::TagEntry(tag_entry) => tag_entry.set_back_word(word),
            Model::Confirm(_) | Model::Reader(_) => {}
        }
    }

    /// Sets, or clears, the live remark drawn under whichever typing model
    /// this is. A no-op on [`Confirm`].
    pub(crate) fn set_note(&mut self, note: Option<String>) {
        match &mut self.model {
            Model::Keyboard(keyboard) => keyboard.set_note(note),
            Model::TagEntry(tag_entry) => tag_entry.set_note(note),
            Model::Confirm(_) | Model::Reader(_) => {}
        }
    }

    /// Applies one desk-keyboard edit to whichever typing model this is, and
    /// says whether there was one to apply it to.
    pub(crate) fn edit(&mut self, edit: Edit) -> bool {
        match &mut self.model {
            Model::Keyboard(keyboard) => {
                keyboard.edit(edit);
                true
            }
            Model::TagEntry(tag_entry) => {
                tag_entry.edit(edit);
                true
            }
            Model::Confirm(_) | Model::Reader(_) => false,
        }
    }

    /// What the buffer currently holds, for whichever typing model this is -
    /// `None` for [`Confirm`], which has none.
    pub(crate) fn typed_text(&self) -> Option<String> {
        match &self.model {
            Model::Keyboard(keyboard) => Some(keyboard.text().to_string()),
            Model::TagEntry(tag_entry) => Some(tag_entry.text()),
            Model::Confirm(_) | Model::Reader(_) => None,
        }
    }

    /// The buttons this prompt cancels on, see [`oag_ui::roles::Roles`].
    pub(crate) fn set_roles(&mut self, roles: oag_ui::roles::Roles) {
        match &mut self.model {
            Model::Keyboard(keyboard) => keyboard.set_roles(roles),
            Model::TagEntry(tag_entry) => tag_entry.set_roles(roles),
            Model::Confirm(confirm) => confirm.set_roles(roles),
            Model::Reader(reader) => reader.set_roles(roles),
        }
    }

    /// Consumes a tick of input. See [`Keyboard::update`] on why these are
    /// edges.
    pub(crate) fn update(&mut self, input: &mut Input) -> Outcome {
        match &mut self.model {
            Model::Keyboard(keyboard) => keyboard.update(input),
            Model::TagEntry(tag_entry) => tag_entry.update(input),
            Model::Confirm(confirm) => confirm.update(input),
            Model::Reader(reader) => reader.update(input),
        }
    }

    /// Consumes a tick of pointer input. [`Keyboard`] and [`Confirm`] take
    /// the skin because their targets are wherever [`Self::draw`] just put
    /// them; [`TagEntry`] does not, because it draws at the disc's own
    /// authored positions rather than a skin-relative panel.
    pub(crate) fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer, skin: &Skin) -> Outcome {
        match &mut self.model {
            Model::Keyboard(keyboard) => keyboard.pointer(pointer, skin),
            Model::TagEntry(tag_entry) => tag_entry.pointer(pointer, skin),
            Model::Confirm(confirm) => confirm.pointer(pointer, skin),
            Model::Reader(reader) => reader.pointer(pointer),
        }
    }

    /// The navigation sounds the model called for since the last call, oldest
    /// first. Drained by `Session::tick_prompt` before an accept or a cancel
    /// drops the prompt, or the answer's own cue would go with it.
    #[must_use]
    pub(crate) fn take_nav(&mut self) -> Vec<oag_ui::menu::nav::Nav> {
        match &mut self.model {
            Model::Keyboard(keyboard) => keyboard.take_nav(),
            Model::TagEntry(tag_entry) => tag_entry.take_nav(),
            Model::Confirm(confirm) => confirm.take_nav(),
            Model::Reader(reader) => reader.take_nav(),
        }
    }

    /// What this looks like, over whatever the menus already drew.
    pub(crate) fn draw(&self, skin: &Skin) -> Vec<Draw> {
        match &self.model {
            Model::Keyboard(keyboard) => keyboard.draw(skin),
            Model::TagEntry(tag_entry) => tag_entry.draw(skin),
            Model::Confirm(confirm) => confirm.draw(skin),
            Model::Reader(reader) => reader.draw(),
        }
    }
}

/// What a finished prompt asked for: its purpose, and the text it ended on.
///
/// The text is taken here rather than read off the model later because the
/// model is dropped the moment it finishes - carrying it out is what lets the
/// caller act with `&mut Session` and no borrow of the stage still live.
pub(crate) struct Finished {
    /// What was being done.
    pub(crate) purpose: Purpose,
    /// What the keyboard held, or empty for a confirm.
    pub(crate) text: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Button;
    use oag_ui::hints::Press;
    use oag_ui_screens::prompt::Labels;

    /// A keyboard's hint line is a click target for each key it names: type, delete, accept and
    /// the Back button it was handed, and a yes/no has none.
    #[test]
    fn a_keyboard_prompt_offers_its_hint_line_as_clicks() {
        let skin = Skin::new(
            oag_pulse::FRONT_END.menu.unwrap(),
            oag_display::space::Space::PSP,
            22.0,
        );
        let atlas = oag_ui::font::builtin();
        let labels = Labels {
            title: "NAME".into(),
            delete: "DEL".into(),
            accept: "OK".into(),
            hint: oag_ui_screens::prompt::hints::keyboard_hint(None, Button::Triangle),
        };
        let prompt = Prompt::typing(
            Purpose::PlayerName,
            Keyboard::with_keys(labels, "", 8, "ABC"),
        );
        let hints = prompt.hints(&skin, atlas, Button::Triangle);
        let presses: Vec<_> = hints.iter().map(|hint| hint.press).collect();
        for button in [
            Button::Cross,
            Button::Square,
            Button::Start,
            Button::Triangle,
        ] {
            assert!(presses.contains(&Press::Button(button)), "{button:?}");
        }
        assert!(!presses.contains(&Press::Button(Button::Circle)));
        let yes_no = Prompt::asking(
            Purpose::DeletePilot { name: "X".into() },
            Confirm::new(oag_ui_screens::prompt::ConfirmLabels {
                title: "DELETE".into(),
                message: "SURE?".into(),
                yes: "YES".into(),
                no: "NO".into(),
            }),
        );
        assert!(yes_no.hints(&skin, atlas, Button::Circle).is_empty());
    }
}

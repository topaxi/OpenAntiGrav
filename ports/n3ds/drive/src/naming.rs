//! The player's name and tag on a console: asked once on a first launch a person drives, and
//! edited from the OPTIONS rows, in the prompt the desktop opens (`oag_ui_screens::player`).

use oag_core::buttons::{Button, Input};
use oag_title::Title;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::Skin;
use oag_ui_screens::player::entry::{Entry, Field};
use oag_ui_screens::player::{Player, what_to_ask};
use oag_ui_screens::prompt::Outcome;
use oag_ui_screens::prompt::hints::ButtonNames;
use oag_ui_screens::tag_entry::Rows;

/// The stored name and tag, and the prompt open over the menu for one of them.
#[derive(Debug, Default)]
pub struct Naming {
    player: Player,
    /// The title's own cell rows, where its disc gave them.
    rows: Option<Rows>,
    open: Option<(Field, Entry)>,
    changed: bool,
    asked: bool,
    /// The pad's button names for the prompt's hint; the disc's words without them.
    buttons: Option<ButtonNames>,
    /// The button the hint says leaves; the circle unless the host says otherwise.
    back: Option<Button>,
}

impl Naming {
    #[must_use]
    pub fn new(player: Player, rows: Option<Rows>) -> Self {
        Self {
            player,
            rows,
            ..Self::default()
        }
    }

    /// Words the prompts' hints with the console's own button names.
    #[must_use]
    pub fn with_button_names(mut self, names: ButtonNames) -> Self {
        self.buttons = Some(names);
        self
    }

    /// The pad's own names for the next prompt's hint.
    pub fn set_button_names(&mut self, names: ButtonNames) {
        self.buttons = Some(names);
    }

    /// Words the next prompt's hint with `back` as the button that leaves.
    pub fn set_back(&mut self, back: Button) {
        self.back = Some(back);
    }

    /// The line under the open prompt.
    #[must_use]
    pub fn hint(&self) -> Option<&str> {
        self.open.as_ref().map(|(_, entry)| entry.hint())
    }

    #[must_use]
    pub fn player(&self) -> &Player {
        &self.player
    }

    /// The rows this one was built with, for the next menu of the same disc.
    #[must_use]
    pub fn rows(&self) -> Option<&Rows> {
        self.rows.as_ref()
    }

    /// Whether a prompt is open: it takes every press until it closes.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Asks for what a launch of `title` is missing, once. `interactive` is false for a run
    /// nobody is at.
    pub fn ask(&mut self, title: &Title, strings: &StringTable, interactive: bool) {
        let ask = what_to_ask(&title.profile, &self.player, interactive, self.asked);
        if let Some(field) = Field::of(ask) {
            self.asked = true;
            self.edit(field, title, strings);
        }
    }

    /// Opens the prompt for `field`; nothing on a title that keeps none.
    pub fn edit(&mut self, field: Field, title: &Title, strings: &StringTable) {
        self.open = Entry::open(
            field,
            title,
            self.rows.as_ref(),
            field.stored(&self.player),
            Some(strings),
            self.back.unwrap_or(Button::Circle),
        )
        .map(|mut opened| {
            if let Some(names) = self.buttons {
                opened.entry.name_buttons(names);
            }
            (field, opened.entry)
        });
    }

    /// One frame's presses on the open prompt.
    pub fn update(&mut self, input: &mut Input, title: &Title, strings: &StringTable) {
        let Some((field, entry)) = &mut self.open else {
            return;
        };
        let field = *field;
        match entry.update(input) {
            Outcome::Pending => {}
            Outcome::Cancelled => self.open = None,
            Outcome::Accepted => {
                let text = entry.text();
                self.open = None;
                if field.store(&mut self.player, &text) {
                    self.changed = true;
                    if let Some(next) = field.then(&self.player, &title.profile) {
                        self.edit(next, title, strings);
                    }
                }
            }
        }
    }

    /// The stored name and tag, once after an answer changed them, for the host to write.
    pub fn take_changed(&mut self) -> Option<Player> {
        std::mem::take(&mut self.changed).then(|| self.player.clone())
    }

    /// The open prompt's picture on `skin`, over the page; empty with none open.
    #[must_use]
    pub fn draw(&self, skin: &Skin) -> Vec<Draw> {
        self.open
            .as_ref()
            .map_or_else(Vec::new, |(_, entry)| entry.draw(skin))
    }
}

//! The prompt that asks for a name or a tag: the title's own cell row where its disc gives one,
//! else this project's grid.

use oag_gameplay::input::{Button, Input};
use oag_title::Title;
use oag_title::profile::Profile;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::Skin;
use oag_ui::menu::nav::Nav;
use oag_ui::roles::Roles;

use super::{Ask, NAME_KEYS, Player, TAG_KEYS, allowed, allowed_in_tag};
use crate::prompt::{self, Keyboard, Outcome, hints};
use crate::tag_entry::{self, Rows, TagEntry};

/// Which of the two is being asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Tag,
}

impl Field {
    /// The field a launch asks for first, if any ([`super::what_to_ask`]).
    #[must_use]
    pub fn of(ask: Ask) -> Option<Self> {
        match ask {
            Ask::Nothing => None,
            Ask::Name => Some(Self::Name),
            Ask::Tag => Some(Self::Tag),
        }
    }

    /// How many characters `profile` keeps of it, `None` where the title keeps none.
    #[must_use]
    pub fn length(self, profile: &Profile) -> Option<usize> {
        match self {
            Self::Name => profile.name_length,
            Self::Tag => profile.tag_length,
        }
        .map(|length| usize::from(length.value))
    }

    /// What `player` has stored.
    #[must_use]
    pub fn stored(self, player: &Player) -> &str {
        match self {
            Self::Name => &player.name,
            Self::Tag => &player.tag,
        }
    }

    /// Stores an answer. One with nothing drawable in it changes nothing and returns `false`, so
    /// a prompt accepted without typing never blanks what is stored.
    pub fn store(self, player: &mut Player, text: &str) -> bool {
        match self {
            Self::Name => player.set_name(text),
            Self::Tag => player.set_tag(text),
        }
    }

    /// The prompt that follows this one's accepted answer: the tag after the name, where the
    /// title uses one and none is stored.
    #[must_use]
    pub fn then(self, player: &Player, profile: &Profile) -> Option<Self> {
        (self == Self::Name && profile.asks_for_tag() && player.tag().is_none())
            .then_some(Self::Tag)
    }
}

/// An open name or tag prompt.
#[derive(Debug, Clone)]
pub enum Entry {
    /// The title's own cell row.
    Row(Box<TagEntry>),
    /// This project's grid.
    Grid(Box<Keyboard>),
}

/// What [`Entry::open`] built, and why it is not the title's own row where it is not.
#[derive(Debug)]
pub struct Opened {
    pub entry: Entry,
    pub fallback: Option<&'static str>,
}

impl Entry {
    /// The prompt for `field` on `title`, opened on `initial`; `None` where the title keeps no
    /// such field. `rows` are the title's own where its disc gave them, and `back` the button its front end backs
    /// out on.
    pub fn open(
        field: Field,
        title: &Title,
        rows: Option<&Rows>,
        initial: &str,
        strings: Option<&StringTable>,
        back: Button,
    ) -> Option<Opened> {
        let limit = field.length(&title.profile)?;
        let say = |id: &str, english: &str| {
            strings
                .and_then(|table| table.get(id))
                .unwrap_or(english)
                .to_string()
        };
        let (widget, heading, keys, accepts): (_, _, _, fn(char) -> bool) = match field {
            Field::Name => (
                "Name",
                say("OAG_PLAYER_NAME_TITLE", "ENTER YOUR NAME"),
                NAME_KEYS,
                allowed,
            ),
            Field::Tag => (
                "Tag",
                say("OAG_PLAYER_TAG_TITLE", "ENTER YOUR TAG"),
                TAG_KEYS,
                allowed_in_tag,
            ),
        };
        let accept = say("OAG_KEYBOARD_ACCEPT", "OK");
        let row = rows.ok_or("its rows are not read").and_then(|rows| {
            rows.row(
                widget,
                initial,
                tag_entry::Labels {
                    title: heading.clone(),
                    confirm: accept.clone(),
                    hint: hints::tag_entry_hint(strings, back),
                },
                accepts,
            )
        });
        Some(match row {
            Ok(row) => Opened {
                entry: Self::Row(Box::new(row)),
                fallback: None,
            },
            Err(reason) => Opened {
                entry: Self::Grid(Box::new(Keyboard::with_keys(
                    prompt::Labels {
                        title: heading,
                        delete: say("OAG_KEYBOARD_DELETE", "DEL"),
                        accept,
                        hint: hints::keyboard_hint(strings, back),
                    },
                    initial,
                    limit,
                    keys,
                ))),
                fallback: Some(reason),
            },
        })
    }

    /// Words the line under the prompt with a pad's own button names.
    pub fn name_buttons(&mut self, names: hints::ButtonNames) {
        match self {
            Self::Row(row) => {
                let hint = names.tag_entry_hint(row.hint());
                row.set_hint(hint);
            }
            Self::Grid(grid) => {
                let hint = names.keyboard_hint(grid.hint());
                grid.set_hint(hint);
            }
        }
    }

    /// The line under the prompt.
    #[must_use]
    pub fn hint(&self) -> &str {
        match self {
            Self::Row(row) => row.hint(),
            Self::Grid(grid) => grid.hint(),
        }
    }

    /// The buttons it backs out on.
    pub fn set_roles(&mut self, roles: Roles) {
        match self {
            Self::Row(row) => row.set_roles(roles),
            Self::Grid(grid) => grid.set_roles(roles),
        }
    }

    /// Consumes a tick of input and says what happened.
    pub fn update(&mut self, input: &mut Input) -> Outcome {
        match self {
            Self::Row(row) => row.update(input),
            Self::Grid(grid) => grid.update(input),
        }
    }

    /// The navigation sounds called for since the last call.
    pub fn take_nav(&mut self) -> Vec<Nav> {
        match self {
            Self::Row(row) => row.take_nav(),
            Self::Grid(grid) => grid.take_nav(),
        }
    }

    /// What has been typed.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Row(row) => row.text().to_string(),
            Self::Grid(grid) => grid.text().to_string(),
        }
    }

    /// The prompt's picture on `skin`, over whatever is drawn already.
    #[must_use]
    pub fn draw(&self, skin: &Skin) -> Vec<Draw> {
        match self {
            Self::Row(row) => row.draw(skin),
            Self::Grid(grid) => grid.draw(skin),
        }
    }
}

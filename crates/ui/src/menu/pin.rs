//! A row pinned by another row: greyed, and showing what the race will use instead of the
//! value it stores.
//!
//! The original's RACE page does this to WEAPONS - Time Trial, Speed Lap and
//! Zone grey it to `Off`, Eliminator greys it to `On`, and the player's own
//! pick comes back when a mode that allows one does (`docs/formats/race-setup.md`).
//! `disabled_by` alone would grey the row but keep drawing the stored value,
//! which is a false statement about what the race will do. It does the same to SPEED CLASS
//! in Zone, with a word the list does not hold ([`Shows::Label`]).

use super::{Condition, Entry, Menu, Value};

/// While `when` holds, the row is inert and shows `shows`.
///
/// The row's own stored value is untouched: pinning is a matter of what is
/// shown and whether it can be moved, so leaving the pinned mode restores the
/// player's choice.
#[derive(Debug, Clone, PartialEq)]
pub struct Pin {
    /// When the pin applies.
    pub when: Condition,
    /// What the row shows meanwhile.
    pub shows: Shows,
}

/// What a pinned row draws on its right-hand side.
#[derive(Debug, Clone, PartialEq)]
pub enum Shows {
    /// The option of the row's own list whose **stored** value this is - what
    /// the list calls it, not its label.
    Option(String),
    /// Text the row's list does not hold. Display only: nothing stores or races it.
    Label {
        /// What is drawn.
        text: String,
        /// The id under which the booted title's own table words it, preferred over `text`
        /// where it has one ([`super::Definition::relabel_from_disc`]).
        disc_id: Option<String>,
    },
}

impl Entry {
    /// This row's declared pins, in the order they are tried.
    #[must_use]
    pub fn pins(&self) -> &[Pin] {
        match self {
            Self::Choice { pins, .. } => pins,
            _ => &[],
        }
    }
}

impl Menu {
    /// The first of `entry`'s pins that applies right now, if any.
    #[must_use]
    pub fn pin<'a>(&self, entry: &'a Entry) -> Option<&'a Pin> {
        entry
            .pins()
            .iter()
            .find(|pin| pin.when.matches(self.held(&pin.when.setting).as_ref()))
    }

    /// What `entry` shows on its right-hand side: the pinned option's or pin's own
    /// label while a pin applies, otherwise [`Entry::value`].
    ///
    /// A pin naming an option the list does not (yet) hold shows nothing
    /// rather than the stored value, which would be the false statement the
    /// pin exists to avoid.
    #[must_use]
    pub fn shown(&self, entry: &Entry) -> Option<Value> {
        let Some(pin) = self.pin(entry) else {
            return entry.value();
        };
        let Entry::Choice { values, .. } = entry else {
            return None;
        };
        match &pin.shows {
            Shows::Option(stored) => values
                .iter()
                .find(|option| option.value == *stored)
                .map(|option| Value::Text(option.label.clone())),
            Shows::Label { text, .. } => Some(Value::Text(text.clone())),
        }
    }
}

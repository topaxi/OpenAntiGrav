//! What a lobby takes as a person's name, and when two names are one.
//!
//! The set is what the game's keyboard can type and its front-end fonts draw (the letters,
//! digits and hyphen of `oag_ui_screens::player::allowed`, the keyboard's `_`), plus the space and
//! dot of a login name, which the lobby's name field opens on. ASCII only, so no control
//! character, bidirectional mark, invisible blank or look-alike letter gets in. No word filter.

use super::NAME_MAX;

/// The refusal a name outside the set is told.
pub const BAD_NAME: &str = "a name is 1 to 24 letters, digits, spaces, '.', '-' or '_'";

fn allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')
}

/// `name` without the blanks around it, if the lobby takes it.
#[must_use]
pub fn accept(name: &str) -> Option<&str> {
    let name = name.trim();
    (name.len() <= NAME_MAX
        && name.chars().all(allowed)
        && name.chars().any(|c| c.is_ascii_alphanumeric()))
    .then_some(name)
}

/// The form two names are compared in: case and runs of blanks aside.
#[must_use]
pub fn fold(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

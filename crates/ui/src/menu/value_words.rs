//! The words a `choice` row's values are shown with in a translated menu.
//!
//! A value in `menu.toml` is the settings file's spelling and, in English, the row's text.
//! In a language that words it, the row shows the booted disc's own word where it has one
//! and this project's `OAG_VALUE_*` otherwise; the stored value never changes.
//! `scripts/check-strings.py` reads [`WORDS`] and fails a value that is in neither it nor its
//! list of names (`docs/architecture/menus.md`, "Value words").

use std::collections::BTreeMap;

use super::{Choice, ValueSource};
use crate::language::StringTable;

/// `(stored value, our string id, the disc's ids for the same word, preferred first)`.
pub const WORDS: &[(&str, &str, &[&str])] = &[
    ("off", "OAG_VALUE_OFF", &["FE_OFF", "OFF"]),
    ("on", "OAG_VALUE_ON", &["FE_ON", "ON"]),
    ("low", "OAG_VALUE_LOW", &["FE_LOW", "Low"]),
    ("medium", "OAG_VALUE_MEDIUM", &["FE_MED", "Medium"]),
    ("high", "OAG_VALUE_HIGH", &["FE_HIGH", "High"]),
    ("auto", "OAG_VALUE_AUTO", &["FE_AUTO"]),
    ("default", "OAG_VALUE_DEFAULT", &["FE_DEFAULT", "Default"]),
    ("random", "OAG_VALUE_RANDOM", &["FE_RANDOM", "Random"]),
    ("normal", "OAG_VALUE_NORMAL", &[]),
    ("internal", "OAG_VALUE_INTERNAL", &["OPT_INT", "Internal"]),
    ("close", "OAG_VALUE_CLOSE", &["OPT_CLOSE", "Close"]),
    ("far", "OAG_VALUE_FAR", &["OPT_FAR", "Far"]),
    (
        "sequential",
        "OAG_VALUE_SEQUENTIAL",
        &["OPT_SEQ", "Sequential"],
    ),
    ("novice", "OAG_VALUE_NOVICE", &["OPT_CTRL_NOV"]),
    ("veteran", "OAG_VALUE_VETERAN", &["OPT_CTRL_VET", "Veteran"]),
    ("easy", "OAG_VALUE_EASY", &["Easy"]),
    ("extreme", "OAG_VALUE_EXTREME", &["fe_super"]),
    ("skilled", "OAG_VALUE_SKILLED", &[]),
    ("elite", "OAG_VALUE_ELITE", &[]),
    ("ace", "OAG_VALUE_ACE", &[]),
    ("smooth", "OAG_VALUE_SMOOTH", &[]),
    ("unlimited", "OAG_VALUE_UNLIMITED", &[]),
    ("windowed", "OAG_VALUE_WINDOWED", &[]),
    ("borderless", "OAG_VALUE_BORDERLESS", &[]),
    ("native", "OAG_VALUE_NATIVE", &[]),
    ("fit", "OAG_VALUE_FIT", &[]),
    ("wide", "OAG_VALUE_WIDE", &[]),
    ("free", "OAG_VALUE_FREE", &[]),
    ("concave", "OAG_VALUE_CONCAVE", &[]),
    ("flat", "OAG_VALUE_FLAT", &[]),
    ("original", "OAG_VALUE_ORIGINAL", &[]),
    ("side-by-side", "OAG_VALUE_SIDE_BY_SIDE", &[]),
    ("top-bottom", "OAG_VALUE_TOP_BOTTOM", &[]),
    ("frame-packed", "OAG_VALUE_FRAME_PACKED", &[]),
    ("anaglyph", "OAG_VALUE_ANAGLYPH", &[]),
    ("swapped", "OAG_VALUE_SWAPPED", &[]),
    ("full", "OAG_VALUE_FULL", &[]),
    ("half", "OAG_VALUE_HALF", &[]),
    ("quarter", "OAG_VALUE_QUARTER", &[]),
    ("blob", "OAG_VALUE_BLOB", &[]),
    ("mapped", "OAG_VALUE_MAPPED", &[]),
    ("float", "OAG_VALUE_FLOAT", &[]),
    ("simplified", "OAG_VALUE_SIMPLIFIED", &[]),
    ("enhanced", "OAG_VALUE_ENHANCED", &[]),
    ("reduced", "OAG_VALUE_REDUCED", &[]),
    ("centred", "OAG_VALUE_CENTRED", &[]),
    ("maximum", "OAG_VALUE_MAXIMUM", &[]),
    ("half-rate", "OAG_VALUE_HALF_RATE", &[]),
    ("half-res", "OAG_VALUE_HALF_RES", &[]),
    ("over-floors", "OAG_VALUE_OVER_FLOORS", &[]),
    ("depth", "OAG_VALUE_DEPTH", &[]),
    ("pacing", "OAG_VALUE_PACING", &[]),
    ("rear_cue", "OAG_VALUE_REAR_CUE", &[]),
    ("headphones", "OAG_VALUE_HEADPHONES", &[]),
    ("airbrakes", "OAG_VALUE_AIRBRAKES", &[]),
    ("thrust_brake", "OAG_VALUE_THRUST_BRAKE", &[]),
    ("none", "OAG_VALUE_NONE", &[]),
    ("circle", "OAG_VALUE_CIRCLE", &[]),
    ("triangle", "OAG_VALUE_TRIANGLE", &[]),
    ("standard", "OAG_VALUE_STANDARD", &["ONL_STANDARD"]),
    ("PERFORMANCE", "OAG_VALUE_PERFORMANCE", &[]),
    ("BATTERY", "OAG_VALUE_BATTERY", &[]),
];

/// The value text of every word `strings` words differently from its stored spelling.
/// An untranslated language reads our English, which is that spelling, and keeps it as it is:
/// the disc's own English is cased differently and is not asked.
#[must_use]
pub fn translated(strings: &StringTable) -> BTreeMap<String, String> {
    WORDS
        .iter()
        .filter_map(|(value, ours, disc)| {
            let own = strings.get(ours)?;
            if own == *value {
                return None;
            }
            let word = disc.iter().find_map(|id| strings.get(id)).unwrap_or(own);
            Some(((*value).to_string(), word.to_string()))
        })
        .collect()
}

/// The word for the stored `value` where `strings` words it, for a row built outside the tree
/// (MODS, MUSIC, HUD STYLE) so that it reads as the rows beside it do.
#[must_use]
pub fn word(strings: &StringTable, value: &str) -> Option<String> {
    translated(strings).remove(value)
}

/// Whether a supplied list is this engine's own words rather than names (teams, circuits,
/// languages), which are never reworded.
fn lists_words(source: ValueSource) -> bool {
    matches!(
        source,
        ValueSource::AiDifficulties
            | ValueSource::FullscreenResolutions
            | ValueSource::Monitors
            | ValueSource::MsaaLevels
            | ValueSource::MusicSources
            | ValueSource::Renderers
            | ValueSource::ScreenFilters
    )
}

/// `values` as a row lists them: each one that shows its own stored spelling takes its word.
pub(super) fn worded(words: &BTreeMap<String, String>, values: &[Choice]) -> Vec<Choice> {
    values
        .iter()
        .map(|choice| {
            let mut choice = choice.clone();
            if choice.label.eq_ignore_ascii_case(&choice.value)
                && let Some(word) = words.get(&choice.value)
            {
                choice.label.clone_from(word);
            }
            choice
        })
        .collect()
}

/// Moves `values` already showing a word of `from` (or their stored spelling) to `to`'s.
pub(super) fn reword(
    from: &BTreeMap<String, String>,
    to: &BTreeMap<String, String>,
    values: &mut [Choice],
) {
    for choice in values {
        let shows_word = choice.label.eq_ignore_ascii_case(&choice.value)
            || from.get(&choice.value) == Some(&choice.label);
        if shows_word && let Some(word) = to.get(&choice.value) {
            choice.label.clone_from(word);
        }
    }
}

/// [`worded`] for the list `source` supplies, which names are left out of.
pub(super) fn supplied(
    words: &BTreeMap<String, String>,
    source: ValueSource,
    values: &[Choice],
) -> Vec<Choice> {
    if lists_words(source) {
        worded(words, values)
    } else {
        values.to_vec()
    }
}

#[cfg(test)]
mod tests;

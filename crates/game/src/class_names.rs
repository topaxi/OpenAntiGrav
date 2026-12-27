//! What a screen calls a speed class on the circuit it is shown for
//! ([`oag_title::race::ClassNames`]). The one place a label is chosen; values are never changed.

use oag_ui::language::StringTable;
use oag_ui::menu::{Choice, Menu};

/// The title a room or a replay names by [`oag_title::Title::name`].
#[must_use]
pub fn title_named(name: &str) -> Option<&'static oag_title::Title> {
    crate::settings::render_profile::KNOWN_TITLES
        .iter()
        .find(|title| title.name.eq_ignore_ascii_case(name))
        .copied()
}

/// What `title` calls `class` on `circuit` (its folder or a file in it) in the language of
/// `strings`, or `None` where the rung keeps its own name.
#[must_use]
pub fn shown(
    title: &oag_title::Title,
    circuit: &str,
    class: &str,
    strings: &StringTable,
) -> Option<String> {
    let name = title.race.class_name(circuit, class)?;
    Some(strings.get_or_fallback(name.id, name.english).to_string())
}

/// [`shown`], else `class` in the capitals a line of text holds it in.
#[must_use]
pub fn shown_or_own(
    title: Option<&oag_title::Title>,
    circuit: &str,
    class: &str,
    strings: &StringTable,
) -> String {
    title
        .and_then(|title| shown(title, circuit, class, strings))
        .unwrap_or_else(|| class.to_uppercase())
}

/// Renames the labels of a speed class row for the circuit picked, `None` leaving them all.
pub fn relabel(
    choices: &mut [Choice],
    title: &oag_title::Title,
    circuit: Option<&str>,
    strings: &StringTable,
) {
    let Some(circuit) = circuit else { return };
    for choice in choices {
        if let Some(label) = shown(title, circuit, &choice.value, strings) {
            choice.label = label;
        }
    }
}

/// The speed classes of `title` under the names they have on a circuit, which is the argument.
pub fn on_circuit<'a>(
    title: &'static oag_title::Title,
    strings: &'a StringTable,
) -> impl Fn(&str) -> Vec<Choice> + 'a {
    move |circuit| {
        let mut classes = crate::scoreboard::speed_class_choices(title);
        relabel(&mut classes, title, Some(circuit), strings);
        classes
    }
}

/// [`shown`] for a campaign event, whose circuit is one of `folders` (circuit id to folder).
#[must_use]
pub fn event_word(
    title: &oag_title::Title,
    folders: &std::collections::HashMap<String, String>,
    cell: &oag_tables::race_campaign::Cell,
    strings: &StringTable,
) -> Option<String> {
    let folder = folders.get(cell.track.as_deref()?)?;
    shown(title, folder, &cell.class, strings)
}

/// Circuit id to folder, for [`event_word`].
#[must_use]
pub fn folders<'a>(
    tracks: impl IntoIterator<Item = &'a oag_raceplay::catalogue::Track>,
) -> std::collections::HashMap<String, String> {
    tracks
        .into_iter()
        .map(|track| (track.id.clone(), track.location.clone()))
        .collect()
}

/// Names a two-title race page's class rows, which list every title's ladder (`union`), for the
/// circuit its TRACK row holds. `circuit` answers (title name, track id) with that title and the
/// circuit's folder; where it has no answer the rungs keep their own names.
pub fn name_union_rows(
    menu: &mut Menu,
    union: &[Choice],
    strings: &StringTable,
    mut circuit: impl FnMut(&str, &str) -> Option<(&'static oag_title::Title, String)>,
) {
    for (class, track_title, track) in menu.definition().union_class_rows() {
        let found = menu
            .value_of(&track_title)
            .zip(menu.value_of(&track))
            .and_then(|(title, track)| circuit(title, track));
        for choice in union {
            let label = found
                .as_ref()
                .and_then(|(title, folder)| shown(title, folder, &choice.value, strings))
                .unwrap_or_else(|| choice.label.clone());
            menu.relabel_choice(&class, &choice.value, &label);
        }
    }
}

/// The folder of the circuit a `race.track` setting names among `tracks`, or the first's when
/// it names none of them, which is the circuit the row shows.
#[must_use]
pub fn circuit_of<'a>(
    tracks: impl IntoIterator<Item = &'a oag_raceplay::catalogue::Track>,
    id: &str,
) -> Option<&'a str> {
    let mut tracks = tracks.into_iter();
    let first = tracks.next()?;
    let found = std::iter::once(first)
        .chain(tracks)
        .find(|track| track.id == id)
        .unwrap_or(first);
    Some(found.location.as_str())
}

#[cfg(test)]
mod tests;

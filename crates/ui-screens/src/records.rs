//! The RECORDS page's table: what `oag_records::Store` holds for the mode and circuit the
//! page's rows are on (`docs/architecture/menus.md`, "RECORDS").

use oag_hud::{Precision, format_lap_time};
use oag_ui::frontend::Draw;
use oag_ui::menu::{self, Skin};

use crate::prompt::{record_row_back, record_row_draw};

#[cfg(test)]
mod tests;

/// The REPLAYS page's id, whose lines are banded as RECORDS' are.
pub const REPLAYS_PAGE_ID: &str = "replays";

/// The RECORDS page's own `TIME` column, one call per class row - see
/// [`class_table`], the only caller. `show_total` picks
/// [`oag_records::Record::best_total_ticks`] over
/// [`oag_records::Record::best_lap_ticks`] for a mode that finishes; a row with
/// nothing recorded yet, or whose recorded field is the wrong one for this
/// mode (an unfinished Speed Lap/Zone row has no total), draws `-` rather
/// than a formatted zero - the same "no time" convention `draw_list` already
/// uses for a craft that never crossed.
#[must_use]
pub fn record_table_value(record: Option<&oag_records::Record>, show_total: bool) -> String {
    record_time(record, show_total).unwrap_or_else(|| "-".to_string())
}

/// The record's time as text, or `None` where none is set - for a screen that draws its own
/// empty value (the track screen's `-.--.--`, `oag_title::FrontEnd::track_record_empty`).
pub fn record_time(record: Option<&oag_records::Record>, show_total: bool) -> Option<String> {
    let ticks: Option<u64> = if show_total {
        record.and_then(|row| row.best_total_ticks)
    } else {
        record.and_then(|row| row.best_lap_ticks).map(u64::from)
    };
    ticks.map(|ticks| format_lap_time(ticks, Precision::Hundredths))
}

/// The page id [`records_table`] answers for - checked explicitly rather
/// than inferred from which rows are on screen, since the RACE page also
/// carries `race.mode`/`race.track` rows and a value-based search would draw
/// this table there too.
const RECORDS_PAGE_ID: &str = "records";

/// Whether `mode` produces a *finished* time worth showing over a lap one.
///
/// [`oag_records::Record::best_total_ticks`] is only ever set when
/// [`oag_records::Observation::finished`] was true, and that field's own module
/// doc names Speed Lap and Zone as the two modes whose race never finishes at
/// all - `oag_race::Mode::laps_target` is `None` for both, so a total column
/// would be permanently empty there. Every other mode does finish, so its
/// total is the more useful number to show than a fastest single lap.
#[must_use]
pub fn show_total(mode: oag_race::Mode) -> bool {
    !matches!(mode, oag_race::Mode::SpeedLap | oag_race::Mode::Zone)
}

/// The RECORDS page's own per-class table: one `(label, time)` pair per
/// entry in `classes`, given an already-resolved title, `.vex` entry name and
/// mode.
#[must_use]
pub fn class_table(
    title_name: &str,
    entry_name: &str,
    mode: oag_race::Mode,
    classes: &[menu::Choice],
    store: &oag_records::Store,
) -> Vec<(String, String)> {
    let want_total = show_total(mode);
    classes
        .iter()
        .map(|choice| {
            let key =
                oag_records::Key::new(title_name, Some(entry_name), mode.name(), &choice.value);
            let value = record_table_value(store.get(&key), want_total);
            (choice.label.clone(), value)
        })
        .collect()
}

/// The speed classes one title offers, in the shape [`menu::Menu::supply`]
/// wants.
///
/// **The value is lowercase and the label is the disc's own spelling.** The
/// value is what a settings file already holds (`race.class` defaults to
/// `"venom"`) and what `oag_tables::handling::SpeedClass::from_name` parses
/// case-insensitively, so lowercasing keeps every existing settings file
/// working; the label is the `<Class name="...">` the title actually
/// authors, so what a reviewer reads on screen is what the file says.
///
/// A title whose ladder is unread (`speed_classes: None`, Wipeout 2048 today)
/// falls back to `oag_tables::handling::SpeedClass::ALL`, which is this build's own
/// list rather than some other title's measurement.
///
/// **Confined to `oag_title::SpeedClasses::is_offered_on_race_page`, not
/// `selectable()` alone.** A ladder's `union_only` rungs (2048's `SUPERPHANTOM`)
/// are left to a two-title race page; Pure's `VECTOR` is on this row. See
/// `docs/architecture/menus.md`, "SPEED CLASS".
#[must_use]
pub fn speed_class_choices(title: &'static oag_title::Title) -> Vec<menu::Choice> {
    let named: Vec<&'static str> = match title.race.speed_classes {
        Some(ladder) => ladder.race_page().collect(),
        None => oag_tables::handling::SpeedClass::ALL
            .iter()
            .map(|class| class.as_str())
            .collect(),
    };
    named
        .into_iter()
        .map(|name| menu::Choice::labelled(name.to_lowercase(), name))
        .collect()
}

/// What a `choice` row named `setting` currently holds, as plain text - the
/// row's *value*, not its display label.
fn held_text(model: &menu::Menu, setting: &str) -> Option<String> {
    model
        .page()
        .entries
        .iter()
        .find(|entry| entry.setting() == Some(setting))
        .and_then(menu::Entry::chosen)
        .and_then(|value| match value {
            menu::Value::Text(text) => Some(text),
            menu::Value::Flag(_) => None,
        })
}

/// Whether the lines drawn under a page's rows take a band: the REPLAYS and RECORDS pages',
/// which Omega's light backdrop would otherwise hide.
#[must_use]
pub fn lines_are_banded(page: &str) -> bool {
    page == RECORDS_PAGE_ID || page == REPLAYS_PAGE_ID
}

/// A Zone record's rows on the RECORDS page: the disc's `Zone Records` columns, one value each
/// for the circuit (it has no class picker). The English is for a table that lacks the id.
fn zone_table(
    title_name: &str,
    entry_name: &str,
    store: &oag_records::Store,
    strings: &oag_ui::language::StringTable,
) -> Vec<(String, String)> {
    let best = store.zone_best(title_name, Some(entry_name));
    [
        ("IG_HUD_ZONES", "ZONES", best.zones),
        ("PRO_STATS_PZONE", "PERFECT ZONES", best.perfect_zones),
        ("IG_HUD_SCORE", "SCORE", best.score),
    ]
    .into_iter()
    .map(|(id, english, value)| {
        let value = if value == 0 {
            "-".to_string()
        } else {
            value.to_string()
        };
        (strings.get(id).unwrap_or(english).to_string(), value)
    })
    .collect()
}

/// The RECORDS page's own live per-class table, resolved off `model`'s
/// current MODE/TRACK rows - `None` off any page but RECORDS, or while
/// `track_entry` cannot resolve the held track at all.
///
/// `track_entry` gives the `.vex` entry name of the held track: each host has its own track
/// lists, Zone's apart. One that cannot resolve it draws nothing.
#[must_use]
pub fn records_table(
    model: &menu::Menu,
    title: &'static oag_title::Title,
    store: &oag_records::Store,
    strings: &oag_ui::language::StringTable,
    track_entry: impl Fn(oag_race::Mode, &str) -> Option<String>,
) -> Option<Vec<(String, String)>> {
    if model.page().id != RECORDS_PAGE_ID {
        return None;
    }
    let mode = oag_race::Mode::from_name(&held_text(model, "race.mode")?)?;
    let track_id = held_text(model, "race.track")?;
    let entry_name = track_entry(mode, &track_id)?;
    if oag_records::is_zone_row(mode.name()) {
        return Some(zone_table(title.name, &entry_name, store, strings));
    }
    let classes = speed_class_choices(title);
    Some(class_table(title.name, &entry_name, mode, &classes, store))
}

/// `rows` under the page's own rows, as draws: a label and a value each, banded where the page
/// takes a band.
#[must_use]
pub fn lines(
    model: &menu::Menu,
    skin: &Skin,
    frame_ink: Option<[f32; 4]>,
    rows: &[(String, String)],
) -> Vec<Draw> {
    let banded = lines_are_banded(&model.page().id);
    rows.iter()
        .enumerate()
        .flat_map(|(index, (label, value))| {
            let back = banded.then(|| record_row_back(model, skin, index));
            back.into_iter().chain(record_row_draw(
                model,
                skin,
                index,
                label,
                value,
                skin.detail_color(frame_ink, banded),
            ))
        })
        .collect()
}

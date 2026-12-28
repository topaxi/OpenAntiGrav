//! What Track Select lists and what each circuit's rows say, on the desktop and on a console.
//! The host reads the circuits, the records and the gate, and owns the preview of each.

use oag_race::Mode;
use oag_records::Store;
use oag_title::Title;
use oag_ui::language::StringTable;
use oag_ui_screens::picker::{Details, Entry, Kind, Layout, Picker};

use crate::campaign::lock_line::lock_line;
use crate::campaign::unlock::{Gate, Raced};
use crate::catalogue::{self, Track};

/// The hint widget Track Select shows on `track` where the title's race box refuses it in the
/// race asked for ([`oag_title::race::ClassRule`]), `None` where the circuit can be confirmed.
#[must_use]
pub fn refused_hint(title: &Title, track: &Track, raced: Raced<'_>) -> Option<&'static str> {
    (title.race)
        .class_refusal(&track.location, raced.mode.name(), raced.class)
        .map(|rule| rule.hint)
}

/// The track screen's Zone rows: the best zone and score, `--` before one is set
/// (`TrackSelection_SetIntRow`, `docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`).
#[must_use]
pub fn zone_panel_rows(title_name: &str, entry_name: &str, store: &Store) -> [String; 2] {
    let best = store.zone_best(title_name, Some(entry_name));
    [best.zones, best.score].map(|value| {
        if value == 0 {
            "--".to_string()
        } else {
            value.to_string()
        }
    })
}

/// The screen as this race opens it.
#[derive(Debug, Clone, Copy)]
pub struct TrackPage<'a> {
    pub title: &'static Title,
    pub layout: &'a Layout,
    pub records: &'a Store,
    /// The circuit gate, and the records' name for its campaign.
    pub gate: &'a Gate,
    pub campaign_title: &'a str,
    pub mode: Mode,
    /// The speed class as a setting holds it.
    pub class: &'a str,
    /// The words a locked circuit's line is written in.
    pub strings: &'a StringTable,
}

impl<'a> TrackPage<'a> {
    fn raced(&self) -> Raced<'a> {
        Raced {
            mode: self.mode,
            class: self.class.trim(),
        }
    }

    /// Writes the labels a Zone race's screen words differently into `layout`.
    pub fn zone_labels(title: &Title, mode: Mode, layout: &mut Layout, strings: &StringTable) {
        if mode == Mode::Zone
            && let Some(front_end) = title.front_end
        {
            layout.override_labels(front_end.track_zone_labels, strings);
        }
    }

    /// The line under `track` where the profile has not opened it.
    #[must_use]
    pub fn locked_line(&self, track: &Track) -> Option<String> {
        self.gate
            .lock(track, self.records, self.campaign_title, self.raced())
            .map(|lock| lock_line(&lock, self.strings))
    }

    /// The circuits of `offered` (this mode's list, each with its label) in the screen's
    /// order, locked ones among them ([`Self::locked_line`]), and how many columns a
    /// two-direction grid has.
    #[must_use]
    pub fn listed(&self, offered: &[(Track, String)]) -> (Vec<(Track, String)>, usize) {
        if self.layout.hd_track.is_some() {
            catalogue::direction_rows(self.title, self.mode, offered)
        } else {
            (offered.to_vec(), 0)
        }
    }

    /// The screen over [`Self::listed`], standing on circuit `selected`, or on the first open
    /// one where the profile has not opened `selected`.
    #[must_use]
    pub fn picker(&self, listed: &[(Track, String)], columns: usize, selected: &str) -> Picker {
        let entries = listed
            .iter()
            .map(|(track, label)| Entry {
                id: track.id.clone(),
                label: label.clone(),
                details: Details::Track {
                    info: self.info(&track.entry_name()),
                    emblem: catalogue::track_emblem(self.title, track),
                    icon: catalogue::track_icon(self.title, track),
                    reversed: track.reversed,
                    model_pose: track.model_pose,
                },
            })
            .collect();
        let refused = listed
            .iter()
            .map(|(track, _)| refused_hint(self.title, track, self.raced()))
            .collect();
        let reasons: Vec<_> = listed
            .iter()
            .map(|(track, _)| self.locked_line(track))
            .collect();
        let locked = |id: &str| {
            listed
                .iter()
                .zip(&reasons)
                .any(|((track, _), line)| track.id == id && line.is_some())
        };
        let selected = if locked(selected) {
            listed
                .iter()
                .zip(&reasons)
                .find(|(_, line)| line.is_none())
                .map_or(selected, |((track, _), _)| track.id.as_str())
        } else {
            selected
        };
        let model = Picker::new(Kind::Track, entries, Some(selected), None)
            .with_refused(refused)
            .with_reasons(reasons);
        // HD's circuits step left/right - see `Picker::with_entries_across`.
        if self.layout.hd_track.is_some() {
            model.with_rows(columns)
        } else {
            model
        }
    }

    /// The three info rows for a circuit: distance, lap record, race record. The records come
    /// off this build's own store, keyed the way the RECORDS page keys them, and an unset one
    /// draws the title's own empty value (`oag_title::FrontEnd::track_record_empty`). The
    /// distance is the host's to read, so the row holds a dash until then.
    #[must_use]
    pub fn info(&self, entry_name: &str) -> [String; 3] {
        // HD's screen has no record rows in this slot: its two info rows are the length and
        // the race distance, both filled once the circuit is measured.
        if self.layout.hd_track.is_some() {
            return ["-".into(), "-".into(), "-".into()];
        }
        record_rows(self.title, self.records, self.mode, self.class, entry_name)
    }
}

/// The record rows of the info panel for the circuit filed under `entry_name`, which is a disc
/// circuit's spline entry or an own circuit's `foreign:<id>`.
fn record_rows(
    title: &oag_title::Title,
    records: &Store,
    mode: Mode,
    class: &str,
    entry_name: &str,
) -> [String; 3] {
    let front_end = title.front_end;
    if mode == Mode::Zone && front_end.is_some_and(|f| !f.track_zone_labels.is_empty()) {
        let [zones, score] = zone_panel_rows(title.name, entry_name, records);
        return ["-".to_string(), zones, score];
    }
    let key = oag_records::Key::new(title.name, Some(entry_name), mode.name(), class.trim());
    let record = records.get(&key);
    let empty = front_end.map_or("-", |f| f.track_record_empty);
    let time = |total| {
        oag_ui_screens::records::record_time(record, total).unwrap_or_else(|| empty.to_string())
    };
    ["-".to_string(), time(false), time(true)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The track screen's Zone rows: the bests the file holds, `--` before one is set.
    #[test]
    fn the_track_screens_zone_rows_are_the_files_bests() {
        const TRACK: &str = r"data\environments\16_track\track.vex";
        let (store, _) = oag_records::parse(
            "[[records]]\ntitle = \"wipeout pulse\"\ntrack = 'data\\environments\\16_track\\track.vex'\n\
             mode = \"zone\"\nclass = \"venom\"\nbest_lap_ticks = 1500\nbest_zone = 26\n\
             best_score = 24014\n",
        )
        .expect("parses");
        assert_eq!(
            zone_panel_rows(oag_pulse::TITLE.name, TRACK, &store),
            ["26", "24014"]
        );
        assert_eq!(
            zone_panel_rows(oag_pulse::TITLE.name, TRACK, &Store::default()),
            ["--", "--"]
        );
    }

    /// A race on an own circuit files under `foreign:<id>` (`oag_records::Key::raced`, as the
    /// finished race does), and its row reads back its own time: not another own circuit's of
    /// the same title and not a disc circuit's.
    #[test]
    fn an_own_circuits_lap_record_is_its_own() {
        let title = oag_pulse::TITLE;
        let key = |id: &str| {
            oag_records::Key::raced(
                title.name,
                Some(&format!("foreign:{id}")),
                "ignored",
                Mode::TimeTrial.name(),
                "venom",
            )
        };
        let mut store = Store::default();
        store.record(
            key("halden"),
            oag_records::Observation {
                finished: true,
                place: Some(1),
                laps_completed: 3,
                tick: 5_400,
                best_lap_ticks: Some(1_800),
                campaign_medal: None,
                campaign_difficulty: None,
                zone: None,
            },
        );
        let rows = |name: &str| record_rows(title, &store, Mode::TimeTrial, "venom", name);
        let empty = title.front_end.expect("front end").track_record_empty;
        assert_ne!(rows("foreign:halden")[1], empty);
        assert_eq!(rows("foreign:halden-two")[1], empty);
        assert_eq!(rows(r"data\environments\16_track\track.vex")[1], empty);
    }
}

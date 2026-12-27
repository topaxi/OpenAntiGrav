//! The track picker's entries for a `--menu-page track-select` capture: the
//! same list, order and labels the live screen opens with
//! (`session::picker::open_track_picker`).

use oag_ui_screens::picker::{Details, Entry};

/// The entries, each one's preview mesh name (`None` for a circuit its title
/// draws no model for), and the grid's column count
/// (`0` off HD's own track screen).
pub(super) fn track_entries(
    title: &'static oag_title::Title,
    settings: &crate::settings::Settings,
    circuit_names: &oag_ui::language::CircuitNames,
    strings: &oag_ui::language::StringTable,
    tracks: &[oag_raceplay::catalogue::Track],
    layout: &oag_ui_screens::picker::Layout,
    distance: Option<f32>,
) -> (Vec<Entry>, Vec<Option<String>>, usize) {
    let labelled: Vec<(oag_raceplay::catalogue::Track, String)> = tracks
        .iter()
        .map(|track| {
            (
                track.clone(),
                oag_raceplay::catalogue::label(track, circuit_names, strings, tracks),
            )
        })
        .collect();
    let mode = settings.race.page_mode().unwrap_or_default();
    // HD's grid: the same order and columns the live screen uses.
    let (labelled, columns) = if layout.hd_track.is_some() {
        oag_raceplay::catalogue::direction_rows(title, mode, &labelled)
    } else {
        (labelled, 0)
    };
    let records = if mode == oag_race::Mode::Zone {
        crate::records::load()
    } else {
        oag_records::Store::default()
    };
    let (entries, previews): (Vec<Entry>, Vec<Option<String>>) = labelled
        .iter()
        .map(|(track, label)| {
            // The distance is the caller's, for the selected circuit only; the
            // lap and race record rows stay unset, a Zone panel's are the profile's.
            let laps = oag_raceplay::catalogue::race_laps_on(
                title,
                &track.id,
                mode,
                oag_raceplay::campaign::raced_class(mode, settings.race.class.trim()).as_str(),
            );
            let measured = distance.filter(|_| track.id == settings.race.track);
            let empty = || {
                title
                    .front_end
                    .map_or("-", |front_end| front_end.track_record_empty)
                    .to_string()
            };
            let zone_panel = mode == oag_race::Mode::Zone
                && layout.hd_track.is_none()
                && title
                    .front_end
                    .is_some_and(|front_end| !front_end.track_zone_labels.is_empty());
            let info = match (measured, layout.hd_track.is_some()) {
                (Some(d), true) => {
                    let [length, race] = oag_ui_screens::picker::hd::track::length_rows(d, laps);
                    [length, race, "-".into()]
                }
                (Some(d), false) => [oag_ui_screens::picker::distance_text(d), empty(), empty()],
                (None, _) => ["-".into(), empty(), empty()],
            };
            let info = if zone_panel {
                let [zones, score] = oag_raceplay::ship_select::tracks::zone_panel_rows(
                    title.name,
                    &track.entry_name(),
                    &records,
                );
                let [distance, _, _] = info;
                [distance, zones, score]
            } else {
                info
            };
            (
                Entry {
                    id: track.id.clone(),
                    label: label.clone(),
                    details: Details::Track {
                        info,
                        emblem: oag_raceplay::catalogue::track_emblem(title, track),
                        icon: oag_raceplay::catalogue::track_icon(title, track),
                        reversed: track.reversed,
                        model_pose: track.model_pose,
                    },
                },
                title.front_end.and_then(|front_end| {
                    oag_raceplay::ship_select::show::track_entry(
                        front_end,
                        &track.location,
                        track.reversed,
                    )
                }),
            )
        })
        .unzip();
    (entries, previews, columns)
}

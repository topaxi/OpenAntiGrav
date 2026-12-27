//! This project's own circuits in Track Creation, on the session's side
//! ([`crate::own_circuits`]; `docs/architecture/menus.md`, "Own circuits in Pulse's Track
//! Creation").

use std::path::PathBuf;

use anyhow::Context;
use log::{debug, warn};
use oag_ui_screens::picker::{self, Kind};

use super::Session;
use crate::app::picker_stage::Distances;
use crate::app::screen_stage::Screen;
use crate::own_circuits::{Listed, Row};

impl Session {
    /// The own circuits Track Creation lists under `layout`, borrowing `donor`'s screen. None
    /// while a room is being set up: the other people do not have the files.
    pub(super) fn own_circuit_rows(
        &self,
        layout: &picker::Layout,
        donor: &str,
        info: &dyn Fn(&str) -> [String; 3],
    ) -> Vec<Row> {
        let Some(title) = self.shell.as_ref().map(|shell| shell.title) else {
            return Vec::new();
        };
        if self.creating_a_room()
            || self.picks_for_a_room()
            || !crate::own_circuits::screen_takes_own(title.front_end, layout)
        {
            return Vec::new();
        }
        crate::own_circuits::rows(
            &self.custom_tracks,
            &Listed {
                title,
                donor,
                zone: self.race_mode() == oag_race::Mode::Zone,
                info,
            },
        )
    }

    /// The file of the own circuit `race.track` names, for a launch off Track Creation.
    pub(super) fn own_circuit_file(&self) -> Option<PathBuf> {
        if self.picks_for_a_room() {
            return None;
        }
        let title = self.shell.as_ref()?.title;
        self.custom_tracks
            .by_key(&self.settings.race.track)
            .filter(|listing| crate::own_circuits::raceable(listing, title))
            .map(|listing| listing.path.clone())
    }

    /// Adds the own circuits to a Track Creation that opened before their scan had finished.
    pub(super) fn append_own_circuits(&mut self) {
        let Some((layout, donor, listed_already)) = self.stack.pickers().and_then(|open| {
            let picker = &open.picker;
            (picker.model.kind() == Kind::Track).then(|| {
                let donor = picker.donor()?;
                let listed = picker
                    .model
                    .entries()
                    .iter()
                    .any(|e| self.custom_tracks.by_key(&e.id).is_some());
                Some((picker.layout.clone(), donor, listed))
            })?
        }) else {
            return;
        };
        if listed_already {
            return;
        }
        let mode = self.race_mode();
        let class = self.pending_race().class;
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let campaign_title = oag_records::campaign_title(shell.title, shell.platform);
        let gate = oag_raceplay::campaign::unlock::Gate::open();
        let page = oag_raceplay::ship_select::tracks::TrackPage {
            title: shell.title,
            layout: &layout,
            records: &self.records,
            gate: &gate,
            campaign_title: &campaign_title,
            mode,
            class: &class,
        };
        let rows = self.own_circuit_rows(&layout, &donor, &|key| page.info(key));
        if rows.is_empty() {
            return;
        }
        let laps: Vec<Option<u32>> = rows
            .iter()
            .map(|row| {
                oag_raceplay::catalogue::race_laps_on(
                    shell.title,
                    &row.entry.id,
                    mode,
                    class.trim(),
                )
            })
            .collect();
        let files = files_of(&rows);
        let selected = self.settings.race.track.clone();
        let Some(Screen::Picker(open)) = self.stack.screen_and_menus_mut().map(|(s, _)| s) else {
            return;
        };
        open.picker.append_own(rows, &selected, laps);
        open.picker.refresh_preview(&self.gpu);
        if let Some(distances) = &open.picker.distances {
            measure(distances, files);
        }
    }
}

/// The id and file of each row that reads, for the lap-length worker.
pub(super) fn files_of(rows: &[Row]) -> Vec<(String, PathBuf)> {
    rows.iter()
        .filter_map(|row| match &row.source {
            crate::app::picker_stage::PreviewSource::TrackFile { file, .. } => {
                Some((row.entry.id.clone(), file.clone()))
            }
            _ => None,
        })
        .collect()
}

/// Measures each file's lap on a thread of its own, into the map the picker reads.
pub(super) fn measure(distances: &Distances, files: Vec<(String, PathBuf)>) {
    if files.is_empty() {
        return;
    }
    let sink = Distances::clone(distances);
    let spawned = std::thread::Builder::new()
        .name("own-circuit-lengths".into())
        .spawn(move || {
            for (id, file) in files {
                let length = oag_raceplay::foreign::read_any(&file).and_then(|(track, _)| {
                    oag_race::course::Course::from_track(&track.ai, None)
                        .map(|course| course.shortest_length())
                        .context("the authored paths do not close into a lap")
                });
                match length {
                    Ok(length) => {
                        if let Ok(mut map) = sink.lock() {
                            map.insert(id, length);
                        }
                    }
                    Err(error) => warn!("{}: {error:#} - no distance", file.display()),
                }
            }
            debug!("own circuit lengths measured");
        });
    if let Err(error) = spawned {
        warn!("cannot start the own-circuit length worker: {error}");
    }
}

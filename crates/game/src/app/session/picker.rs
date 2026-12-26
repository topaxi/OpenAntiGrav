//! The race box's flow: RACE page -> Track Select -> Ship Select -> race.
//!
//! The same three-page shape Pulse's own `Single Player` -> `Track Creation`
//! -> `Team Selection` -> `Launch Game` takes (`docs/formats/race-setup.md`),
//! with the RACE page standing in for `Single Player`. The START row opens
//! the track picker where it used to launch outright (Wipeout HD/Fury's
//! own `Track Creation` and `Team Selection` are the same two steps, read
//! from files of their own); each picker writes the
//! same `race.*` setting its RACE-page row does, so the row, the picker and
//! the race that launches all read one value; and a title whose front end
//! authors neither screen (`Shell::track_select` is `None`) launches from
//! START exactly as before.
//!
//! **Zone goes through the ship picker too**, on a title whose own front end does
//! ([`skips_team_step`]). The mode forces the shared Zone hull whatever team is
//! picked - see `oag_raceplay::ship_entry_name` - but the team is still the one the
//! race and its loyalty credit use, and on Pulse it is the paint on that hull: the
//! original's `Team Selection` runs in Zone with the livery cycler replaced by a
//! fixed `Zone` label (`docs/ghidra/functions/psp-pulse-usa/zone-mode.md`).

use std::sync::{Arc, Mutex};

use log::{debug, warn};
use oag_gameplay::input::Button;
use oag_raceplay::catalogue;
use oag_ui_screens::picker::{self, Details, Entry, Event, Kind, Picker};

use crate::app::picker_stage::{Distances, LiveryAxis, PickerStage, PreviewSource};
use crate::app::screen_stage::{Pickers, Screen};

use super::Session;

/// Whether a `mode` race on `title` launches without the ship picker: Zone on a title whose own
/// chain has no team step in it (`oag_title::RaceDefaults::zone_team_step`, Pure's).
pub(crate) fn skips_team_step(title: &oag_title::Title, mode: oag_race::Mode) -> bool {
    mode == oag_race::Mode::Zone && !title.race.zone_team_step.offered()
}

#[cfg(test)]
mod tests;

mod livery;
mod seat;
pub(crate) use seat::{SeatChoice, SharedRow};

/// Track Select as it would open: what [`Session::track_screen`] works out.
pub(super) struct TrackScreen {
    listed: Vec<(catalogue::Track, String)>,
    pub(super) model: Picker,
    pub(super) sources: Vec<PreviewSource>,
    pub(super) layout: picker::Layout,
}

/// Ship Select as it would open: what [`Session::ship_screen`] works out.
pub(super) struct ShipScreen {
    pub(super) model: Picker,
    pub(super) sources: Vec<PreviewSource>,
    pub(super) layout: picker::Layout,
    pub(super) axis: LiveryAxis,
}

impl Session {
    /// Opens Track Select over the menus, on the circuit `race.track` names.
    ///
    /// `false` when this title has no such screen, which is the caller's cue
    /// to launch straight away.
    pub(crate) fn open_track_picker(&mut self) -> bool {
        if self
            .shell
            .as_ref()
            .is_none_or(|shell| shell.track_select.is_none())
        {
            return false;
        }
        // Before the rest: it may wait for the menus' source.
        let gate = self.unlock_gate();
        let Some(screen) = self.track_screen(&gate) else {
            return false;
        };
        let TrackScreen {
            listed,
            model,
            sources,
            layout,
        } = screen;
        // The setting follows the screen from the moment it opens: a stored
        // circuit this mode's list does not hold - a race circuit after MODE
        // moved to Zone - lands the screen on its first entry, and that is
        // what a confirm without moving launches. The RACE page's own TRACK
        // row used to settle this; it is not on the page any more on a title
        // with these screens (`menu::Definition::drop_rows_picked_on_screen`).
        if let Some(entry) = model.selected()
            && entry.id != self.settings.race.track
        {
            self.settings.race.track = entry.id.clone();
        }
        // The lap lengths, measured off each circuit's own file on a worker
        // - the selected circuit first, then the rest of the list in order
        // - and copied onto the panel as they land. A 4 MB read and a
        // spline parse per circuit is too slow for the frame thread and
        // too cheap to cache on disk.
        let mut order: Vec<(String, String)> = listed
            .iter()
            .map(|(track, _)| (track.id.clone(), track.entry_name()))
            .collect();
        let selected = model.index().min(order.len().saturating_sub(1));
        if selected < order.len() {
            order.rotate_left(selected);
        }
        let distances = self.spawn_distance_worker(order);
        self.open_picker(model, layout, LiveryAxis::Variant, sources, distances, None)
    }

    /// Track Select as it would open now, touching nothing: `None` on a title with no such
    /// screen.
    pub(super) fn track_screen(
        &self,
        gate: &oag_raceplay::campaign::unlock::Gate,
    ) -> Option<TrackScreen> {
        let shell = self.shell.as_ref()?;
        let mut layout = shell.track_select.clone()?;
        let mode = self.race_mode();
        let title = shell.title;
        let hd = layout.hd_track.is_some();
        let zone = mode == oag_race::Mode::Zone;
        if zone && let Some(front_end) = title.front_end {
            layout.override_labels(front_end.track_zone_labels, &shell.strings);
        }
        let offered: Vec<_> = shell.tracks_for(mode).to_vec();
        let campaign_title = oag_records::campaign_title(title, shell.platform);
        let class = self.pending_race().class;
        let raced = oag_raceplay::campaign::unlock::Raced {
            mode,
            class: class.trim(),
        };
        let offered: Vec<_> = offered
            .into_iter()
            .filter(|(track, _)| gate.offers(track, &self.records, &campaign_title, raced))
            .collect();
        let (listed, columns) = if hd {
            catalogue::direction_rows(title, mode, &offered)
        } else {
            (offered, 0)
        };
        let (entries, sources): (Vec<Entry>, Vec<PreviewSource>) = listed
            .iter()
            .map(|(track, label)| {
                (
                    Entry {
                        id: track.id.clone(),
                        label: label.clone(),
                        details: Details::Track {
                            info: self.track_info(title.name, track, mode),
                            emblem: catalogue::track_emblem(title, track),
                            icon: catalogue::track_icon(title, track),
                            reversed: track.reversed,
                            model_pose: track.model_pose,
                        },
                    },
                    PreviewSource::Track {
                        location: track.location.clone(),
                        reversed: track.reversed,
                        zone,
                    },
                )
            })
            .unzip();
        let model = Picker::new(
            Kind::Track,
            entries,
            Some(self.settings.race.track.as_str()),
            None,
        );
        let refused = (listed.iter())
            .map(|(track, _)| crate::unlock::refused_hint(title, track, raced))
            .collect();
        let model = model.with_refused(refused);
        // HD's circuits step left/right - see `Picker::with_entries_across`.
        let model = if hd { model.with_rows(columns) } else { model };
        Some(TrackScreen {
            listed,
            model,
            sources,
            layout,
        })
    }

    /// The circuit gate, read off the source's own archives. Open (nothing
    /// locked) when no source is at hand to read grids from.
    fn unlock_gate(&mut self) -> oag_raceplay::campaign::unlock::Gate {
        if let Some(disc) = self.shell.as_ref().and_then(|shell| shell.pure.as_ref()) {
            return oag_raceplay::campaign::unlock::Gate::on_list(Arc::clone(disc));
        }
        if let Some((_, gate)) = self.menu_source() {
            return gate;
        }
        let title = self.shell.as_ref().map(|shell| shell.title);
        let opened = self.race_options.as_ref().and_then(|options| {
            let scan = oag_source::dlc::packs_from_defaults(
                &options.dlc,
                &oag_source::cache::default_dlc_cache_dir(),
            );
            oag_source::title::open_source(&options.source, scan.pulse, scan.pure)
                .map_err(|error| warn!("cannot open the source to read its unlocks: {error:#}"))
                .ok()
        });
        match (title, opened) {
            (Some(title), Some(mut opened)) => {
                oag_raceplay::campaign::unlock::Gate::read(title, &mut opened.archives)
            }
            _ => oag_raceplay::campaign::unlock::Gate::open(),
        }
    }

    /// Reads every circuit in `order` on its own thread and measures its lap
    /// (see `oag_raceplay::circuit_length`) into the map the picker reads
    /// each tick. A circuit that will not read or measure is logged and its
    /// row keeps its dash.
    fn spawn_distance_worker(&self, order: Vec<(String, String)>) -> Option<Distances> {
        let options = self.race_options.as_ref()?;
        let title = self.shell.as_ref()?.title;
        let authored = title
            .front_end
            .is_some_and(|front_end| front_end.track_distance_authored);
        let source = options.source.clone();
        let dlc = options.dlc.clone();
        let distances: Distances = Arc::new(Mutex::new(std::collections::HashMap::new()));
        let sink = Arc::clone(&distances);
        let spawned = std::thread::Builder::new()
            .name("circuit-lengths".into())
            .spawn(move || {
                let oag_source::dlc::Scan {
                    pulse: packs,
                    pure: pure_packs,
                    ..
                } = oag_source::dlc::packs_from_defaults(
                    &dlc,
                    &oag_source::cache::default_dlc_cache_dir(),
                );
                let mut archives = match oag_source::title::open_source(&source, packs, pure_packs)
                {
                    Ok(opened) => opened.archives,
                    Err(error) => {
                        warn!("cannot open {source} to measure its circuits: {error:#}");
                        return;
                    }
                };
                for (id, entry) in order {
                    // The circuit's authored length where the title's screen prints it;
                    // the measured lap only where that file gives none.
                    let stated = authored
                        .then(|| {
                            oag_raceplay::authored_length(&source, &mut archives, title, &entry)
                        })
                        .flatten();
                    let measured = match stated {
                        Some(length) => Ok(length),
                        None => archives
                            .read_name(&entry)
                            .map_err(anyhow::Error::from)
                            .and_then(|blob| oag_raceplay::circuit_length(&blob)),
                    };
                    match measured {
                        Ok(length) => {
                            if let Ok(mut map) = sink.lock() {
                                map.insert(id, length);
                            }
                        }
                        Err(error) => warn!("{entry}: {error:#} - no distance for {id}"),
                    }
                }
                debug!("circuit lengths measured");
            });
        match spawned {
            Ok(_) => Some(distances),
            Err(error) => {
                warn!("cannot start the circuit-length worker: {error}");
                None
            }
        }
    }

    /// Opens Ship Select over the menus, on the team `race.team` names.
    pub(crate) fn open_ship_picker(&mut self) -> bool {
        self.open_ship_picker_for(0)
    }

    /// Ship Select for the person in `seat`. Seat `0` is the player the
    /// settings belong to and is [`Self::open_ship_picker`] exactly; a later
    /// seat opens the same screen on their own pick (see [`seat`]) and writes
    /// nothing to the settings.
    pub(crate) fn open_ship_picker_for(&mut self, seat: usize) -> bool {
        self.rescan_skins();
        // Before the rest: it opens the disc.
        let locked_teams = self.pure_locked_teams();
        let shared = self.pair_layouts().is_some();
        let records = if self.shows_loyalty(seat) {
            self.records.clone()
        } else {
            oag_records::Store::default()
        };
        let Some(screen) = self.ship_screen(seat, &locked_teams, &records) else {
            return false;
        };
        let ShipScreen {
            model,
            sources,
            layout,
            axis,
        } = screen;
        // As `open_track_picker` does for the circuit: the screen's own
        // selection is the setting, from the first frame.
        // A later seat's pick is its own and the settings are the first
        // player's, so it leaves them alone.
        // The shared page keeps its own two rows and writes neither to the settings.
        if seat == 0 && !shared {
            let title = self.shell.as_ref().map(|shell| shell.title);
            if let (Some(entry), Some(title)) = (model.selected(), title)
                && self.settings.race.open_team(title, &entry.id)
            {
                self.resupply_race_variant();
            }
            // What the screen opened on is what a bare Confirm races.
            livery::opened(
                &mut self.settings.race,
                axis,
                model.variant().map(|(id, _)| id.as_str()),
                model.fixed_livery(),
            );
        }
        let seat_info = self.seat_of_picker(seat);
        if !self.open_picker(model, layout, axis, sources, None, seat_info) {
            return false;
        }
        // The second half of a shared page opens with the first.
        if shared && seat == 0 {
            self.open_ship_picker_for(1)
        } else {
            true
        }
    }

    /// The layout `seat`'s Ship Select opens on: one page for both people on a source that
    /// authors it, else one screen per seat on the single-player layout.
    pub(super) fn ship_layout(&self, seat: usize) -> Option<picker::Layout> {
        self.pair_layouts()
            .map(|halves| halves[seat.min(1)].clone())
            .or_else(|| self.shell.as_ref()?.ship_select.clone())
    }

    /// Whether `seat`'s Ship Select shows the records: a title that gates its variants on them,
    /// or HD's own ship screen, which prints the running loyalty total no other title that
    /// gates nothing shows.
    fn shows_loyalty(&self, seat: usize) -> bool {
        self.shell.as_ref().is_some_and(|shell| {
            oag_raceplay::campaign::unlock::gates_variants(shell.title) || shell.model_gate.gates()
        }) || self
            .ship_layout(seat)
            .is_some_and(|layout| layout.hd.is_some())
    }

    /// `seat`'s Ship Select as it would open now, touching nothing: `None` on a title with no
    /// such screen.
    pub(super) fn ship_screen(
        &self,
        seat: usize,
        locked_teams: &[String],
        records: &oag_records::Store,
    ) -> Option<ShipScreen> {
        let shell = self.shell.as_ref()?;
        let layout = self.ship_layout(seat)?;
        let title = shell.title;
        let shows_loyalty = self.shows_loyalty(seat);
        let mode = self.race_mode();
        // A room's Ship Select offers only what every member can fly.
        let flies = self.room_ship_list();
        let (entries, sources): (Vec<Entry>, Vec<PreviewSource>) = shell
            .teams
            .iter()
            // The disc's own gates on a team (Pure's `Zone` and `Medievil`).
            .filter(|choice| !locked_teams.contains(&choice.value))
            .filter_map(|choice| {
                let details = shell
                    .team_details
                    .iter()
                    .find(|team| team.id == choice.value);
                // The livery row, one rule with the `--menu-page` still: see
                // `oag_raceplay::ship_select::livery_row`.
                let oag_raceplay::ship_select::livery_row::Livery {
                    skins,
                    mut variants,
                    ..
                } = oag_raceplay::ship_select::livery_row::ship_livery(
                    title,
                    &choice.value,
                    details,
                    &shell.strings,
                    records,
                    &shell.model_gate,
                    oag_raceplay::ship_select::livery_row::RaceOn {
                        mode,
                        pictures: &crate::player_pictures::listed(
                            title,
                            &choice.value,
                            (mode, self.circuit_hull()),
                        ),
                    },
                );
                let craft = |id: &str| {
                    crate::app::session::menus::variant::combine_variant(title, &choice.value, id).0
                };
                variants.retain(|(id, _)| oag_net::wire::can_fly(&flies, &craft(id)));
                // Nobody else in a room has the file.
                if self.picks_for_a_room() {
                    variants.retain(|(id, _)| !oag_title::player_skin::is_player_skin(id));
                }
                if variants.is_empty() && !oag_net::wire::can_fly(&flies, &craft("")) {
                    return None;
                }
                let preview = ship_source(title, details, &choice.value, mode, skins, &variants);
                let join = title.race.join_for(&choice.value);
                let stats = details
                    .map(|team| {
                        team.variant_stats(join, variants.iter().map(|(id, _)| id.as_str()))
                    })
                    .unwrap_or_default();
                // The mode's own craft is not any of the team's own models, and the grid's
                // thumbnails are theirs: see `oag_raceplay::ship_select::livery_row::own_craft_model_cells`.
                let own_entry = crate::preview::own_craft_entry(title, &choice.value, mode);
                let models = if own_entry.is_some() {
                    oag_raceplay::ship_select::livery_row::own_craft_model_cells()
                } else {
                    details
                        .map(|team| {
                            oag_raceplay::ship_select::livery_row::model_cells(
                                title, team, &variants, mode,
                            )
                        })
                        .unwrap_or_default()
                };
                Some((
                    Entry {
                        id: choice.value.clone(),
                        label: choice.label.clone(),
                        details: Details::Ship {
                            rating: oag_raceplay::ship_select::livery_row::ship_rating(
                                title, details, mode,
                            ),
                            variants,
                            stats,
                            models,
                            logo: details.map(|team| picker::hd::logo_src(&team.location)),
                            loyalty: shows_loyalty
                                .then(|| records.loyalty_total(title, &choice.value)),
                        },
                    },
                    preview,
                ))
            })
            .unzip();
        // One axis per screen, decided by the selected team's own entry so
        // the row and the setting it writes agree: every Pulse team
        // declares skins, no HD or 2048 team does. Keyed on the skins
        // themselves, not on the row's first id being empty - HD's own
        // variant table opens on the classic hull's empty suffix too, which
        // read as a skin row and sent `_c1`/`_n1` to `race.skin`.
        let (team_id, seat_livery) = self.seat_opening(seat, &entries);
        // Decided by what the team **declares**, not by what is left after its locked skins are
        // cut: a fresh profile's list is empty, and that read as the variant axis, which offered
        // a locked Concept hull until the first skin unlocked.
        let axis = if self.shell.as_ref().is_some_and(|shell| {
            let team = shell.team_details.iter().find(|team| team.id == team_id);
            oag_raceplay::ship_select::livery_row::skin_row(shell.title, team)
        }) {
            LiveryAxis::Skin
        } else {
            LiveryAxis::Variant
        };
        // A profile that has not picked a model opens on the title's own
        // fresh-profile row - `Race::opening_variant`.
        let livery = match (seat_livery, seat, axis) {
            (Some(picked), _, _) => picked,
            (None, 0, LiveryAxis::Skin) => self.settings.race.skin.clone(),
            (None, _, LiveryAxis::Skin) => String::new(),
            (None, _, LiveryAxis::Variant) if self.picks_for_a_room() => {
                self.room_race().opening_variant(title).to_string()
            }
            (None, _, LiveryAxis::Variant) => self.settings.race.opening_variant(title).to_string(),
        };
        // Each team's own description for `Team Help`, worded: `TeamSelection_Update` writes the
        // overlay's `Team Ship Help` from the selected team's `HelpText` on every change, so a
        // team that authors none (every PS2 team) writes an empty string and the paragraph is
        // blank (`docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`, "`Team Ship Help` is
        // set per team", and the PS2's `0x001bd368`).
        // Each team's footer description (Pure's `Text->Team Selection->Team->Feisar`), typed
        // while it is selected.
        let descriptions = entries
            .iter()
            .map(|entry| {
                let team = shell.team_details.iter().find(|team| team.id == entry.id);
                team.map_or_else(
                    || vec![entry.id.as_str()],
                    |team| team.string_ids().collect(),
                )
                .into_iter()
                .filter_map(|id| picker::description_key(&layout, id))
                .find_map(|key| shell.strings.get(&key))
                .unwrap_or_default()
                .to_string()
            })
            .collect();
        let help_texts = entries
            .iter()
            .map(|entry| {
                Some(
                    shell
                        .team_details
                        .iter()
                        .find(|team| team.id == entry.id)
                        .and_then(|team| team.help_text.as_deref())
                        .and_then(|id| shell.strings.get(id))
                        .map(str::to_string)
                        .unwrap_or_default(),
                )
            })
            .collect();
        let model = Picker::new(
            Kind::Ship,
            entries,
            Some(team_id.as_str()),
            Some(livery.as_str()),
        )
        .with_help_texts(help_texts)
        .with_descriptions(descriptions)
        .with_fixed_livery(|team| {
            oag_raceplay::ship_select::livery_row::fixed_row(
                title,
                team,
                mode,
                &crate::player_pictures::listed(title, team, (mode, None)),
            )
        });
        // HD's screen lays the teams out across - see
        // `Picker::with_entries_across`.
        let model = if layout.hd.is_some() {
            model.with_entries_across()
        } else {
            model
        };
        Some(ShipScreen {
            model,
            sources,
            layout,
            axis,
        })
    }

    /// The three info rows for a circuit: distance, lap record, race
    /// record. The records come off this build's own store, keyed the way
    /// the RECORDS page keys them, and an unset one draws the title's own empty
    /// value (`oag_title::FrontEnd::track_record_empty`). The distance is read
    /// off the circuit's file on a worker (`spawn_distance_worker`), so until it
    /// lands the row holds a dash.
    fn track_info(
        &self,
        title: &str,
        track: &catalogue::Track,
        mode: oag_race::Mode,
    ) -> [String; 3] {
        let key = oag_records::Key::new(
            title,
            Some(&track.entry_name()),
            mode.name(),
            self.pending_race().class.trim(),
        );
        let record = self.records.get(&key);
        // HD's screen has no record rows in this slot: its two info rows
        // are the length and the race distance, both filled once the
        // circuit is measured, so they hold the dash until then.
        if self.shell.as_ref().is_some_and(|shell| {
            shell
                .track_select
                .as_ref()
                .is_some_and(|l| l.hd_track.is_some())
        }) {
            return ["-".into(), "-".into(), "-".into()];
        }
        let zone_panel = self
            .shell
            .as_ref()
            .and_then(|shell| shell.title.front_end)
            .is_some_and(|front_end| !front_end.track_zone_labels.is_empty());
        if mode == oag_race::Mode::Zone && zone_panel {
            let [zones, score] =
                crate::scoreboard::zone_panel_rows(title, &track.entry_name(), &self.records);
            return ["-".to_string(), zones, score];
        }
        let empty = self
            .shell
            .as_ref()
            .and_then(|shell| shell.title.front_end)
            .map_or("-", |front_end| front_end.track_record_empty);
        [
            "-".to_string(),
            oag_ui_screens::records::record_time(record, false)
                .unwrap_or_else(|| empty.to_string()),
            oag_ui_screens::records::record_time(record, true).unwrap_or_else(|| empty.to_string()),
        ]
    }

    fn open_picker(
        &mut self,
        model: Picker,
        layout: picker::Layout,
        livery_axis: LiveryAxis,
        sources: Vec<PreviewSource>,
        distances: Option<Distances>,
        seat: Option<(usize, usize)>,
    ) -> bool {
        // The second seat of a page both people share is drawn beside the first.
        let partner = seat.is_some_and(|(index, _)| index == 1) && self.pair_layouts().is_some();
        let layout = self.seat_layout(layout, seat);
        // The ships on offer are the booted disc's. A campaign event on another disc's circuit
        // swapped `source` to it, so Ship Select reads the home source and not the menus'.
        let craft_source = (model.kind() == Kind::Ship)
            .then(|| {
                let home = self.run.as_ref()?.campaign_home.as_ref()?;
                let swapped = self.race_options.as_ref()?.source != home.source;
                swapped.then(|| home.source.clone())
            })
            .flatten();
        let menu = match &craft_source {
            None => self.menu_source().map(|(archives, _)| archives),
            // The campaign read opened the home disc for this.
            Some(home) => self
                .preps
                .home_archives
                .as_ref()
                .filter(|(source, _)| source == home)
                .map(|(_, archives)| Arc::clone(archives)),
        };
        let archives = match menu {
            Some(archives) => archives,
            None => {
                let Some(options) = self.race_options.as_ref() else {
                    return false;
                };
                let oag_source::dlc::Scan {
                    pulse: packs,
                    pure: pure_packs,
                    problems,
                    ..
                } = oag_source::dlc::packs_from_defaults(
                    &options.dlc,
                    &oag_source::cache::default_dlc_cache_dir(),
                );
                for problem in problems {
                    warn!("{problem}");
                }
                let source = craft_source.as_ref().unwrap_or(&options.source);
                match oag_source::title::open_source(source, packs, pure_packs) {
                    Ok(opened) => Arc::new(Mutex::new(opened.archives)),
                    Err(error) => {
                        warn!(
                            "cannot open {source} for the selection screen's previews: {error:#}"
                        );
                        return false;
                    }
                }
            }
        };
        let pending = self.pending_race();
        let base = self
            .shell
            .as_ref()
            .map(|shell| Arc::clone(&shell.sprites))
            .unwrap_or_default();
        let Some(previews) = self.picker_previews() else {
            return false;
        };
        // A later seat opens on another pick; the first's read is for the first.
        let opening = seat
            .is_none_or(|(index, _)| index == 0)
            .then(|| self.opening_reads.take(model.kind()))
            .flatten();
        if self.stack.menus().is_none() {
            return false;
        }
        let mut picker = PickerStage::new(
            model,
            layout,
            livery_axis,
            sources,
            archives,
            distances,
            self.anisotropy,
            base,
            previews,
            opening,
        );
        if let Some(shell) = &self.shell {
            picker.laps = picker
                .model
                .entries()
                .iter()
                .map(|entry| {
                    let class = pending.class.trim();
                    catalogue::race_laps_on(shell.title, &entry.id, pending.mode, class)
                })
                .collect();
        }
        picker.seat = seat;
        let offer = self.skin_offer(pending.mode);
        if let Some(shell) = &self.shell {
            let by = shell
                .strings
                .get_or_fallback("OAG_SKIN_BY", "Variant by %s");
            picker.credit_skins(by, &oag_livery::user_skin::published(), offer);
        }
        picker.refresh_preview(&self.gpu);
        picker.refresh_info();
        // The second seat's half joins the screen on top; any other picker takes the place of
        // the one on top, or is pushed over the menus.
        match (partner, self.stack.pickers_mut()) {
            (true, Some(open)) => open.partner = Some(Box::new(picker)),
            (true, None) => return false,
            (false, Some(open)) => {
                open.picker = picker;
                open.partner = None;
            }
            (false, None) => self.push_screen(Screen::Picker(Pickers {
                picker,
                partner: None,
            })),
        }
        true
    }

    /// One tick of an open picker: its input, and what came of it.
    pub(crate) fn tick_picker(&mut self, pointer: &oag_ui::pointer::Pointer) {
        // Help opens on the button the screen's own `Redirect` to its Help authors.
        let authored_help = self
            .stack
            .pickers()
            .and_then(|open| open.picker.layout.help.as_ref())
            .map_or(Button::Triangle, |help| help.button);
        let roles = self.roles_with_help(authored_help);
        let mode = self.race_mode();
        let offer = self.skin_offer(mode);
        // Nobody else in a room has the files.
        let own_skins = (!self.picks_for_a_room())
            .then(|| self.shell.as_ref()?.title.race.player_skins)
            .flatten();
        let Some((Screen::Picker(open), stage)) = self.stack.screen_and_menus_mut() else {
            return;
        };
        let picker = &mut open.picker;
        picker.model.set_roles(roles);
        picker
            .model
            .set_help_available(picker.layout.help.is_some());
        picker.refresh_info();
        let listing = picker.watch_skins(own_skins, offer);
        if listing.is_some() {
            picker.refresh_preview(&self.gpu);
        }
        picker.age_preview();
        picker.poll_preview(&self.gpu);
        // The craft's own controls: the pad's right stick, zoom button and left stick, read
        // before the list does so a held zoom button keeps the left stick from stepping it.
        picker.read_craft_pad(&mut self.controls);
        // A split-screen seat's screen reads its own device and no other.
        let mut events = match picker.seat {
            Some((seat, _)) => picker.model.update(&mut seat::page_input(
                self.split_lobby.as_ref(),
                seat,
                self.controls.device_presses(),
                roles.back,
            )),
            None => picker.model.update(self.controls.buttons_mut()),
        };
        events.extend(super::pointer::picker_pointer(open, stage, pointer));
        // The second seat of a shared page, on its own device.
        let mut partner_events = Vec::new();
        if let Some(partner) = open.partner.as_deref_mut() {
            partner.refresh_info();
            if let Some(listing) = &listing {
                partner.apply_skins(listing, offer);
                partner.refresh_preview(&self.gpu);
            }
            partner.age_preview();
            partner.poll_preview(&self.gpu);
            partner.model.set_roles(roles);
            let seat = partner.seat.map_or(1, |(seat, _)| seat);
            partner_events = partner.model.update(&mut seat::input(
                self.split_lobby.as_ref(),
                seat,
                self.controls.device_presses(),
            ));
            partner_events.extend(super::pointer::partner_pointer(partner, stage, pointer));
        }
        for event in events {
            self.handle_picker(event);
        }
        for event in partner_events {
            self.handle_partner(event);
        }
    }

    /// Whether the mode paints every craft itself, so only a player's picture is a pick.
    fn mode_paints_the_field(&self) -> bool {
        self.race_mode() == oag_race::Mode::Eliminator
            && self
                .shell
                .as_ref()
                .is_some_and(|shell| shell.title.race.eliminator_skin.is_some())
    }

    pub(crate) fn handle_picker(&mut self, event: Event) {
        let shared = self
            .stack
            .pickers()
            .is_some_and(|open| open.partner.is_some());
        // A shared page's cross and Back play their own sounds, only when they act.
        let own_sound = shared && matches!(event, Event::Confirmed | Event::Back);
        if own_sound && self.shared_button(false, event) {
            return;
        }
        self.play_navs(event.nav());
        // JOIN GAME's Ship Select (LAN or online) comes from the join row, not from a Track
        // Select, so BACK has no Track Select to return to either.
        let joining = self.lan_picking_ship() || self.online_picking_ship();
        let forced_skin = self.mode_paints_the_field();
        let Some(open) = self.stack.pickers_mut() else {
            return;
        };
        let picker = &mut open.picker;
        let kind = picker.model.kind();
        let layout_is_hd = picker.layout.hd.is_some();
        let pure_chain = self
            .shell
            .as_ref()
            .is_some_and(|shell| shell.title.campaign.flow.is_some());
        // A split-screen race box: Ship Select is one screen per seat.
        if let (Kind::Ship, Some((seat, count))) = (kind, picker.seat) {
            if shared && matches!(event, Event::Moved | Event::VariantChanged) {
                picker.refresh_preview(&self.gpu);
                return self.remember_shared_row(false);
            }
            match event {
                Event::Moved | Event::VariantChanged if seat > 0 => {
                    picker.refresh_preview(&self.gpu);
                    return;
                }
                Event::Confirmed => return self.confirm_seat(seat, count),
                Event::Back if seat > 0 => return self.back_seat(seat),
                _ => {}
            }
        }
        match (kind, event) {
            // The overlay is the model's own state and draws from it; nothing else follows.
            (_, Event::Help) => {}
            (Kind::Track, Event::Moved) => {
                if let Some(entry) = picker.model.selected() {
                    self.settings.race.track = entry.id.clone();
                }
                picker.refresh_preview(&self.gpu);
            }
            (Kind::Ship, Event::Moved) => {
                if let Some(entry) = picker.model.selected() {
                    let team = entry.id.clone();
                    let axis = picker.livery_axis;
                    let fixed = picker.model.fixed_livery();
                    picker.refresh_preview(&self.gpu);
                    self.settings.race.pick_team(&team);
                    let kept = picker.model.variant().map(|(id, _)| id.clone());
                    // A room shows the classic hull over a model this install lacks: a
                    // team step must not save that over the pick.
                    let shown_over_pick = self.picks_for_a_room()
                        && self.settings.race.variant_chosen
                        && self.room_race().variant != self.settings.race.variant;
                    livery::stepped(
                        &mut self.settings.race,
                        axis,
                        kept,
                        layout_is_hd,
                        fixed || shown_over_pick || forced_skin,
                    );
                    self.resupply_race_variant();
                }
            }
            (_, Event::VariantChanged) => {
                if let Some((id, _)) = picker.model.variant() {
                    let id = id.clone();
                    match picker.livery_axis {
                        LiveryAxis::Skin if forced_skin => {
                            livery::forced_pick(&mut self.settings.race, &id);
                        }
                        LiveryAxis::Skin => self.settings.race.skin = id,
                        LiveryAxis::Variant => {
                            self.settings.race.variant = id;
                            self.settings.race.variant_chosen = true;
                        }
                    }
                }
                picker.refresh_preview(&self.gpu);
            }
            (Kind::Track, Event::Confirmed) => {
                let chosen = picker.model.selected().map(|entry| entry.id.clone());
                self.pop_screen();
                if let Some(id) = chosen {
                    self.speak_name(Kind::Track, &id);
                }
                let skipped = self
                    .shell
                    .as_ref()
                    .is_some_and(|shell| skips_team_step(shell.title, self.race_mode()));
                // A network room's host picks in the room, like everybody else.
                if !skipped && !self.creating_a_room() && self.open_ship_picker() {
                    // The circuit is fixed; the load starts when Ship Select confirms.
                    self.start_read_ahead();
                } else {
                    self.launch_from_settings();
                }
            }
            (Kind::Ship, Event::Confirmed) => {
                let chosen = picker.model.selected().map(|entry| entry.id.clone());
                let fixed = picker.model.fixed_livery();
                let axis = picker.livery_axis;
                self.pop_screen();
                if let Some(id) = chosen {
                    // A confirmed team is a pick, the fresh-profile row included
                    // (`Race::open_team` only showed it).
                    self.settings.race.pick_team(&id);
                    self.speak_name(Kind::Ship, &id);
                }
                // Confirming what a room opened on picks no model for offline.
                if !self.picks_for_a_room() {
                    let fresh_row = self.has_fresh_variant();
                    livery::confirmed(&mut self.settings.race, axis, fixed, fresh_row);
                    self.benchmark.save_in_background(&self.settings);
                }
                // A campaign cell already built `self.race_options` in full
                // (`Session::launch_campaign_cell`) - `launch_from_settings`
                // would overwrite the cell's own track/mode/class with
                // whatever the RACE page's own settings happen to hold, so
                // a campaign launch takes its own tail instead, which copies
                // only the team this screen just picked.
                if self.launch_cell().is_some() {
                    self.launch_campaign_race();
                } else {
                    self.launch_from_settings();
                }
            }
            (Kind::Track, Event::Back) => {
                self.read_ahead = None;
                self.pop_screen();
                // Back on the RACE page: the multiplayer flow keeps its people there
                // (`Session::sync_multiplayer` ends it when the page is left), any other
                // race box has nothing to keep.
                if !self.multiplayer {
                    self.drop_split_lobby();
                }
            }
            (Kind::Ship, Event::Back) => {
                self.read_ahead = None;
                self.pop_screen();
                // Backing out of `Team Selection` on a campaign launch has
                // no `Track Select` to return to - a cell picks its own
                // track outright - so this reopens `Grid Selection` instead
                // and drops the abandoned cell rather than let it leak into
                // whatever race is launched next.
                // The run ends here, a Tournament cell's legs with it, or the RACE page's next
                // launch would run as that tournament's first leg.
                let run = self.end_run().unwrap_or_default();
                let difficulty = run.campaign_difficulty;
                // Wipeout HD/Fury's `TeamRedirectBack` authors no `goto`, so
                // its Back returns to the screen `Team Selection` came from:
                // `Cell Selection`, on the same cell and rung. Pulse keeps
                // its earlier `Grid Selection` - nothing measured there.
                let hd = layout_is_hd;
                if joining {
                    // The LAN or online step is dropped by its `sync_*` once the page shows.
                    return;
                }
                match run.campaign_cell {
                    Some(cell) if hd => self.reopen_cell_selection(&cell.name, difficulty, false),
                    // Pure's chain: Back is the screen before `Team Selection`,
                    // with the cursor on the event just left.
                    Some(cell) if pure_chain => self.reopen_pure_chain(&cell.name),
                    Some(_) => self.open_campaign(),
                    None => {
                        self.open_track_picker();
                    }
                }
            }
        }
    }
}

/// Where a team's Ship Select preview comes from: its front-end hull, `skins` its paints. The
/// screen and the menus' prefetch (`session::menu_source`) name it by this one rule.
pub(super) fn ship_source(
    title: &'static oag_title::Title,
    details: Option<&catalogue::Team>,
    team: &str,
    mode: oag_race::Mode,
    skins: Vec<(String, String)>,
    variants: &[(String, String)],
) -> PreviewSource {
    let join = title.race.team_variants_for(team).map(|v| v.join);
    let liveries = details
        .map(|details| {
            variants
                .iter()
                .filter_map(|(id, _)| {
                    crate::preview::variant::livery_folders(details, join, id)
                        .map(|folders| (id.clone(), folders))
                })
                .collect()
        })
        .unwrap_or_default();
    PreviewSource::Ship {
        liveries,
        location: details.map_or_else(
            || format!(r"Data\Ships\{team}"),
            |details| details.location.clone(),
        ),
        skins,
        join,
        hull_file: crate::preview::own_hull_file(title, mode),
        own_entry: crate::preview::own_craft_entry(title, team, mode).map(|entry| (entry, mode)),
        own_livery: details
            .and_then(|details| crate::preview::variant::own_craft_folders(title, details, mode)),
        race_hull: crate::preview::race_hull_entry(title, team, mode),
    }
}

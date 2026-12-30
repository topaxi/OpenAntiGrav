//! The RACE CAMPAIGN screens' disc read, made on a worker: the screen definitions, the grids
//! or Pure's event list, and their art (`docs/architecture/frame-thread-reads.md`).
//!
//! A press on the menus' row starts it and the screen opens on the frame it lands
//! ([`Session::request_campaign`]). A screen returned to (a race's end, a picker's Back) opens
//! at once ([`Session::open_campaign`]), on the read the last showing started ahead of it.

use std::path::PathBuf;

use log::warn;
use oag_thread::prepared::Prepared;
use oag_ui::language::StringTable;
use oag_ui::menu;

use super::Session;
use crate::app::stage::Stage;

/// What one read is of: a changed source, DLC set, mod campaign or language is another.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    source: String,
    dlc: Vec<PathBuf>,
    custom: Option<String>,
    language: Option<String>,
    editing: bool,
}

/// The read's inputs, all owned.
struct Inputs {
    key: Key,
    title: &'static oag_title::Title,
    strings: StringTable,
    entries: Option<String>,
    faces: oag_ui_screens::picker::FaceScales,
    grid: [f32; 2],
    sprites: std::sync::Arc<oag_hud::sprite::Sheet>,
    globals: Vec<(String, String)>,
    tracks: Vec<oag_raceplay::catalogue::Track>,
    /// Every circuit's stats file, Zone ones included, that a cell's launch reads.
    stats_entries: std::collections::BTreeSet<String>,
    custom: Option<crate::campaign::custom::Custom>,
    installed: std::sync::Arc<crate::campaign::custom::Installed>,
}

/// Each circuit's stats file (`stats.xml`, or `stats_reversed.xml` run backwards) by entry name,
/// for a cell's AI skill scale.
pub(crate) type TrackTimes =
    std::collections::BTreeMap<String, oag_tables::track_stats::TrackStats>;

/// What the read gives the screen.
pub(crate) enum Loaded {
    /// A grid campaign: its layouts and grids, the strings they are drawn with, and the medal
    /// art a mod campaign asks for.
    Grid {
        campaign: Box<crate::campaign::Campaign>,
        strings: StringTable,
        medal_art: oag_ui_screens::campaign::MedalArt,
        stats: Option<TrackTimes>,
        /// The booted disc's own archives, for a mod campaign whose events race another
        /// disc's circuits: Ship Select reads the home disc while the event's `source` is the
        /// other one.
        home: Option<(String, crate::app::picker_stage::SharedArchives)>,
    },
    /// Pure's chain, with the archives its art is read from as the cursor moves.
    Pure {
        campaign: Box<oag_raceplay::campaign::pure_list::PureCampaign>,
        flow: oag_tables::pure_flow::Flow,
        archives: Box<oag_assets::Archives>,
    },
    /// Nothing to show, said already.
    Nothing,
}

/// Opens `key`'s source with its DLC packs; `None` after saying why.
fn open(key: &Key) -> Option<oag_assets::Archives> {
    let oag_source::dlc::Scan {
        pulse: packs,
        pure: pure_packs,
        problems,
        ..
    } = oag_source::dlc::packs_from_defaults(&key.dlc, &oag_source::cache::default_dlc_cache_dir());
    for problem in problems {
        warn!("{problem}");
    }
    match oag_source::title::open_source(&key.source, packs, pure_packs) {
        Ok(opened) => Some(opened.archives),
        Err(error) => {
            warn!("cannot open {} for RACE CAMPAIGN: {error:#}", key.source);
            None
        }
    }
}

impl Inputs {
    fn read(self) -> Loaded {
        let begun = web_time::Instant::now();
        let loaded = self.read_screens();
        log::debug!("the campaign's screens read in {:.0?}", begun.elapsed());
        loaded
    }

    fn read_screens(self) -> Loaded {
        let Some(mut archives) = open(&self.key) else {
            return Loaded::Nothing;
        };
        if !self.key.editing && self.title.campaign.list_entry.is_some() {
            let loaded = oag_raceplay::campaign::pure_list::load(&mut archives, self.title)
                .and_then(|campaign| {
                    Ok((
                        campaign,
                        oag_raceplay::campaign::pure_list::load_flow(&mut archives, self.title)?,
                    ))
                });
            return match loaded {
                Ok((campaign, flow)) => Loaded::Pure {
                    campaign: Box::new(campaign),
                    flow,
                    archives: Box::new(archives),
                },
                Err(error) => {
                    warn!("{error:#} - SINGLE PLAYER has nothing to show");
                    Loaded::Nothing
                }
            };
        }
        // The cards share most of their textures.
        let mut archives = archives.memoising_reads();
        let mut strings = self.strings;
        // **HD/Fury only**: `Campaign Selection`'s own `ScreenTitle`/subtitle
        // idstrings (`FE_RC_SELECT`/`FE_CAMPSEL_MODES`) and its two entries'
        // own names (`FE_RC_FURY`/`FE_RC_HD`) are not in the language table
        // `shell.strings` already carries - that table is built off whichever
        // archive `Archives::read_name` resolves for `shell.entries`, and
        // (the same asymmetry `oag_ui::language::StringTable::get`'s own doc
        // records for the circuit names) only `DATA06`'s own copy of the
        // entries file carries any of the four ids at all, since all four
        // are new to the Fury-era screen. Overlaid here rather than
        // generally: merging the whole of `DATA06`'s copy into `strings`
        // risks silently changing an already-resolved id elsewhere on a
        // disagreement this pass has not audited, where this touches only
        // the four ids this screen needs. Shared with
        // `crate::capture::campaign_page`'s own `--menu-page
        // campaign-select` path through `crate::campaign::hd_selection_string_overlay`
        // so the two cannot resolve these ids differently.
        if self.title.campaign.selection_strings
            && let Some(entries_path) = self.entries.as_deref()
        {
            let overlay = crate::campaign::hd_selection_string_overlay(&mut archives, entries_path);
            if !overlay.is_empty() {
                strings.merge(overlay);
            }
        }
        if let Some(custom) = &self.custom {
            crate::campaign::custom::layer_words(
                &mut strings,
                &custom.words,
                self.key.language.as_deref(),
            );
        }
        let globals: Vec<(&str, &str)> = self
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        match crate::campaign::load(
            &mut archives,
            &strings,
            self.faces,
            self.grid,
            &self.sprites,
            &globals,
            self.title,
            &self.tracks,
        ) {
            Ok(mut campaign) => {
                let medal_art = crate::campaign::medal_art::apply(
                    &self.installed,
                    self.custom.as_ref(),
                    || crate::launcher::survey(&oag_source::source::candidates()),
                    &mut campaign.sprites,
                );
                let stats = read_stats(
                    &mut archives,
                    &self.key.source,
                    self.title,
                    &self.stats_entries,
                );
                let home = self
                    .custom
                    .as_ref()
                    .is_some_and(|custom| custom.other_discs(self.title).next().is_some())
                    .then(|| open(&self.key))
                    .flatten()
                    .map(|archives| {
                        (
                            self.key.source.clone(),
                            std::sync::Arc::new(std::sync::Mutex::new(archives)),
                        )
                    });
                Loaded::Grid {
                    home,
                    stats,
                    campaign: Box::new(campaign),
                    strings,
                    medal_art,
                }
            }
            Err(error) => {
                warn!("{error:#} - RACE CAMPAIGN has nothing to show");
                Loaded::Nothing
            }
        }
    }
}

/// The stats files `tracks` race against, one per circuit and direction.
fn stats_entries<'a>(
    tracks: impl Iterator<Item = &'a oag_raceplay::catalogue::Track>,
) -> std::collections::BTreeSet<String> {
    tracks
        .filter_map(|track| oag_raceplay::stats_entry(&track.entry_name()))
        .collect()
}

/// The record of `track` in `times`: its own direction's file.
pub(super) fn times_of<'a>(
    times: &'a TrackTimes,
    track: &oag_raceplay::catalogue::Track,
) -> Option<&'a oag_tables::track_stats::TrackStats> {
    times.get(&oag_raceplay::stats_entry(&track.entry_name())?)
}

/// Every circuit's stats file: out of the PSP titles' `FEData.wad`, or, on a title whose
/// campaign flies the original's own opponent (HD/Fury keeps each circuit's in its own
/// archives, `/data/environments/<dir>/stats.xml`, read through the same `%s\stats.xml`
/// format string; its cell branch is Pulse's, `AI_ResolveSkillScale` at `0x000babf8`,
/// `docs/ghidra/functions/ps3-hdfury-eu/ai-controls.md`), out of the archives. `None` where
/// the source has neither, so no cell there scales its AI. A circuit without a record, or with
/// one that will not parse, is left out: the original substitutes its default curve.
fn read_stats(
    archives: &mut oag_assets::Archives,
    source: &str,
    title: &'static oag_title::Title,
    entries: &std::collections::BTreeSet<String>,
) -> Option<TrackTimes> {
    let spec = super::campaign::fedata_spec(source);
    let mut fedata = oag_assets::Archive::open(&spec).ok();
    if fedata.is_none() && !title.race.original_opponent {
        return None;
    }
    Some(
        entries
            .iter()
            .filter_map(|entry| {
                let blob = match fedata.as_mut() {
                    Some(archive) => archive.read_name(entry).ok(),
                    None => archives.read_name(entry).ok(),
                }?;
                let stats = oag_tables::track_stats::from_blob(&blob).ok()?;
                Some((entry.clone(), stats))
            })
            .collect(),
    )
}

/// A read under way or landed, for one [`Key`].
pub(crate) struct Read {
    key: Key,
    read: Prepared<Loaded>,
}

impl Session {
    fn campaign_key(&self, editing: bool) -> Option<Key> {
        let options = self.race_options.as_ref()?;
        // A cross-disc event swapped `source` for the other disc; the screens are the home
        // one's, which the run keeps.
        let home = match self.stack.top() {
            Stage::Race(stage) => stage.run.campaign_home.as_ref(),
            _ => None,
        };
        Some(Key {
            source: home.map_or_else(|| options.source.clone(), |home| home.source.clone()),
            dlc: options.dlc.clone(),
            custom: self.custom_campaign.clone(),
            language: self.settings.language.clone(),
            editing,
        })
    }

    fn campaign_inputs(&self, key: Key) -> Option<Inputs> {
        let shell = self.shell.as_ref()?;
        let faces = oag_ui_screens::picker::FaceScales {
            default: shell.menu_font.as_ref().map_or(
                oag_ui_screens::picker::FaceScales::default().default,
                |menu| shell.font.line_height / menu.line_height,
            ),
            small_role: shell.menu_skin.small_font,
            ..oag_ui_screens::picker::FaceScales::default()
        };
        Some(Inputs {
            title: shell.title,
            strings: shell.strings.clone(),
            entries: shell.entries.clone(),
            faces,
            grid: [shell.space.size.0, shell.space.size.1],
            sprites: std::sync::Arc::clone(&shell.sprites),
            globals: shell
                .globals
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            tracks: shell
                .tracks
                .iter()
                .map(|(track, _)| track.clone())
                .collect(),
            stats_entries: stats_entries(
                shell
                    .tracks
                    .iter()
                    .chain(&shell.zone_tracks)
                    .map(|(track, _)| track),
            ),
            custom: key
                .custom
                .as_ref()
                .and_then(|name| shell.custom_campaigns.get(name))
                .cloned(),
            installed: std::sync::Arc::clone(&shell.custom_campaigns),
            key,
        })
    }

    /// The read for `key`: the one under way or landed, else a new one.
    fn campaign_read(&mut self, key: Key) -> Option<&mut Read> {
        if self
            .preps
            .campaign
            .as_ref()
            .is_none_or(|held| held.key != key)
        {
            let inputs = self.campaign_inputs(key.clone())?;
            self.preps.campaign = Some(Read {
                key,
                // wgpu's web types are not `Send`: the read is made in place there.
                #[cfg(not(target_arch = "wasm32"))]
                read: Prepared::spawn("campaign-read", move || inputs.read()),
                #[cfg(target_arch = "wasm32")]
                read: Prepared::ready("campaign-read", inputs.read()),
            });
        }
        self.preps.campaign.as_mut()
    }

    /// Starts the read a press on RACE CAMPAIGN will take, while a page with that row is up.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn read_campaign_ahead(&mut self) {
        let Stage::Menu(stage) = self.stack.top() else {
            return;
        };
        let offered = stage.menu.page().entries.iter().any(|entry| {
            matches!(
                entry,
                menu::Entry::Run {
                    action: menu::Action::OpenCampaign,
                    ..
                }
            )
        });
        // A front end being read again would make this read of the one it replaces.
        if !offered || self.preps.rereading_menus() {
            return;
        }
        if let Some(key) = self.campaign_key(false).map(|key| Key {
            custom: None,
            ..key
        }) {
            let _started = self.campaign_read(key);
        }
    }

    /// Starts the read RETURN TO GRID will take, once the campaign race on screen has finished:
    /// the one made at the screens' last showing was dropped as the race loaded, so no race
    /// holds a second copy of the screens' sheet.
    pub(crate) fn prepare_campaign_return(&mut self) {
        let campaign_race = matches!(
            self.stack.top(),
            Stage::Race(stage) if stage.run.campaign_cell.is_some()
        );
        if campaign_race && let Some(key) = self.campaign_key(false) {
            let _started = self.campaign_read(key);
        }
    }

    /// The menus' RACE CAMPAIGN (and NEW CAMPAIGN, `editing`) press: opens the screens at once
    /// when their read is in, else on the frame it lands.
    pub(crate) fn request_campaign(&mut self, editing: bool) {
        let Some(key) = self.campaign_key(editing) else {
            warn!("no source chosen yet - RACE CAMPAIGN cannot be shown");
            return;
        };
        let Some(read) = self.campaign_read(key) else {
            return;
        };
        let landed = read.read.wait_within(super::preps::PRESS_WAIT);
        self.preps.campaign_wanted = Some(editing);
        if landed {
            self.poll_campaign_read();
        }
    }

    /// Opens a pressed-for campaign screen once its read is in, unless the player has moved on.
    pub(crate) fn poll_campaign_read(&mut self) {
        let Some(editing) = self.preps.campaign_wanted else {
            return;
        };
        if !self
            .preps
            .campaign
            .as_ref()
            .is_some_and(|held| held.read.is_ready())
        {
            return;
        }
        self.preps.campaign_wanted = None;
        if self.stack.menus().is_some() && self.stack.screen_mut().is_none() {
            self.open_campaign_screens(editing);
        }
    }

    /// [`Self::open_campaign`], or the campaign editor over the same screens. Takes the read
    /// made ahead, waiting for it where it is not in yet, and starts the next one.
    pub(super) fn open_campaign_screens(&mut self, editing: bool) {
        self.preps.campaign_wanted = None;
        let Some(key) = self.campaign_key(editing) else {
            warn!("no source chosen yet - RACE CAMPAIGN cannot be shown");
            return;
        };
        if self.campaign_read(key.clone()).is_none() {
            return;
        }
        let Some(loaded) = self
            .preps
            .campaign
            .take()
            .and_then(|mut held| held.read.take())
        else {
            return;
        };
        let again = !matches!(loaded, Loaded::Nothing);
        self.show_campaign(loaded, editing);
        if again {
            // The next opening, a return from a race or a picker, is ready when it comes.
            let _started = self.campaign_read(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{read_stats, stats_entries, times_of};

    #[test]
    #[ignore = "needs data/images/pulse-psp-usa.chd"]
    fn a_reversed_circuit_reads_its_own_stats_file() {
        let Some(path) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
            return;
        };
        let source = path.display().to_string();
        let mut archives = oag_pulse::open(&source).expect("open as Pulse");
        let title = &oag_pulse::TITLE;
        let documents =
            oag_raceplay::catalogue::documents(&mut archives, &[title.plugin_definition]);
        let tracks = oag_raceplay::catalogue::all_tracks(&documents);
        let reversed = tracks
            .iter()
            .find(|track| track.reversed)
            .expect("Pulse ships reversed circuits");
        let forward = tracks
            .iter()
            .find(|track| !track.reversed && track.location == reversed.location)
            .expect("and their forward ones");
        let times = read_stats(
            &mut archives,
            &source,
            title,
            &stats_entries([forward, reversed].into_iter()),
        )
        .expect("the PSP disc has stats");
        let curves = |track| times_of(&times, track).expect("a record").skill_scale;
        assert_ne!(curves(reversed), curves(forward));
    }
}

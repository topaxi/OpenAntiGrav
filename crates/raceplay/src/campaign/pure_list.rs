//! Wipeout Pure's campaign as the rows of a list: what the profile holds
//! against what `oag_tables::pure_campaign` reads off the disc.
//!
//! Pure's campaign is not a grid. Its events are every tournament, every
//! circuit raced and timed, and every Zone circuit, for the class being
//! played; the disc authors their circuits and gates, and the executable's
//! medal law (`docs/formats/pure-campaign.md`) turns the disc's figures into
//! the targets each event's [`oag_tables::race_campaign::Cell`] carries. A cell
//! launches through the same path a Pulse or HD cell does
//! (`Session::launch_campaign_cell`) and records its medal into the same
//! `[[campaign]]` table (`Store::record_campaign`), keyed on its
//! [`Event::name`].
//!
//! The medal total `MedalCount` reads counts stored golds, one per event and
//! class (`Profile_CountGolds`, `0x088b25e0`, `docs/formats/pure-campaign.md`,
//! "`MedalCount` counts golds"); silver and bronze do not count, and a replay
//! cannot raise it.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_campaign::{
    self, ClassRef, Definition, Event, MedalWanted, Progress, Stats, TrackKind,
};
use oag_tables::race_campaign::Medal;
use oag_ui::language::StringTable;

use super::unlock::Lock;

/// The disc's campaign data for one title, read once.
#[derive(Debug, Clone)]
pub struct PureCampaign {
    /// `Definition.xml`.
    pub definition: Definition,
    /// Each circuit's `stats.xml` figures by `PI_Track` name; a circuit whose
    /// file will not read has none, and so no time trial or Zone event.
    pub stats: BTreeMap<String, Stats>,
}

/// Reads the campaign off `archives`.
///
/// # Errors
///
/// A title with no list campaign, or a `Definition.xml` that will not read.
/// A single circuit's `stats.xml` that will not read is logged and skipped.
pub fn load(archives: &mut oag_assets::Archives, title: &oag_title::Title) -> Result<PureCampaign> {
    let entry = title
        .campaign
        .list_entry
        .with_context(|| format!("{} authors no list campaign", title.name))?;
    let blob = archives
        .read_name(entry)
        .with_context(|| format!("reading {entry}"))?;
    let mut definition = pure_campaign::parse(&oag_tables::fexml::text(&blob)?)
        .with_context(|| format!("reading {entry}"))?;
    // A mounted pack declares its circuits, leagues, tournaments and teams as a fragment of the
    // same file, and the chain lists them as the original does.
    for manifest in &archives.manifests {
        match pure_campaign::parse(manifest) {
            Ok(pack) => definition.extend_with(pack),
            Err(error) => log::warn!("{error:#} - that pack adds nothing to SINGLE PLAYER"),
        }
    }
    let mut stats = BTreeMap::new();
    for track in &definition.tracks {
        let file = format!(r"{}\{}", track.location, pure_campaign::STATS_FILE);
        let read = archives
            .read_name(&file)
            .map_err(anyhow::Error::from)
            .and_then(|blob| {
                Ok(pure_campaign::parse_stats(&oag_tables::fexml::text(
                    &blob,
                )?)?)
            });
        match read {
            Ok(figures) => {
                stats.insert(track.name.clone(), figures);
            }
            Err(error) => log::warn!("{file}: {error:#} - {} has no medal figures", track.name),
        }
    }
    Ok(PureCampaign { definition, stats })
}

/// Reads the SINGLE PLAYER chain's screens off `archives`.
///
/// # Errors
///
/// A title with no chain, or a file that will not read as one.
pub fn load_flow(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
) -> Result<oag_tables::pure_flow::Flow> {
    let files = title
        .campaign
        .flow
        .with_context(|| format!("{} authors no SINGLE PLAYER chain", title.name))?;
    let mut text = |entry: &str| -> Result<String> {
        let blob = archives
            .read_name(entry)
            .with_context(|| format!("reading {entry}"))?;
        Ok(oag_tables::fexml::text(&blob)?)
    };
    let skin = text(files.skin)?;
    let selection = text(files.selection)?;
    oag_tables::pure_flow::parse(&skin, &selection)
        .with_context(|| format!("reading {} and {}", files.skin, files.selection))
}

impl PureCampaign {
    /// The archive entry a `Classic` or `Race` circuit's geometry is read from.
    #[must_use]
    pub fn track_entry(&self, name: &str) -> Option<String> {
        self.definition
            .tracks
            .iter()
            .find(|track| track.name == name && track.kind != TrackKind::Zone)
            .map(|track| format!(r"{}\track.vex", track.location))
    }

    /// Whether the circuit `name` (a `PI_Track`) is opened at `class`: its own rows and its
    /// leagues', as the chain's Track Selection reads them. A circuit the definition does not
    /// declare (a mod's own) is never held back.
    #[must_use]
    pub fn circuit_open(
        &self,
        name: &str,
        class: PureClass,
        medal_of: &dyn Fn(&str) -> Option<Medal>,
    ) -> bool {
        self.circuit_lock(name, class, medal_of).is_none()
    }

    /// What [`Self::circuit_open`] still lacks: the unmet gold count that asks the most (a
    /// circuit's own row covers its league's), else the first unmet row.
    #[must_use]
    pub fn circuit_lock(
        &self,
        name: &str,
        class: PureClass,
        medal_of: &dyn Fn(&str) -> Option<Medal>,
    ) -> Option<Lock> {
        let progress = Progress {
            class: class.title(),
            medal_count: self.medal_count(medal_of),
            medal_of,
        };
        let unmet: Vec<_> = self
            .definition
            .circuit_unlocks(name)
            .into_iter()
            .filter(|row| !row.met(&progress))
            .collect();
        if let Some(golds) = unmet.iter().filter_map(|row| row.medal_count).max() {
            return Some(Lock::Golds(golds));
        }
        let row = unmet.first()?;
        let wanted = row.medal.unwrap_or(MedalWanted::Any);
        Some(match (&row.tournament, &row.track) {
            (Some(tournament), _) => Lock::Tournament {
                tournament: tournament.clone(),
                class: match &row.class {
                    Some(ClassRef::Named(named)) => PureClass::ALL
                        .into_iter()
                        .find(|c| c.title().eq_ignore_ascii_case(named))
                        .unwrap_or(class)
                        .title(),
                    _ => class.title(),
                },
            },
            (None, Some(track)) => Lock::Circuit {
                track: track.clone(),
                medal: wanted,
            },
            (None, None) => Lock::Other,
        })
    }

    /// Every event of one class, in list order.
    #[must_use]
    pub fn events(&self, class: PureClass) -> Vec<Event> {
        pure_campaign::events(&self.definition, &self.stats, class)
    }

    /// The event a stored name stands for, in any class: a medal event off the
    /// disc, or a Free Play race.
    #[must_use]
    pub fn event_named(&self, name: &str) -> Option<Event> {
        if let Some((track, class)) = pure_campaign::free_play_parts(name) {
            return Some(pure_campaign::free_play_event(track, class));
        }
        PureClass::ALL
            .iter()
            .flat_map(|class| self.events(*class))
            .find(|event| event.name == name)
    }

    /// How many golds the profile holds: each event's best, once, over every
    /// class and Zone.
    #[must_use]
    pub fn medal_count(&self, medal_of: &dyn Fn(&str) -> Option<Medal>) -> u32 {
        let names: BTreeSet<String> = PureClass::ALL
            .into_iter()
            .flat_map(|class| self.events(class))
            .map(|event| event.name)
            .collect();
        u32::try_from(
            names
                .iter()
                .filter(|name| medal_of(name) == Some(Medal::Gold))
                .count(),
        )
        .unwrap_or(u32::MAX)
    }
}

/// The words the list says that the disc's string table does not.
#[derive(Debug, Clone, Default)]
pub struct Words {
    /// The three tiers.
    pub gold: String,
    /// See [`Self::gold`].
    pub silver: String,
    /// See [`Self::gold`].
    pub bronze: String,
}

impl Words {
    pub fn medal(&self, medal: Medal) -> &str {
        match medal {
            Medal::Gold => &self.gold,
            Medal::Silver => &self.silver,
            _ => &self.bronze,
        }
    }
}

/// What the list needs to say a name: the disc's own text for a circuit,
/// tournament, class or mode, falling back to the name itself.
#[expect(
    missing_debug_implementations,
    reason = "holds lookup closures, which have no Debug"
)]
pub struct Names<'a> {
    /// A `PI_Track`, `PI_Tournament` or class name to the player's language.
    pub name_of: &'a dyn Fn(&str) -> String,
    /// Our own words.
    pub words: &'a Words,
    /// The disc's description of a row, from its screen's authored name, the
    /// item the screen picks and the row's own name; empty where it has none.
    pub describe: &'a dyn Fn(&str, &str, &str) -> String,
}

/// The speed classes the profile may choose: every class under `--unlock-all` or a title that
/// gates none; else those a fresh profile offers, and each later class once the one before it
/// holds a medal (any tier) in the gate's tournament (`ClassSelection_Build`,
/// `docs/formats/pure-campaign.md`, "The class gate").
#[must_use]
pub fn classes_offered(
    gate: Option<oag_title::ClassGate>,
    unlock_all: bool,
    medal_of: &dyn Fn(&str) -> Option<Medal>,
) -> Vec<PureClass> {
    let Some(gate) = gate.filter(|_| !unlock_all) else {
        return PureClass::ALL.to_vec();
    };
    let mut offered: Vec<PureClass> = Vec::new();
    for class in PureClass::ALL {
        let starts = gate.at_start.contains(&class.title());
        let earned = offered.last().is_some_and(|before| {
            medal_of(&pure_campaign::tournament_event_name(
                gate.opened_by,
                before.title(),
            ))
            .is_some()
        });
        if starts || earned {
            offered.push(class);
        }
    }
    offered
}

/// The ids (the leaf of each ship directory) of the teams the profile has not
/// opened yet. Teams, like events, are gated by the disc's own `<Unlock>` rows
/// (`Zone` on a gold in each Zone circuit, `Medievil` on a medal total).
#[must_use]
pub fn locked_teams(
    campaign: &PureCampaign,
    medal_of: &dyn Fn(&str) -> Option<Medal>,
    class: &str,
) -> Vec<String> {
    let progress = Progress {
        class,
        medal_count: campaign.medal_count(medal_of),
        medal_of,
    };
    campaign
        .definition
        .teams
        .iter()
        .filter(|team| !pure_campaign::all_met(&team.unlocks, &progress))
        .filter_map(|team| team.location.rsplit('\\').next().map(str::to_string))
        .collect()
}

/// [`locked_teams`] for `title` read off `archives` and `records`: what the
/// live Team Selection and its `--menu-page` still both drop. Empty on a title
/// with no list campaign, under `--unlock-all`, or when the campaign will not
/// read (logged; nothing is gated rather than every team).
#[must_use]
pub fn locked_teams_on(
    title: &oag_title::Title,
    archives: &mut oag_assets::Archives,
    records: &oag_records::Store,
) -> Vec<String> {
    if title.campaign.list_entry.is_none() || crate::campaign::unlock::unlock_all() {
        return Vec::new();
    }
    match load(archives, title) {
        Ok(campaign) => locked_teams_of(&campaign, title, records),
        Err(error) => {
            log::warn!("{error:#} - no team is gated");
            Vec::new()
        }
    }
}

/// [`locked_teams_on`] over a campaign already read, against `records`.
#[must_use]
pub fn locked_teams_of(
    campaign: &PureCampaign,
    title: &oag_title::Title,
    records: &oag_records::Store,
) -> Vec<String> {
    if crate::campaign::unlock::unlock_all() {
        return Vec::new();
    }
    let medal_of = crate::campaign::unlock::campaign_medal_of(
        records,
        title.name,
        oag_tables::race_campaign::MedalTiers::standard(),
    );
    locked_teams(campaign, &medal_of, "")
}

/// What a session asks of a list campaign's disc data without reading it again: the campaign,
/// which gates the teams and says what a race opened, and the front end's root screens, which
/// carry `Show Unlocks Root`.
#[derive(Debug)]
pub struct PureDisc {
    pub campaign: PureCampaign,
    /// The front end's root file as expanded XML, `None` when it will not read.
    pub root_screens: Option<String>,
}

impl PureDisc {
    /// `None` (logged) for a title with no list campaign, or one that will not read.
    pub fn read(archives: &mut oag_assets::Archives, title: &oag_title::Title) -> Option<Self> {
        title.campaign.list_entry?;
        let campaign = load(archives, title)
            .map_err(|error| log::warn!("{error:#} - no team or circuit is gated"))
            .ok()?;
        let root_screens = title.front_end.and_then(|front_end| {
            let blob = archives.read_name(front_end.root).ok()?;
            oag_tables::fexml::text(&blob).ok()
        });
        Some(Self {
            campaign,
            root_screens,
        })
    }
}

/// Our own wording, each with the id `assets/ui/strings/english.toml` holds it
/// under and the literal it falls back to.
const WORDS: [(&str, &str); 3] = [
    ("OAG_MEDAL_GOLD", "GOLD"),
    ("OAG_MEDAL_SILVER", "SILVER"),
    ("OAG_MEDAL_BRONZE", "BRONZE"),
];

/// The words the chain says that the disc's string table does not, off
/// `strings` (the disc's table with the project's overlaid), so the live screens
/// and their stills draw the same words.
#[must_use]
pub fn wording(strings: &StringTable) -> Words {
    let say = |index: usize| {
        let (id, fallback) = WORDS[index];
        strings.get_or_fallback(id, fallback).to_string()
    };
    Words {
        gold: say(0),
        silver: say(1),
        bronze: say(2),
    }
}

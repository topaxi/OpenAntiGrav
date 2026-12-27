//! What a race opened on Wipeout Pure: the `Show Unlocks` reveal's list
//! (`docs/formats/pure-campaign.md`, "What the original reveals after a race").
//!
//! The original snapshots what is open when a race is set up
//! (`Unlocks_SnapshotBeforeRace`) and lists, when the race is left, every
//! definition whose gate newly passes, then the livery and class rewards a new
//! `Championship` medal earns. [`opened_since`] is that comparison over two
//! profiles' medals; the profile before the race is `Session::unlock_before`.

use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_campaign::{self, Progress, Unlock};
use oag_tables::race_campaign::Medal;
use oag_ui::language::StringTable;

use oag_raceplay::campaign::pure_list::PureCampaign;

/// What kind of thing opened, in the order the original lists them (its name
/// table: `Unlock League`, `Team`, `Tournament`, `Track`, then the rewards).
/// A billboard, music or skin entry is not read: [`PureCampaign`] holds no
/// such definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    League,
    Team,
    Tournament,
    Track,
    /// The Championship's Flash medal opens the liveries.
    Liveries,
    /// The class the player just raced opened this one.
    Class(PureClass),
}

/// One page of the reveal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    /// The definition's `name`; empty for the rewards, which name no definition.
    pub name: String,
}

/// The Championship's `opened_by` event at `class`.
fn championship_held(
    opened_by: &str,
    class: PureClass,
    medal_of: &dyn Fn(&str) -> Option<Medal>,
) -> bool {
    medal_of(&pure_campaign::tournament_event_name(
        opened_by,
        class.title(),
    ))
    .is_some()
}

/// Every definition of `campaign` that passes its own gate with `medal_of`, as
/// `(kind, name)`.
fn open_definitions(
    campaign: &PureCampaign,
    medal_of: &dyn Fn(&str) -> Option<Medal>,
    class: &str,
) -> Vec<(Kind, String)> {
    let progress = Progress {
        class,
        medal_count: campaign.medal_count(medal_of),
        medal_of,
    };
    let passes = |rows: &[Unlock]| pure_campaign::all_met(rows, &progress);
    let definition = &campaign.definition;
    let mut open = Vec::new();
    open.extend(
        definition
            .leagues
            .iter()
            .filter(|series| passes(&series.unlocks))
            .map(|series| (Kind::League, series.name.clone())),
    );
    open.extend(
        definition
            .teams
            .iter()
            .filter(|team| passes(&team.unlocks))
            .map(|team| (Kind::Team, team.name.clone())),
    );
    open.extend(
        definition
            .tournaments
            .iter()
            .filter(|series| passes(&series.unlocks))
            .map(|series| (Kind::Tournament, series.name.clone())),
    );
    open.extend(
        definition
            .tracks
            .iter()
            .filter(|track| passes(&track.unlocks))
            .map(|track| (Kind::Track, track.name.clone())),
    );
    open
}

/// What opened between two profiles' medals while `raced` was flown:
/// definitions first (by kind, then in the file's order), then the liveries,
/// then the next class. `opened_by` is the tournament whose medal opens a
/// class and the liveries (`oag_title::ClassGate::opened_by`).
#[must_use]
pub fn opened_since(
    campaign: &PureCampaign,
    before: &dyn Fn(&str) -> Option<Medal>,
    after: &dyn Fn(&str) -> Option<Medal>,
    raced: PureClass,
    opened_by: &str,
) -> Vec<Entry> {
    let was = open_definitions(campaign, before, raced.title());
    let mut entries: Vec<Entry> = open_definitions(campaign, after, raced.title())
        .into_iter()
        .filter(|row| !was.contains(row))
        .map(|(kind, name)| Entry { kind, name })
        .collect();
    let newly = |class: PureClass| {
        championship_held(opened_by, class, after) && !championship_held(opened_by, class, before)
    };
    if newly(PureClass::Flash) {
        entries.push(Entry {
            kind: Kind::Liveries,
            name: String::new(),
        });
    }
    // Venom names Flash, Flash names Rapier, Rapier names Phantom: the class
    // word `c` in 1..=3 opens the one after it, and Vector opens nothing.
    let raced_at = PureClass::ALL.iter().position(|class| *class == raced);
    if let Some(at @ 1..=3) = raced_at
        && newly(raced)
    {
        entries.push(Entry {
            kind: Kind::Class(PureClass::ALL[at + 1]),
            name: String::new(),
        });
    }
    entries
}

impl Entry {
    /// The string id the page is worded by (`Unlock League`, `Unlock Flash Class`).
    #[must_use]
    pub fn idstring(&self) -> String {
        match self.kind {
            Kind::League => "Unlock League".to_string(),
            Kind::Team => "Unlock Team".to_string(),
            Kind::Tournament => "Unlock Tournament".to_string(),
            Kind::Track => "Unlock Track".to_string(),
            Kind::Liveries => "Unlock Liveries".to_string(),
            Kind::Class(class) => format!("Unlock {} Class", class.title()),
        }
    }

    /// The page's words: the disc's own string, its `%s` the definition's name.
    #[must_use]
    pub fn words(&self, strings: &StringTable) -> String {
        let name = strings.get_or_id(&self.name);
        strings.get_or_id(&self.idstring()).replace("%s", name)
    }
}

#[cfg(test)]
mod tests;

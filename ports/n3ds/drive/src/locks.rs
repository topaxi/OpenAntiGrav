//! What a profile may pick on the RACE page: the desktop's own rules
//! (`oag_raceplay::campaign::unlock`), applied to what the data holds. A locked circuit,
//! class or team is absent, as on the desktop.
//!
//! A test build flies anything: it takes [`Locks::open`], and a race named in a test file
//! never passes through the page.

use oag_raceplay::campaign::pure_list;
use oag_raceplay::campaign::unlock::{Gate, Raced, class_open};
use oag_raceplay::catalogue::{self, Track};
use oag_raceplay::front::{Item, Offer, Pick};
use oag_records::Store;
use oag_title::Title;

#[derive(Debug, Clone)]
pub struct Locks {
    gate: Gate,
    title: &'static Title,
    /// The records' name for this campaign, the PSP's.
    records_title: String,
    /// The circuits of both of the CIRCUIT row's lists, for their `<Unlock>` rows.
    tracks: Vec<Track>,
}

impl Locks {
    /// Nothing is locked: a test build.
    #[must_use]
    pub fn open(title: &'static Title) -> Self {
        Self {
            gate: Gate::open(),
            title,
            records_title: String::new(),
            tracks: Vec::new(),
        }
    }

    /// `title`'s locks, read off the source at `source` (a disc, or a converted `disc/`).
    ///
    /// # Errors
    ///
    /// The source does not read, or its campaign does not: the page then offers nothing
    /// rather than everything.
    pub fn read(source: &str, title: &'static Title) -> Result<Self, String> {
        let mut archives =
            oag_assets::Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
        let documents = catalogue::documents(&mut archives, &[title.plugin_definition]);
        let mut tracks = catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds);
        let (zone, _) = catalogue::zone::tracks(
            |entry| archives.locate(entry).is_some(),
            title.race.zone,
            &documents,
        );
        tracks.extend(zone);
        if tracks.is_empty() {
            return Err("the disc's circuits will not read".into());
        }
        Ok(Self {
            gate: Gate::try_read(title, &mut archives)?,
            title,
            records_title: oag_records::campaign_title(title, oag_assets::Platform::Psp),
            tracks,
        })
    }

    /// `full` cut to what `records` has opened at `class`, or at the first open class where
    /// `class` is locked.
    ///
    /// # Errors
    ///
    /// The data holds no circuit, team or class the profile has opened.
    pub fn offer(&self, full: &Offer, records: &Store, class: &str) -> Result<Offer, String> {
        let mut offer = full.clone();
        offer
            .classes
            .retain(|item| class_open(self.title, records, &item.id));
        let class = offer
            .classes
            .iter()
            .find(|item| item.id.eq_ignore_ascii_case(class))
            .or_else(|| offer.classes.first())
            .map_or_else(String::new, |item| item.id.clone());
        let raced = Raced {
            mode: oag_race::Mode::default(),
            class: &class,
        };
        let open = |item: &Item| {
            self.tracks
                .iter()
                .find(|track| track.id == item.id)
                .is_none_or(|track| self.gate.offers(track, records, &self.records_title, raced))
        };
        offer.circuits.race.retain(|item| open(item));
        offer.circuits.zone.retain(|item| open(item));
        if let Some(disc) = self.gate.list() {
            let locked = pure_list::locked_teams_of(&disc.campaign, self.title, records);
            offer.teams.retain(|team| !locked.contains(&team.id));
        }
        if offer.circuits.race.is_empty() || offer.teams.is_empty() || offer.classes.is_empty() {
            return Err("the game data holds no circuit this profile has opened".into());
        }
        Ok(offer)
    }
}

/// `pick` with each of circuit, team and class that `offer` does not hold moved to the first
/// it does, as a kept pick that has become locked falls back.
#[must_use]
pub fn fitted(pick: &Pick, offer: &Offer) -> Pick {
    let held = |items: &[Item], wanted: &str| {
        items
            .iter()
            .find(|item| item.id.eq_ignore_ascii_case(wanted))
            .or_else(|| items.first())
            .map_or_else(|| wanted.to_string(), |item| item.id.clone())
    };
    Pick {
        circuit: held(offer.circuits.of(pick.mode()), &pick.circuit),
        team: held(&offer.teams, &pick.team),
        class: held(&offer.classes, &pick.class),
        ..pick.clone()
    }
}

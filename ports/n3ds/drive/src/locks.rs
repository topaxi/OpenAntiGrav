//! What a profile may pick on the RACE page: the desktop's own rules
//! (`oag_raceplay::campaign::unlock`), applied to what the data holds. A locked class or
//! team is absent and a locked circuit listed but never raced, as on the desktop. A test build turns every gate off with the
//! desktop's own switch (`set_unlock_all`, the ports' `unlockall`); a race named in a test
//! file never passes through the page.

use oag_raceplay::campaign::pure_list;
use oag_raceplay::campaign::unlock::{Gate, Raced, race_page_classes, retain_open_teams};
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
    /// `title`'s locks, read off the source at `source` (a disc, or a converted `disc/`).
    ///
    /// As on the desktop, a campaign that will not read locks no circuit; the second value
    /// says so, for the port's log.
    #[must_use]
    pub fn read(source: &str, title: &'static Title) -> (Self, Option<String>) {
        let (gate, tracks, warning) = match circuits_and_gate(source, title) {
            Ok((tracks, gate)) => (gate, tracks, None),
            Err(error) => (
                Gate::open(),
                Vec::new(),
                Some(format!("{error} - so no circuit is locked")),
            ),
        };
        let locks = Self {
            gate,
            title,
            records_title: oag_records::campaign_title(title, oag_assets::Platform::Psp),
            tracks,
        };
        (locks, warning)
    }

    /// The circuit gate and the records' name for its campaign, as Track Select asks them.
    #[must_use]
    pub fn circuit_gate(&self) -> (&Gate, &str) {
        (&self.gate, &self.records_title)
    }

    /// The circuits of `items` in their order, each with the row's own name.
    #[must_use]
    pub fn circuits(&self, items: &[Item]) -> Vec<(Track, String)> {
        items
            .iter()
            .filter_map(|item| {
                self.tracks
                    .iter()
                    .find(|track| track.entry_name().eq_ignore_ascii_case(&item.entry))
                    .map(|track| (track.clone(), item.label.clone()))
            })
            .collect()
    }

    /// `full` as `records` has it at `class`, or at the first open class where `class` is
    /// locked: classes and teams cut to the open ones, locked circuits kept and marked. Data
    /// may hold only locked circuits: see [`nothing_to_race`].
    #[must_use]
    pub fn offer(&self, full: &Offer, records: &Store, class: &str) -> Offer {
        let mut offer = full.clone();
        let open_classes = race_page_classes(self.title, records);
        offer.classes.retain(|item| {
            open_classes
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&item.id))
        });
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
        let lock = |item: &Item| {
            let track = self.tracks.iter().find(|track| track.id == item.id)?;
            self.gate
                .lock(track, records, &self.records_title, raced)
                .map(|lock| (item.id.clone(), lock))
        };
        offer.circuits.locked = offer.circuits.race.iter().filter_map(lock).collect();
        let zone: Vec<_> = offer.circuits.zone.iter().filter_map(lock).collect();
        for (id, lock) in zone {
            if offer.circuits.lock(&id).is_none() {
                offer.circuits.locked.push((id, lock));
            }
        }
        if let Some(disc) = self.gate.list() {
            let locked = pure_list::locked_teams_of(&disc.campaign, self.title, records);
            retain_open_teams(&mut offer.teams, &locked, |team| team.id.as_str());
        }
        offer
    }
}

/// Whether the RACE page has nothing it could start: the port then leaves RACEBOX out, as
/// for data with no circuit at all.
#[must_use]
pub fn nothing_to_race(offer: &Offer) -> bool {
    offer.circuits.open(oag_race::Mode::default()).next().is_none()
        || offer.teams.is_empty() || offer.classes.is_empty()
}

/// The log's line for [`nothing_to_race`].
pub const NOTHING_TO_RACE: &str =
    "RACEBOX is left out: the game data holds no circuit this profile has opened";

/// The circuits of both of the CIRCUIT row's lists, and the gate over them.
fn circuits_and_gate(source: &str, title: &'static Title) -> Result<(Vec<Track>, Gate), String> {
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
    Ok((tracks, Gate::try_read(title, &mut archives)?))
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
    let circuit = offer
        .circuits
        .open(pick.mode())
        .find(|item| item.id.eq_ignore_ascii_case(&pick.circuit))
        .or_else(|| offer.circuits.open(pick.mode()).next())
        .map_or_else(|| pick.circuit.clone(), |item| item.id.clone());
    Pick {
        circuit,
        team: held(&offer.teams, &pick.team),
        class: held(&offer.classes, &pick.class),
        ..pick.clone()
    }
}

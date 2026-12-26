//! The RACE page's locks over the disc: what a profile may pick, by the desktop's own gate.

use n3ds_drive::disc_offer;
use n3ds_drive::locks::{Locks, fitted};
use n3ds_drive::records::Records;
use oag_raceplay::campaign::unlock::{Gate, Raced};
use oag_raceplay::front::{Item, Offer, Pick};
use oag_records::copies::{Card, Slot};
use oag_records::{Difficulty, Medal, Store};
use oag_title::Title;

fn ids(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

fn disc(name: &str, title: &'static Title) -> Option<(Offer, Locks, String)> {
    let image = oag_testdata::image(name)?;
    let source = image.to_str().expect("a path").to_string();
    let offer = Offer::parse(&disc_offer::choices(&source, None).expect("choices")).expect("offer");
    let locks = Locks::read(&source, title).expect("the locks");
    Some((offer, locks, source))
}

/// What the desktop's own gate lists on Track Select.
fn desktop(source: &str, title: &'static Title, records: &Store) -> Vec<String> {
    let mut archives = oag_assets::Archives::open(source, title).expect("disc");
    let documents = oag_raceplay::catalogue::documents(&mut archives, &[title.plugin_definition]);
    let tracks = oag_raceplay::catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds);
    let campaign = oag_records::campaign_title(title, oag_assets::Platform::Psp);
    let raced = Raced {
        mode: oag_race::Mode::SingleRace,
        class: "venom",
    };
    Gate::read(title, &mut archives)
        .offered(&tracks, records, &campaign, raced)
        .into_iter()
        .map(|track| track.id)
        .collect()
}

/// A card holding `.0` as its records file, and nothing else.
struct OneFile(Option<Vec<u8>>);

impl Card for OneFile {
    fn read(&mut self, which: Slot) -> Result<Option<Vec<u8>>, String> {
        Ok(matches!(which, Slot::Main)
            .then(|| self.0.clone())
            .flatten())
    }

    fn write(&mut self, _: Slot, _: &[u8]) -> bool {
        false
    }

    fn set_aside(&mut self) -> bool {
        true
    }
}

/// Red if the page stops cutting the circuits, or cuts them by a rule of its own, or if a
/// medal stops opening the next grid's circuits.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_pulse_profile_is_offered_the_desktops_circuits() {
    let title = oag_pulse::TITLE;
    let Some((full, locks, source)) = disc("pulse-psp-eu.chd", title) else {
        return;
    };
    let mut records = Store::default();
    let shown = locks.offer(&full, &records, "VENOM").expect("fresh");
    assert_eq!(
        ids(&shown.circuits.race),
        ["16_Track", "03_Track", "18_Track"]
    );
    assert_eq!(ids(&shown.circuits.race), desktop(&source, title, &records));
    let zone = ids(&shown.circuits.zone);
    assert!(
        !zone.is_empty() && zone.iter().all(|id| ids(&shown.circuits.race).contains(id)),
        "{zone:?}"
    );
    assert_eq!(shown.teams.len(), full.teams.len());
    assert_eq!(shown.classes.len(), full.classes.len());

    let campaign = oag_records::campaign_title(title, oag_assets::Platform::Psp);
    // Grid 1 asks 12 points: four golds.
    let mut archives = oag_assets::Archives::open(&source, title).expect("disc");
    let grids = oag_raceplay::campaign::read_grids(
        &mut archives,
        oag_pulse::campaign::DEFINITION_ENTRY,
        title.campaign.grid_archive,
    )
    .expect("grids");
    for cell in grids[0].cells.iter().take(4) {
        records.record_campaign(
            &campaign,
            &cell.name,
            Some(Medal::Gold),
            Some(Difficulty::Medium),
        );
    }
    let shown = locks.offer(&full, &records, "VENOM").expect("medals");
    assert_eq!(ids(&shown.circuits.race), desktop(&source, title, &records));
    for opened in ["32_Track", "10_Track"] {
        assert!(ids(&shown.circuits.race).contains(&opened), "{opened}");
    }
    assert!(!ids(&shown.circuits.race).contains(&"19_Track"));

    let fresh = locks
        .offer(&full, &Store::default(), "VENOM")
        .expect("fresh");
    for held in [None, Some(b"not a records file".to_vec())] {
        let (read, _) = Records::open(&mut OneFile(held));
        let shown = locks.offer(&full, read.store(), "VENOM").expect("offer");
        assert_eq!(shown.circuits.race, fresh.circuits.race);
    }
    let kept = Pick {
        circuit: "07_Track".into(),
        ..full.first()
    };
    assert_eq!(fitted(&kept, &fresh).circuit, "16_Track");
}

/// Red if Pure's classes or teams stop being cut with its circuits.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_pure_profile_is_offered_vector_and_venom() {
    let title = oag_pure::TITLE;
    let Some((full, locks, source)) = disc("pure-psp-eu.chd", title) else {
        return;
    };
    let records = Store::default();
    let shown = locks.offer(&full, &records, "PHANTOM").expect("fresh");
    assert_eq!(ids(&shown.classes), ["VECTOR", "VENOM"]);
    assert_eq!(ids(&shown.circuits.race), desktop(&source, title, &records));
    assert_eq!(shown.circuits.race.len(), 4);
    let teams = ids(&shown.teams);
    assert_eq!(teams.len(), full.teams.len() - 2, "{teams:?}");
    assert!(
        !teams.contains(&"Zone") && !teams.contains(&"Medievil"),
        "{teams:?}"
    );
}

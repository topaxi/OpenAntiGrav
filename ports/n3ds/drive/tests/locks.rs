//! The RACE page's locks over the disc: what a profile may pick, by the desktop's own gate.

use n3ds_drive::disc_offer;
use n3ds_drive::locks::{Locks, fitted, nothing_to_race};
use n3ds_drive::menu::{SUPPORT, hide_racebox, tree};
use n3ds_drive::records::Records;
use oag_raceplay::campaign::unlock::{Gate, Lock, Raced};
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
    let (locks, unread) = Locks::read(&source, title);
    assert_eq!(unread, None, "the campaign must read, or nothing is locked");
    Some((offer, locks, source))
}

/// The circuits of `offer`'s list for a single race that START may race.
fn open(offer: &Offer) -> Vec<&str> {
    offer
        .circuits
        .open(oag_race::Mode::SingleRace)
        .map(|item| item.id.as_str())
        .collect()
}

/// What the desktop's own gate opens on Track Select.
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
    let shown = locks.offer(&full, &records, "VENOM");
    assert_eq!(full.circuits.race.len(), 24);
    assert_eq!(shown.circuits.race, full.circuits.race);
    assert_eq!(open(&shown), ["16_Track", "03_Track", "18_Track"]);
    assert_eq!(open(&shown), desktop(&source, title, &records));
    assert_eq!(
        shown.circuits.lock("32_Track"),
        Some(&Lock::Points {
            grid: "grid0".into(),
            points: 12
        })
    );
    let zone: Vec<_> = shown
        .circuits
        .open(oag_race::Mode::Zone)
        .map(|item| item.id.as_str())
        .collect();
    assert!(
        !zone.is_empty() && zone.iter().all(|id| open(&shown).contains(id)),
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
    let shown = locks.offer(&full, &records, "VENOM");
    assert_eq!(open(&shown), desktop(&source, title, &records));
    for opened in ["32_Track", "10_Track"] {
        assert!(open(&shown).contains(&opened), "{opened}");
    }
    assert!(!open(&shown).contains(&"19_Track"));

    let fresh = locks.offer(&full, &Store::default(), "VENOM");
    for held in [None, Some(b"not a records file".to_vec())] {
        let (read, _) = Records::open(&mut OneFile(held));
        let shown = locks.offer(&full, read.store(), "VENOM");
        assert_eq!(shown.circuits.locked, fresh.circuits.locked);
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
    let shown = locks.offer(&full, &records, "PHANTOM");
    assert_eq!(ids(&shown.classes), ["VECTOR", "VENOM"]);
    assert_eq!(shown.circuits.race, full.circuits.race);
    assert_eq!(open(&shown), desktop(&source, title, &records));
    assert_eq!(full.circuits.race.len(), 12);
    assert_eq!(open(&shown).len(), 4);
    let teams = ids(&shown.teams);
    assert_eq!(teams.len(), full.teams.len() - 2, "{teams:?}");
    assert!(
        !teams.contains(&"Zone") && !teams.contains(&"Medievil"),
        "{teams:?}"
    );
    // A pick kept from before falls back on all three rows.
    let kept = Pick {
        team: "Medievil".into(),
        class: "PHANTOM".into(),
        circuit: ids(&full.circuits.race)
            .into_iter()
            .find(|id| !open(&shown).contains(id))
            .expect("a locked circuit")
            .into(),
        ..full.first()
    };
    let fell = fitted(&kept, &shown);
    assert_eq!(fell.class, "VECTOR");
    assert_eq!(fell.team, shown.teams[0].id);
    assert_eq!(
        Some(&fell.circuit),
        shown.circuits.open(fell.mode()).next().map(|item| &item.id)
    );
}

/// Red if data whose campaign will not read starts locking, or refusing, where the desktop
/// only warns.
#[test]
fn a_source_that_will_not_read_locks_nothing_and_says_so() {
    let (locks, unread) = Locks::read("no/such/folder", oag_pulse::TITLE);
    assert!(unread.is_some_and(|line| line.ends_with("so no circuit is locked")));
    let named = |id: &str| Item {
        id: id.into(),
        label: id.into(),
        entry: String::new(),
    };
    let mut full = Offer::default();
    full.circuits.race = vec![named("07_Track")];
    full.teams = vec![named("Assegai")];
    full.classes = vec![named("VENOM")];
    let shown = locks.offer(&full, &Store::default(), "VENOM");
    assert_eq!(shown.circuits.race, full.circuits.race);
    assert!(!nothing_to_race(&shown));
}

/// Red if a page with nothing open keeps RACEBOX, or loses it while something is.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn racebox_is_left_out_where_nothing_is_open() {
    let title = oag_pulse::TITLE;
    let Some((full, locks, _)) = disc("pulse-psp-eu.chd", title) else {
        return;
    };
    let mut only_locked = full.clone();
    only_locked
        .circuits
        .race
        .retain(|item| item.id == "07_Track");
    only_locked.circuits.zone.clear();
    let strings = oag_ui::language::StringTable::default();
    let has_racebox = |offer: &Offer| {
        let mut definition = tree(SUPPORT, &strings, title).expect("tree");
        hide_racebox(&mut definition, title, SUPPORT, offer).expect("support");
        definition
            .pages
            .iter()
            .any(|page| page.row_with_id("racebox").is_some())
    };
    let records = Store::default();
    assert!(has_racebox(&locks.offer(&full, &records, "VENOM")));
    let shown = locks.offer(&only_locked, &records, "VENOM");
    assert!(nothing_to_race(&shown));
    assert!(!has_racebox(&shown));
}

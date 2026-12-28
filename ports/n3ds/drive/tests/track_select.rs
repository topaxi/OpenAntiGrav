//! `Track Creation` over the disc: the circuits the desktop's screen lists, and what each one
//! is read into.

use std::collections::BTreeSet;

use n3ds_drive::locks::Locks;
use n3ds_drive::track_select::{Opening, Outcome, TrackSelect};
use n3ds_drive::{Button, Input, disc_offer, menu::SUPPORT, shell};
use oag_race::Mode;
use oag_raceplay::campaign::unlock::{Gate, Raced};
use oag_raceplay::front::Offer;
use oag_records::{Difficulty, Medal, Store};

fn press(page: &mut TrackSelect, button: Button) -> Outcome {
    let mut input = Input::new();
    input.inject_press(button);
    page.update(&mut input)
}

/// Every circuit the desktop's Track Select lists, what its boot loads, and those its gate
/// opens.
fn desktop(source: &str, records: &Store, mode: Mode) -> (Vec<String>, Vec<String>) {
    let title = oag_pulse::TITLE;
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let documents = oag_raceplay::catalogue::documents(&mut archives, &[title.plugin_definition]);
    let tracks = if mode == Mode::Zone {
        oag_raceplay::catalogue::zone::tracks(
            |entry| archives.locate(entry).is_some(),
            title.race.zone,
            &documents,
        )
        .0
    } else {
        oag_raceplay::catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds)
            .into_iter()
            .filter(|track| archives.locate(&track.entry_name()).is_some())
            .collect()
    };
    let campaign = oag_records::campaign_title(title, oag_assets::Platform::Psp);
    let raced = Raced {
        mode,
        class: "venom",
    };
    let listed = tracks.iter().map(|track| track.id.clone()).collect();
    let open = Gate::read(title, &mut archives)
        .offered(&tracks, records, &campaign, raced)
        .into_iter()
        .map(|track| track.id)
        .collect();
    (listed, open)
}

/// Gold on every cell of every grid.
fn everything_earned(source: &str) -> Store {
    let title = oag_pulse::TITLE;
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let grids = oag_raceplay::campaign::read_grids(
        &mut archives,
        oag_pulse::campaign::DEFINITION_ENTRY,
        title.campaign.grid_archive,
    )
    .expect("grids");
    let campaign = oag_records::campaign_title(title, oag_assets::Platform::Psp);
    let mut records = Store::default();
    for cell in grids.iter().flat_map(|grid| &grid.cells) {
        records.record_campaign(
            &campaign,
            &cell.name,
            Some(Medal::Gold),
            Some(Difficulty::Medium),
        );
    }
    records
}

/// Red if the page lists other circuits than the desktop's or in another order, fresh or with
/// everything earned, if a press stops moving or picking, or if a listed circuit is not read
/// into its four stills, its outline and its length.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn the_page_lists_the_desktops_circuits_and_reads_each() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let (locks, unread) = Locks::read(source, title);
    assert_eq!(unread, None);
    let earned = everything_earned(source);
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let open = |records: &Store, mode: Mode, selected: &str| {
        TrackSelect::open(&Opening {
            source,
            title,
            layout: &front.layout,
            strings: &front.strings,
            records,
            locks: &locks,
            circuits: offer.circuits.of(mode),
            mode,
            class: "venom",
            selected,
        })
        .expect("the page")
        .0
    };

    for records in [&Store::default(), &earned] {
        for mode in [Mode::SingleRace, Mode::TimeTrial, Mode::Zone] {
            let mut page = open(records, mode, "");
            let (wanted, opened) = desktop(source, records, mode);
            assert_eq!(page.listed().collect::<Vec<_>>(), wanted, "{mode:?}");
            let mut seen = Vec::new();
            for _ in 0..wanted.len() {
                seen.push(page.selected().expect("a circuit").to_string());
                assert!(matches!(press(&mut page, Button::Down), Outcome::Stay));
            }
            assert_eq!(seen, wanted, "{mode:?}");
            assert_eq!(page.selected(), Some(wanted[0].as_str()), "wraps");
            assert!(matches!(press(&mut page, Button::Circle), Outcome::Back));
            let Outcome::Picked(picked) = press(&mut page, Button::Cross) else {
                panic!("Cross picks an open circuit");
            };
            assert_eq!(picked, wanted[0]);
            if let Some(locked) = wanted.iter().position(|id| !opened.contains(id)) {
                for _ in 0..locked {
                    press(&mut page, Button::Down);
                }
                assert_eq!(page.selected(), Some(wanted[locked].as_str()));
                assert!(
                    matches!(press(&mut page, Button::Cross), Outcome::Stay),
                    "a locked circuit is not picked"
                );
            }
        }
    }

    let fresh = open(&Store::default(), Mode::SingleRace, "07_Track");
    assert_eq!(
        fresh.selected(),
        Some("16_Track"),
        "a locked circuit is not stood on"
    );

    for mode in [Mode::SingleRace, Mode::Zone] {
        let mut page = open(&earned, mode, "");
        let circuits = page.listed().count();
        assert_eq!(circuits, offer.circuits.of(mode).len(), "{mode:?}");
        let mut outlines = BTreeSet::new();
        for _ in 0..circuits {
            while !page.wants_load() {
                page.update(&mut Input::new());
            }
            let lines = page.load(&mut archives, source);
            let id = page.selected().expect("a circuit").to_string();
            let cards = page.cards();
            assert_eq!(cards.cards.len(), 5, "{id}: {lines:?}");
            assert!(
                cards
                    .cards
                    .iter()
                    .all(|(_, card)| card.placed.y >= page.sheet().height),
                "{id}: a card stands on the sheet"
            );
            let outline = cards.outline.as_ref().expect("an outline");
            assert!(archives.read_name(&outline.entry).is_ok(), "{id}");
            outlines.insert(outline.pack.clone());
            assert!(
                !lines.iter().any(|line| line.contains("states no length")),
                "{id}: {lines:?}"
            );
            press(&mut page, Button::Down);
            assert!(page.outdated() && !page.wants_load());
        }
        assert_eq!(outlines.len(), circuits, "{mode:?}: two share an outline");
    }
}

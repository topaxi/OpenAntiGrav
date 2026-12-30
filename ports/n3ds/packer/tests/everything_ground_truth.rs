//! Everything a campaign can ask for is in what converting everything packs.

use n3ds_drive::menu::cell_choice;
use n3ds_packer::everything;
use oag_raceplay::campaign::{pure_list, read_grids};
use oag_raceplay::catalogue;
use oag_raceplay::front::{Offer, Pick};
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::race_campaign::Difficulty;
use oag_title::Title;

fn disc(name: &str) -> Option<(Offer, String)> {
    let image = oag_testdata::image(name)?;
    let source = image.to_str().expect("a path").to_string();
    let offer = everything(&source).expect("everything");
    Some((offer, source))
}

/// Every circuit id the packed set holds, on either list.
fn circuits(offer: &Offer) -> Vec<String> {
    offer
        .circuits
        .race
        .iter()
        .chain(&offer.circuits.zone)
        .map(|item| item.id.to_ascii_lowercase())
        .collect()
}

/// Every team and every circuit that the disc's definition gives an `<Unlock>` or a team row,
/// of whatever kind, is in the set.
fn holds_the_definitions(offer: &Offer, source: &str, title: &'static Title) -> Vec<String> {
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let documents = catalogue::documents(&mut archives, &[title.plugin_definition]);
    let have = circuits(offer);
    let mut missing = Vec::new();
    for team in documents.iter().flat_map(|xml| catalogue::teams(xml)) {
        if !offer.teams.iter().any(|item| item.id == team.id) {
            missing.push(format!("team {}", team.id));
        }
    }
    for kind in title.race.circuit_kinds {
        for track in catalogue::all_tracks_of_kinds(&documents, &[kind]) {
            if track.unlock_grid.is_some() && !have.contains(&track.id.to_ascii_lowercase()) {
                missing.push(format!("circuit {}", track.id));
            }
        }
    }
    missing
}

#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn every_grid_cell_of_pulse_is_in_everything() {
    let title = oag_pulse::TITLE;
    let Some((offer, source)) = disc("pulse-psp-eu.chd") else {
        return;
    };
    let mut archives = oag_assets::Archives::open(&source, title).expect("the disc");
    let grids = read_grids(
        &mut archives,
        oag_pulse::campaign::DEFINITION_ENTRY,
        title.campaign.grid_archive,
    )
    .expect("the grids");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());
    let mut missing = holds_the_definitions(&offer, &source, title);
    let mut cells = 0;
    for cell in grids.iter().flat_map(|grid| &grid.cells) {
        cells += 1;
        match cell_choice(&pick, &offer, cell, Difficulty::Medium) {
            Ok(choice) => {
                if !offer.modes.contains(&choice.mode) && choice.mode != oag_race::Mode::Tournament
                {
                    missing.push(format!("{}: mode {:?}", cell.name, choice.mode));
                }
                if choice.class != "Zone"
                    && !offer
                        .classes
                        .iter()
                        .any(|class| class.id.eq_ignore_ascii_case(&choice.class))
                {
                    missing.push(format!("{}: class {}", cell.name, choice.class));
                }
            }
            Err(why) => missing.push(why),
        }
    }
    assert!(cells > 100, "{cells} cells read");
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
#[ignore = "needs the Pure PSP disc image"]
fn every_league_event_of_pure_is_in_everything() {
    let title = oag_pure::TITLE;
    let Some((offer, source)) = disc("pure-psp-eu.chd") else {
        return;
    };
    let mut archives = oag_assets::Archives::open(&source, title).expect("the disc");
    let campaign = pure_list::load(&mut archives, title).expect("the campaign");
    let have = circuits(&offer);
    let mut missing = holds_the_definitions(&offer, &source, title);
    let events: Vec<_> = PureClass::ALL
        .into_iter()
        .flat_map(|class| campaign.events(class))
        .collect();
    assert!(events.len() > 100, "{} events read", events.len());
    for event in &events {
        let track = event.cell.track.iter().chain(&event.cell.tournament_tracks);
        for id in track {
            if !have.contains(&id.to_ascii_lowercase()) {
                missing.push(format!("{}: circuit {id}", event.name));
            }
        }
        if let Some(class) = event.class
            && !offer
                .classes
                .iter()
                .any(|item| item.id.eq_ignore_ascii_case(class.title()))
        {
            missing.push(format!("{}: class {}", event.name, class.title()));
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

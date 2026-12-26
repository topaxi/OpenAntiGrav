//! `RACE CAMPAIGN` driven by button presses over the disc: a cell reached, raced to a finish
//! and filed, its medal shown by the screens again.

use n3ds_drive::campaign::{Campaign, Outcome};
use n3ds_drive::field::Field;
use n3ds_drive::menu::{SUPPORT, cell_choice};
use n3ds_drive::records::Records;
use n3ds_drive::results::Board;
use n3ds_drive::{Button, Input, disc_offer, shell};
use oag_raceplay::front::{Offer, Pick};

fn press(campaign: &mut Campaign, button: Button) -> Outcome {
    let mut input = Input::new();
    input.inject_press(button);
    campaign.update(&mut input)
}

/// Red if a confirmed cell stops being raced as itself, or if the finish stops filing the cell's
/// row and the screens stop showing it.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_cell_raced_to_a_medal_is_shown_with_it_again() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, &title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());

    let mut records = Records::default();
    let (mut campaign, _) = Campaign::open(
        source,
        &title,
        &front.layout,
        &front.strings,
        records.store().clone(),
    )
    .expect("the campaign");
    press(&mut campaign, Button::Cross);
    let Outcome::Race { cell, difficulty } = press(&mut campaign, Button::Cross) else {
        panic!("the first cell races");
    };

    let choice = cell_choice(&pick, &offer, &cell, difficulty).expect("a race");
    let mut field = Field::load(source, &choice).expect("loads");
    assert_eq!(field.race.core.sim.world.mode(), choice.mode);
    let laps = cell.laps.expect("the first cell names its laps");
    assert_eq!(field.race.core.sim.world.laps_target(), Some(laps));
    let standing = &mut field.race.core.sim.world.ships[0].standing;
    standing.lap = laps + 1;
    standing.finish_tick = Some(oag_race::COUNTDOWN_TICKS + 1);
    standing.best_lap_ticks = Some(1);
    field.race.core.sim.world.primary_race_mut().finished = true;

    records.file(&mut field).expect("a file");
    let title_row = oag_records::campaign_title(&title, oag_assets::Platform::Psp);
    let filed = records
        .store()
        .campaign_medal(&title_row, &cell.name)
        .expect("the cell has its row");
    assert!(filed.best_medal.is_some(), "a one tick finish medals");

    let screens = front.end_race.as_ref().expect("the end-of-race screens");
    let mut board = Board::of(&field);
    let mut cross = |board: &mut Board| {
        let mut input = Input::new();
        input.inject_press(Button::Cross);
        board.press(&mut input, false)
    };
    let sprites = |src: &str| {
        front
            .placed
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, placed)| *placed)
    };
    let text = |board: &Board| {
        format!(
            "{:?}",
            board.list(screens, &front.skin, &front.frame, &front.strings, &sprites)
        )
    };
    let table = text(&board);
    cross(&mut board);
    for _ in 0..600 {
        board.press(&mut Input::new(), false);
    }
    let rewards = text(&board);
    assert_ne!(table, rewards);
    assert!(
        rewards.contains(front.strings.get_or_id("ER_LOY")),
        "the loyalty line: {rewards}"
    );
    cross(&mut board);
    assert!(
        text(&board).contains(front.strings.get_or_id("ER_RETURN_GRID")),
        "a cell's menu returns to the grid"
    );
    assert!(cross(&mut board).leave);

    campaign.refresh(records.store().clone());
    campaign.land_on(&cell.name);
    let Outcome::Race { cell: again, .. } = press(&mut campaign, Button::Cross) else {
        panic!("RETURN TO GRID lands on the cell");
    };
    assert_eq!(again.name, cell.name);

    // A cell the data folder cannot race shows its lock and starts nothing.
    assert_eq!(
        campaign.lock_unraceable(&|other| other.name != cell.name),
        1
    );
    campaign.land_on(&cell.name);
    assert!(matches!(press(&mut campaign, Button::Cross), Outcome::Stay));
}

/// Every Pulse cell but the Tournaments is one the data folder can race.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn every_cell_but_a_tournament_is_a_race_the_console_offers() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());
    let mut archives = oag_assets::Archives::open(source, &title).expect("the disc");
    let grids = oag_raceplay::campaign::read_grids(
        &mut archives,
        oag_pulse::campaign::DEFINITION_ENTRY,
        title.campaign.grid_archive,
    )
    .expect("grids");
    let (mut raced, mut tournaments, mut refused) = (0, 0, Vec::new());
    for grid in &grids {
        for cell in &grid.cells {
            match cell_choice(
                &pick,
                &offer,
                cell,
                oag_tables::race_campaign::Difficulty::Medium,
            ) {
                Ok(_) => raced += 1,
                Err(why) if why.contains("tournament") => tournaments += 1,
                Err(why) => refused.push(why),
            }
        }
    }
    println!(
        "{raced} raced, {tournaments} tournaments, {} refused",
        refused.len()
    );
    assert_eq!(refused, Vec::<String>::new());
    assert!(raced > 100, "{raced}");
}

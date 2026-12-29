//! `RACE CAMPAIGN` driven by button presses over the disc: a cell reached, raced to a finish
//! and filed, its medal shown by the screens again.

use n3ds_drive::campaign::{Campaign, Outcome};
use n3ds_drive::field::Field;
use n3ds_drive::luck::Dealer;
use n3ds_drive::menu::{SUPPORT, cell_choice, flown};
use n3ds_drive::records::Records;
use n3ds_drive::results::Board;
use n3ds_drive::{Button, Input, disc_offer, shell};
use oag_raceplay::campaign::filing::CellRun;
use oag_raceplay::front::{Offer, Pick};
use oag_tables::race_campaign::Difficulty;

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
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());

    let mut records = Records::default();
    let (mut campaign, _) = Campaign::open(
        source,
        title,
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
    let title_row = oag_records::campaign_title(title, oag_assets::Platform::Psp);
    let filed = records
        .store()
        .campaign_medal(&title_row, &cell.name)
        .expect("the cell has its row");
    assert!(filed.best_medal.is_some(), "a one tick finish medals");

    let screens = front.end_race.as_ref().expect("the end-of-race screens");
    let mut board = Board::of(&field);
    let cross = |board: &mut Board| {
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
    assert!(board.cup(screens).is_none(), "no medal over the table");
    cross(&mut board);
    let cup = board.cup(screens).expect("the medal earned");
    assert!(cup.entry.to_ascii_lowercase().ends_with("gold.vex"));
    assert!(screens.cups.data(&cup.entry).is_some(), "its file is held");
    board.advance(0.5);
    let turned = board.cup(screens).expect("the medal earned");
    assert_ne!(cup.place, turned.place, "it turns");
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
    assert!(board.cup(screens).is_none(), "no medal over the menu");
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

/// Every Pulse cell is one the data folder can race, and a Tournament's medal is judged on
/// the standings place by the rung's own targets.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn every_cell_is_a_race_the_console_offers() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let grids = oag_raceplay::campaign::read_grids(
        &mut archives,
        oag_pulse::campaign::DEFINITION_ENTRY,
        title.campaign.grid_archive,
    )
    .expect("grids");
    let field = Field::load(source, &Default::default()).expect("loads");
    let (mut raced, mut others, mut tournaments, mut refused) = (0, 0, 0, Vec::new());
    for cell in grids.iter().flat_map(|grid| &grid.cells) {
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let choice = match cell_choice(&pick, &offer, cell, difficulty) {
                Ok(choice) => choice,
                Err(why) => {
                    refused.push(why);
                    continue;
                }
            };
            raced += 1;
            let shown = flown(&pick, &offer, &choice);
            let circuits = offer.circuits.of(choice.mode);
            let drawn = circuits.iter().find(|c| c.id == shown.circuit);
            assert_eq!(
                drawn.map(|c| &c.entry),
                Some(&choice.track),
                "{}",
                cell.name
            );
            others += usize::from(shown.circuit != pick.circuit);
            let Some(run) = choice.cell.as_ref().and_then(|c| c.tournament.as_ref()) else {
                continue;
            };
            tournaments += 1;
            let raced_cell = &choice.cell.as_ref().expect("a cell").cell;
            assert_eq!(
                run.progress.leg_count() as usize,
                cell.tournament_tracks.len()
            );
            for rank in 1..=8 {
                let medal = field
                    .race
                    .core
                    .cell_observation(&CellRun {
                        cell: raced_cell,
                        difficulty,
                        title: "pulse",
                        counting: title.campaign.counting_modes,
                        tournament_rank: Some(rank),
                    })
                    .campaign_medal;
                let place = i64::from(rank);
                let expected = [
                    (raced_cell.gold, oag_records::Medal::Gold),
                    (raced_cell.silver, oag_records::Medal::Silver),
                    (raced_cell.bronze, oag_records::Medal::Bronze),
                ]
                .into_iter()
                .find(|&(target, _)| place <= target)
                .map(|(_, medal)| medal);
                assert_eq!(medal, expected, "{} {difficulty:?} place {rank}", cell.name);
            }
        }
    }
    println!(
        "{raced} races, {tournaments} tournament races, {} refused",
        refused.len()
    );
    assert_eq!(refused, Vec::<String>::new());
    assert_eq!(tournaments, 3 * 27);
    assert!(others > raced / 2, "most cells are off the picked circuit");
}

/// Red if a Tournament leg stops scoring, the next one loses the field, the standings or the
/// grid, or the medal is filed anywhere but on the last leg.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_tournament_is_raced_leg_by_leg_to_its_medal() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let grids = oag_raceplay::campaign::read_grids(
        &mut archives,
        oag_pulse::campaign::DEFINITION_ENTRY,
        title.campaign.grid_archive,
    )
    .expect("grids");
    let cell = grids
        .iter()
        .flat_map(|grid| &grid.cells)
        .find(|cell| cell.name == "grid1_1_1")
        .expect("the cell");
    let title_row = oag_records::campaign_title(title, oag_assets::Platform::Psp);
    let dealer = Dealer { fixed: false };
    let mut records = Records::default();
    let mut choice = cell_choice(&pick, &offer, cell, Difficulty::Medium).expect("a race");
    dealer.start(&mut choice, 1000);
    let legs = cell.tournament_tracks.len();
    let (mut teams, mut scale, mut seeds) = (None, None, Vec::new());
    for leg in 1..=legs {
        let mut field = Field::load(source, &choice).expect("loads");
        assert_eq!(
            *teams.get_or_insert_with(|| field.teams.clone()),
            field.teams
        );
        assert!(
            !seeds.contains(&choice.seed),
            "leg {leg} draws its own luck"
        );
        seeds.push(choice.seed);
        assert!(field.standings().is_none() && field.next_leg().is_none());
        if leg > 1 {
            field.tick(Default::default());
            let places = field.race.core.places();
            let run = choice.cell.as_ref().and_then(|c| c.tournament.as_ref());
            let order = run.expect("a tournament").progress.grid_order().to_vec();
            // The rivals on the standings' rows, the person behind them.
            for (row, &slot) in order.iter().chain([&0]).enumerate() {
                assert_eq!(
                    usize::from(places[usize::from(slot)]),
                    row + 1,
                    "leg {leg} grid"
                );
            }
        }
        let laps = field.race.core.sim.world.laps_target().expect("laps");
        let standing = &mut field.race.core.sim.world.ships[0].standing;
        standing.lap = laps + 1;
        standing.finish_tick = Some(oag_race::COUNTDOWN_TICKS + 1);
        standing.best_lap_ticks = Some(1);
        // The last slot crosses second, so the next grid is not slot order.
        let rival = &mut field.race.core.sim.world.ships[7].standing;
        rival.lap = laps + 1;
        rival.finish_tick = Some(oag_race::COUNTDOWN_TICKS + 2);
        field.race.core.sim.world.primary_race_mut().finished = true;
        field.tick(Default::default());
        let standings = field.standings().expect("the leg scored");
        assert_eq!(standings.leg_number() as usize, leg);
        assert_eq!(standings.points(0), 8 * leg as u32, "first place each leg");
        records.file(&mut field).expect("a file");
        let row = records.store().campaign_medal(&title_row, &cell.name);
        assert_eq!(row.and_then(|row| row.best_medal).is_some(), leg == legs);
        let next = field.next_leg();
        assert_eq!(next.is_some(), leg < legs);
        let Some(mut next) = next else { break };
        assert!(next.later_leg());
        let shown = flown(&pick, &offer, &next).circuit;
        let drawn = offer.circuits.of(next.mode).iter().find(|c| c.id == shown);
        assert_eq!(drawn.map(|c| &c.entry), Some(&next.track));
        dealer.again(&mut next, 1000 + leg as u64 * 1000);
        let carried = next.cell.as_ref().and_then(|c| c.tournament.as_ref());
        let carried = carried.expect("the run goes on");
        assert_eq!(
            *scale.get_or_insert(carried.skill_scale),
            carried.skill_scale
        );
        assert_eq!(next.track, carried.progress.current_track().expect("a leg"));
        choice = next;
    }
}

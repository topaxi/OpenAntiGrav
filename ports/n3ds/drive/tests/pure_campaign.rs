//! Pure's `SINGLE PLAYER` chain driven by button presses over the disc: an event reached,
//! raced to a finish and filed, its medal and what it opened still there once the records file
//! is read again.

use n3ds_drive::field::Field;
use n3ds_drive::menu::{SUPPORT, cell_choice, flown};
use n3ds_drive::pure_campaign::{Campaign, Look, Outcome};
use n3ds_drive::pure_results::Pages;
use n3ds_drive::pure_reveal::{Between, Reveals};
use n3ds_drive::records::Records;
use n3ds_drive::team_select::{Opening, TeamSelect};
use n3ds_drive::{Button, Input, disc_offer, shell};
use oag_raceplay::campaign::pure_list;
use oag_raceplay::front::{Offer, Pick};
use oag_source::extract;
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_campaign::{Event, free_play_event, is_free_play};
use oag_tables::race_campaign::Difficulty;
use oag_ui::frontend::Draw;
use oag_ui::menu::row_key;
use std::rc::Rc;

fn press(campaign: &mut Campaign, skin: &oag_ui::menu::Skin, button: Button) -> Outcome {
    let mut input = Input::new();
    input.inject_press(button);
    campaign.update(&mut input, skin)
}

/// Takes row 0 of each screen (`downs` moves down first) until an event is named.
fn walk(campaign: &mut Campaign, skin: &oag_ui::menu::Skin, downs: &[usize]) -> Event {
    for &down in downs {
        for _ in 0..down {
            press(campaign, skin, Button::Down);
        }
        if let Outcome::Start(event) = press(campaign, skin, Button::Cross) {
            return *event;
        }
    }
    panic!("no event after {downs:?}");
}

fn finish_first(field: &mut Field) {
    let laps = field.race.core.sim.world.laps_target().unwrap_or(0);
    let standing = &mut field.race.core.sim.world.ships[0].standing;
    standing.lap = laps + 1;
    standing.finish_tick = Some(oag_race::COUNTDOWN_TICKS + 1);
    standing.best_lap_ticks = Some(1);
    field.race.core.sim.world.primary_race_mut().finished = true;
}

/// Confirms through a finished race's pages: whether they end in `Next Race`, and whether a
/// cup was shown on the way.
fn flip(mut pages: Pages) -> (bool, bool) {
    let mut cup = false;
    for tick in (0..).step_by(200).take(12) {
        cup |= pages.cup(1_000_000 + tick).is_some();
        let mut input = Input::new();
        input.inject_press(Button::Cross);
        let chosen = pages.press(&mut input, false, 1_000_000 + tick);
        if chosen.next || chosen.leave || chosen.again {
            return (chosen.next, cup);
        }
    }
    panic!("the pages never ended");
}

/// Red if a confirmed event stops being raced as itself, if the finish stops filing the event's
/// row under the name the chain reads, or if the medal no longer opens what it gates once the
/// records file is read again.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_tournament_medal_opens_the_next_league_after_the_records_are_read_again() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());
    let skin = &front.skin;
    let leagues = |records: &Records| {
        let (mut campaign, _) = Campaign::open(
            source,
            title,
            &front.layout,
            &front.strings,
            records.store().clone(),
        )
        .expect("the chain");
        // Arcade, Vector: League Selection.
        press(&mut campaign, skin, Button::Cross);
        press(&mut campaign, skin, Button::Cross);
        campaign
            .rows()
            .iter()
            .map(|row| row.label.clone())
            .collect::<Vec<_>>()
    };
    let mut records = Records::default();
    assert_eq!(leagues(&records), ["ALPHA"]);
    let mut between = Between::new(records.store().clone());

    let (mut campaign, _) = Campaign::open(
        source,
        title,
        &front.layout,
        &front.strings,
        records.store().clone(),
    )
    .expect("the chain");
    // Tournament, Vector, the first tournament.
    let event = walk(&mut campaign, skin, &[1, 0, 0]);
    assert!(event.name.starts_with("tournament/"), "{}", event.name);
    let (page, _) = TeamSelect::open(&Opening {
        livery: "",
        hulls_of: &|_| Vec::new(),
        skins_of: &|_| Vec::new(),
        source,
        title,
        layout: &front.layout,
        strings: &front.strings,
        records: records.store(),
        teams: &offer.teams,
        mode: oag_race::Mode::Tournament,
        selected: &pick.team,
    })
    .expect("Team Selection opens on a Pure disc");
    assert!(page.selected().is_some());

    let mut choice = cell_choice(&pick, &offer, &event.cell, Difficulty::Medium).expect("a race");
    let pages = Rc::new(
        front
            .pure_pages
            .as_ref()
            .expect("Pure's pages")
            .read(source, title, &front.strings)
            .expect("the pages read"),
    );
    let mut text = None;
    let (mut offered, mut medals) = (Vec::new(), Vec::new());
    loop {
        let mut field = Field::load(source, &choice).expect("loads");
        field.tick(Default::default());
        finish_first(&mut field);
        field.tick(Default::default());
        text = records.file(&mut field).or(text);
        let shown = Pages::of(&field, pages.clone(), &front.strings);
        let (next_race, medal) = flip(shown);
        offered.push(next_race);
        medals.push(medal);
        let Some(next) = field.next_leg() else { break };
        choice = next;
    }
    // Every leg but the last offers Next Race, and the series' medal is on the last alone.
    let legs = offered.len();
    assert!(legs > 1);
    assert_eq!(
        offered,
        (1..=legs).map(|leg| leg < legs).collect::<Vec<_>>()
    );
    assert_eq!(
        medals,
        (1..=legs).map(|leg| leg == legs).collect::<Vec<_>>()
    );

    let (store, _) = oag_records::parse(&text.expect("a file")).expect("the text reads");
    let row = store
        .campaign_medal(title.name, &event.name)
        .expect("the event has its row");
    assert_eq!(row.best_medal, Some(oag_records::Medal::Gold));
    let mut again = Records::default();
    again.edit(|held| *held = store);
    let after = leagues(&again);
    assert_eq!(after.len(), 2, "{after:?}");

    // Back on the menu of a converted folder: what the series opened, then nothing.
    let folder = oag_testdata::scratch::dir("reveal");
    let data = converted(&image, title, folder.path());
    let data = data.to_str().expect("a path");
    let worded = shell::load(data, SUPPORT, title, None, &mut report).expect("the folder");
    let back = |between: &mut Between| {
        between
            .returned(
                worded.pure_pages.as_ref(),
                data,
                title,
                &worded.strings,
                again.store().clone(),
                "VECTOR",
            )
            .expect("the reveal reads")
    };
    assert!(back(&mut between), "no page after the series");
    let mut shown = Vec::new();
    while let Some(pages) = between.pages() {
        let drawn = format!("{:?}", pages.list(&|src| pages.sheet().get(src)));
        assert!(drawn.contains(pages.words()), "{}", pages.words());
        assert!(drawn.contains("Sprite"), "no picture");
        shown.push(pages.words().to_string());
        let mut input = Input::new();
        assert!(!between.press(&mut input, false), "turned with no press");
        // Back turns a page as the accept button does.
        input.inject_press([Button::Cross, Button::Circle][shown.len() % 2]);
        between.press(&mut input, false);
    }
    assert_eq!(shown, ["Beta League", "Beta Tournament"]);
    assert!(!back(&mut between), "the pages came back");
    assert!(
        !back(&mut Between::new(again.store().clone())),
        "the pages came back after a restart"
    );
}

/// A data folder under `out` of the reads the converter makes for Pure's menu and chain.
fn converted(
    image: &std::path::Path,
    title: &'static oag_title::Title,
    out: &std::path::Path,
) -> std::path::PathBuf {
    let source = image.to_str().expect("a path");
    oag_assets::record::start(image);
    let mut report = Vec::new();
    let worded = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let (mut campaign, _) = Campaign::open(
        source,
        title,
        &worded.layout,
        &worded.strings,
        Default::default(),
    )
    .expect("the chain");
    campaign.read_every_art();
    let recording = oag_assets::record::stop().expect("a recording");
    let data = out.join("disc");
    let manifest = extract::Manifest {
        title: title.name.to_string(),
        files: extract::write_files(image, &recording, &data).expect("the files"),
        ..Default::default()
    };
    std::fs::write(data.join(extract::MANIFEST), manifest.to_text()).expect("the manifest");
    data
}

/// Red if Pure's `Team Selection` stops bringing the rested team's still, its stat bars or
/// its description, or keeps the still of the team before it.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn team_selection_shows_the_rested_teams_still_bars_and_description() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let (mut page, _) = TeamSelect::open(&Opening {
        livery: "",
        hulls_of: &|_| Vec::new(),
        skins_of: &|_| Vec::new(),
        source,
        title,
        layout: &front.layout,
        strings: &front.strings,
        records: &Default::default(),
        teams: &offer.teams,
        mode: oag_race::Mode::Tournament,
        selected: &offer.teams[0].id,
    })
    .expect("Team Selection opens on a Pure disc");
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let rows = front.atlases[0].as_ref().expect("the rows' face");
    let drawn = |page: &TeamSelect| {
        page.draw(
            &n3ds_drive::campaign::Look {
                skin: &front.skin,
                frame: &front.frame,
                strings: &front.strings,
            },
            &|src| page.sheet().get(src),
            &|text| text.len() as f32 * 8.0,
            (rows, None, front.pens),
        )
    };
    let rest = |page: &mut TeamSelect, archives: &mut oag_assets::Archives| {
        for _ in 0..60 {
            page.update(&mut Input::new());
        }
        assert!(page.wants_load(), "a rested team asks for its still");
        let lines = page.load(archives, &front.strings);
        assert!(lines.is_empty(), "{lines:?}");
        assert!(!page.wants_load(), "and asks once");
        for _ in 0..120 {
            page.update(&mut Input::new());
        }
        page.cards()
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>()
    };

    let first = rest(&mut page, &mut archives);
    assert!(!first.is_empty(), "no still read");
    let with = drawn(&page);
    let text = format!("{with:?}");
    for label in ["SPEED", "HANDLING", "SHIELD", "THRUST"] {
        assert!(text.contains(label), "no {label} bar: {text}");
    }
    // No label or prompt runs this long: a line of the typed description does.
    assert!(
        with.iter()
            .any(|draw| matches!(draw, Draw::FacedText { text, .. } if text.len() >= 40)),
        "no description: {text}"
    );

    let mut input = Input::new();
    input.inject_press(Button::Down);
    page.update(&mut input);
    assert!(page.outdated(), "the still is the team before's");
    let second = rest(&mut page, &mut archives);
    assert_ne!(first, second, "another team, another still");
    let with = drawn(&page);
    page.drop_cards();
    let without = drawn(&page);
    assert!(page.wants_load(), "a dropped team asks again");
    page.give_up();
    assert!(!page.wants_load(), "a disc that did not open is asked once");
    assert!(
        with.len() > without.len(),
        "the still and bars add nothing to the page"
    );
}

/// Red if a team's name leaves the strip the disc's list stands in (`y` 45 to 207, over the
/// dashed line and the description), or if the last team cannot be reached.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn team_selection_lists_nine_teams_and_scrolls_to_the_rest() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    assert!(offer.teams.len() > 9, "{}", offer.teams.len());
    let (mut page, _) = TeamSelect::open(&Opening {
        livery: "",
        hulls_of: &|_| Vec::new(),
        skins_of: &|_| Vec::new(),
        source,
        title,
        layout: &front.layout,
        strings: &front.strings,
        records: &Default::default(),
        teams: &offer.teams,
        mode: oag_race::Mode::Tournament,
        selected: &offer.teams[0].id,
    })
    .expect("Team Selection opens on a Pure disc");
    let rows = front.atlases[0].as_ref().expect("the rows' face");
    let names = |page: &TeamSelect| {
        let list = page.draw(
            &n3ds_drive::campaign::Look {
                skin: &front.skin,
                frame: &front.frame,
                strings: &front.strings,
            },
            &|src| page.sheet().get(src),
            &|text| text.len() as f32 * 8.0,
            (rows, None, front.pens),
        );
        let mut names = Vec::new();
        for draw in list {
            if let Draw::Text { text, y, .. } = draw
                && offer
                    .teams
                    .iter()
                    .any(|team| team.label.eq_ignore_ascii_case(&text))
                // The header's copy of the selected name stands above the strip.
                && y >= 40.0
            {
                names.push((text, y));
            }
        }
        names
    };
    let inside = |names: &[(String, f32)]| {
        assert_eq!(names.len(), 9, "{names:?}");
        for (name, y) in names {
            assert!(*y + 18.0 <= 207.5, "{name} at {y} leaves the strip");
        }
    };
    let first = names(&page);
    inside(&first);
    for _ in 0..offer.teams.len() + 2 {
        let mut input = Input::new();
        input.inject_press(Button::Down);
        page.update(&mut input);
    }
    let last = names(&page);
    inside(&last);
    let bottom = &offer.teams[offer.teams.len() - 1].label;
    assert!(
        last.last()
            .is_some_and(|(name, _)| name.eq_ignore_ascii_case(bottom)),
        "{last:?}"
    );
}

/// Red if a Free Play finish leaves a campaign row, as the desktop's leaves none.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn free_play_files_no_medal() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());
    let (mut campaign, _) = Campaign::open(
        source,
        title,
        &front.layout,
        &front.strings,
        Default::default(),
    )
    .expect("the chain");
    let event = walk(&mut campaign, &front.skin, &[4, 0, 0, 0]);
    assert!(is_free_play(&event.name), "{}", event.name);
    let choice = cell_choice(&pick, &offer, &event.cell, Difficulty::Medium).expect("a race");
    let mut field = Field::load(source, &choice).expect("loads");
    finish_first(&mut field);
    let mut records = Records::default();
    records.file(&mut field);
    assert!(
        records
            .store()
            .campaign_medal(title.name, &event.name)
            .is_none()
    );
}

/// Red if the row under the cursor stops bringing its art and its description, or the MENU row
/// that opens the chain is taken off the menu.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_rested_row_shows_its_art_and_description() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    assert!(
        front
            .definition
            .pages
            .iter()
            .flat_map(|p| &p.entries)
            .any(|entry| row_key(&front.definition, entry).as_deref()
                == Some("action:open_campaign")),
        "the menu lists the campaign"
    );
    let (mut campaign, _) = Campaign::open(
        source,
        title,
        &front.layout,
        &front.strings,
        Default::default(),
    )
    .expect("the chain");
    let skin = &front.skin;
    // Arcade, Vector, the first league's screen.
    press(&mut campaign, skin, Button::Cross);
    press(&mut campaign, skin, Button::Cross);
    let before = campaign.art().1;
    for _ in 0..90 {
        campaign.update(&mut Input::new(), skin);
    }
    let report = campaign.take_report();
    assert!(
        !report.iter().any(|line| line.starts_with("art for")),
        "{report:?}"
    );
    let (cards, revision) = campaign.art();
    assert_ne!(before, revision, "the league's art is read");
    let pictures = std::cell::Cell::new(0);
    let placed = |src: &str| {
        let found = cards
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, card)| card.placed);
        pictures.set(pictures.get() + usize::from(found.is_some()));
        found
    };
    let drawn = format!("{:?}", campaign.draw(&look(&front), &placed));
    assert!(pictures.get() > 0, "no art drawn");
    let line = &campaign.rows()[0].description;
    let word = line.split_whitespace().next().expect("a description");
    assert!(drawn.contains(word), "{word}: {drawn}");
    let under = campaign.sheet().height;
    assert!(cards.iter().all(|(_, card)| card.placed.y >= under));
    // A step to another row draws no old art and uploads nothing.
    press(&mut campaign, skin, Button::Circle);
    for _ in 0..90 {
        campaign.update(&mut Input::new(), skin);
    }
    let rested = campaign.art().1;
    let under_cursor = format!("{:?}", campaign.draw(&look(&front), &|_| None));
    press(&mut campaign, skin, Button::Down);
    assert_ne!(
        under_cursor,
        format!("{:?}", campaign.draw(&look(&front), &|_| None)),
        "the cursor stepped"
    );
    assert_eq!(campaign.art().1, rested, "a step moves no art");
}

fn look(front: &shell::Shell) -> Look<'_> {
    Look {
        skin: &front.skin,
        frame: &front.frame,
        legend: front.legend.as_ref(),
        rows: front.atlases[0].as_ref().expect("the rows' face"),
        small: front.atlases[1].as_ref(),
        pens: front.pens,
    }
}

/// Red if Team Selection's Back stops landing on the screen that picked the event.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn returning_to_the_picking_screen() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let (mut campaign, _) = Campaign::open(
        source,
        title,
        &front.layout,
        &front.strings,
        Default::default(),
    )
    .expect("the chain");
    let skin = &front.skin;
    let event = walk(&mut campaign, skin, &[0, 0, 0, 0]);
    let at = campaign.screen();
    press(&mut campaign, skin, Button::Circle);
    campaign.return_to(&event.name);
    assert_eq!(campaign.screen(), at);
    // Back one screen at a time to the menu.
    let mut backs = 0;
    while !matches!(press(&mut campaign, skin, Button::Circle), Outcome::Closed) {
        backs += 1;
        assert!(backs < 6);
    }
    assert_eq!(backs, 3);
}

/// Red if an event the chain can name has no race here, or races another circuit than the
/// desktop's: its Classic circuits are in no CIRCUIT row.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn every_event_is_a_race_on_its_own_circuit() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let pick = Pick::kept(&offer, &Default::default(), &Default::default());
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let campaign = pure_list::load(&mut archives, title).expect("the campaign");
    let mut events: Vec<Event> = PureClass::ALL
        .into_iter()
        .flat_map(|class| campaign.events(class))
        .collect();
    for track in campaign.definition.leagues.iter().flat_map(|l| &l.tracks) {
        for class in PureClass::ALL {
            events.push(free_play_event(track, class));
        }
    }
    let mut refused = Vec::new();
    for event in &events {
        let choice = match cell_choice(&pick, &offer, &event.cell, Difficulty::Medium) {
            Ok(choice) => choice,
            Err(why) => {
                refused.push(why);
                continue;
            }
        };
        let wanted = campaign.track_entry(&event.cell.track.clone().unwrap_or_default());
        if let Some(wanted) = wanted {
            assert_eq!(choice.track, wanted, "{}", event.name);
            let pick = flown(&pick, &offer, &choice);
            let circuits = offer.circuits.of(choice.mode);
            let shown = circuits.iter().find(|c| c.id == pick.circuit);
            assert_eq!(
                shown.map(|c| &c.entry),
                Some(&choice.track),
                "{}",
                event.name
            );
        }
        // The desktop launches a Pure event on no rung: the cell must be raced as authored.
        let raced = choice.cell.as_ref().expect("a cell");
        assert_eq!(raced.cell, event.cell, "{}", event.name);
    }
    println!("{} events, {} refused", events.len(), refused.len());
    assert_eq!(refused, Vec::<String>::new());
}

/// Red if the folder maker's walk stops short of an art screen or leaves the chain off its
/// first screen.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn reading_every_art_ends_where_it_started() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let (mut campaign, _) = Campaign::open(
        source,
        title,
        &front.layout,
        &front.strings,
        Default::default(),
    )
    .expect("the chain");
    let first = campaign.screen();
    let read = campaign.read_every_art();
    let report = campaign.take_report();
    println!("{read} rows with art");
    assert!(
        !report.iter().any(|line| line.starts_with("art for")),
        "{report:?}"
    );
    assert!(read > 10, "{read}");
    assert_eq!(campaign.screen(), first);
}

/// Red if the chain behind `open_campaign` stops handing a picked event over as a cell, or its
/// Back stops landing on the screen that picked it.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn the_shared_screens_hand_over_a_picked_event() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let (mut screens, _) = n3ds_drive::campaign_screens::Campaign::open(
        source,
        title,
        &front.layout,
        &front.strings,
        Default::default(),
    )
    .expect("the chain");
    assert!(!screens.returns_to_grid());
    let press = |screens: &mut n3ds_drive::campaign_screens::Campaign, button| {
        let mut input = Input::new();
        input.inject_press(button);
        screens.update(&mut input, &front.skin)
    };
    let mut picked = None;
    for _ in 0..4 {
        if let n3ds_drive::campaign::Outcome::Race { cell, .. } = press(&mut screens, Button::Cross)
        {
            picked = Some(cell);
        }
    }
    assert!(picked.is_some(), "no cell after four confirms");
    // Off the picking screen first, so only the return can put a confirm back on the event.
    press(&mut screens, Button::Circle);
    screens.back_to_grids();
    assert!(matches!(
        press(&mut screens, Button::Cross),
        n3ds_drive::campaign::Outcome::Race { .. }
    ));
}

/// Red if a first Alpha gold is not followed by a page naming what it opened.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_first_medal_is_followed_by_the_pages_of_what_it_opened() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pure::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let pure = front.pure_pages.as_ref().expect("Pure's pages");
    let before = oag_records::Store::default();
    let gold = "[[campaign]]\ntitle = \"wipeout pure\"\ncell = \"tournament/alpha/vector\"\n\
                best_medal = \"gold\"\nbest_points = 3\nlast_medal = \"gold\"\n";
    let after = oag_records::parse(gold).expect("a records file").0;
    let open = |before, after| {
        Reveals::open(
            pure,
            source,
            title,
            &front.strings,
            (before, after),
            "VECTOR",
        )
        .expect("the reveal reads")
    };
    assert!(open(&after, &after).is_none(), "nothing changed");
    let mut pages = open(&before, &after).expect("a page");
    let drawn = |pages: &Reveals| format!("{:?}", pages.list(&|src| pages.sheet().get(src)));
    let mut seen = Vec::new();
    loop {
        assert!(drawn(&pages).contains(pages.words()), "{}", pages.words());
        assert!(drawn(&pages).contains("Sprite"), "no picture");
        seen.push(pages.words().to_string());
        let mut input = Input::new();
        input.inject_press(Button::Cross);
        if pages.press(&mut input, false) {
            break;
        }
    }
    assert!(
        seen.iter()
            .any(|words| words.to_lowercase().contains("beta")),
        "{seen:?}"
    );
}

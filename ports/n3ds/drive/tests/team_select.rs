//! `Team Selection` over the disc: the teams the desktop's screen lists, driven by presses.

use n3ds_drive::team_select::{Chosen, Opening, Outcome, TeamSelect};
use n3ds_drive::variants::Variants;
use n3ds_drive::{Button, Input, disc_offer, menu::SUPPORT, shell};
use oag_raceplay::campaign::unlock::model_gate::ModelGate;
use oag_raceplay::ship_select::livery_row::{RaceOn, ship_livery};
use oag_raceplay::front::Offer;
use oag_records::Store;

fn press(page: &mut TeamSelect, button: Button) -> Outcome {
    let mut input = Input::new();
    input.inject_press(button);
    page.update(&mut input)
}

/// Red if the page lists other teams than the desktop's, in another order, if a press stops
/// moving or picking, if the livery row holds a paint or a hull not opened, if it
/// does not wrap or a team step keeps a hull, or if the turning ship is not the picked team's
/// hull, off the screen, or has no flap hinges to seat.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn the_page_lists_the_desktops_teams_and_picks_by_presses() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");

    // The desktop's own rule for its list (`boot::roster::load_teams`).
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let documents = oag_raceplay::catalogue::documents(&mut archives, &[title.plugin_definition]);
    let desktop: Vec<String> = oag_raceplay::catalogue::raceable_teams(
        &archives,
        title.race,
        oag_raceplay::catalogue::all_teams(&documents),
    )
    .into_iter()
    .map(|team| team.id)
    .collect();

    let variants = Variants::read(source, title, Box::new(|_, _| true), Box::new(|_, _| true)).expect("the row");
    let mut earned = Store::default();
    for team in &desktop {
        earned.record_loyalty(title, team, 1_000_000);
    }
    for (records, row) in [(Store::default(), 1), (earned.clone(), 5)] {
        let hulls_of = |team: &str| variants.hulls(team, &records);
        let skins_of =
            |team: &str| variants.skins(team, oag_race::Mode::TimeTrial, &records);
        let (mut page, _) = TeamSelect::open(&Opening {
            livery: "",
            hulls_of: &hulls_of,
            skins_of: &skins_of,
            source,
            title,
            layout: &front.layout,
            strings: &front.strings,
            records: &records,
            teams: &offer.teams,
            mode: oag_race::Mode::TimeTrial,
            selected: &desktop[2],
        })
        .expect("the page");
        assert_eq!(page.selected(), Some(desktop[2].as_str()));
        let mut seen = Vec::new();
        for _ in 0..desktop.len() {
            assert_eq!(page.liveries(), row, "Classic, the paints and the hulls opened");
            seen.push(page.selected().expect("a team").to_string());
            assert!(matches!(press(&mut page, Button::Down), Outcome::Stay));
        }
        let craft = page
            .craft(
                &mut archives,
                &front.strings,
                oag_display::space::Space::PSP,
            )
            .expect("the team's screen reads")
            .expect("a ship");
        assert_eq!(
            craft.entry,
            format!(r"Data\Ships\{}\ship_FE.vex", desktop[2])
        );
        assert_eq!(
            craft.pack,
            format!("fe-{}-ship_fe", desktop[2].to_ascii_lowercase())
        );
        assert!(
            craft.race_entry.is_some(),
            "no race hull to seat the flaps on"
        );
        let at =
            craft.view_projection * craft.place * oag_core::math::Vec4::new(0.0, 0.0, 0.0, 1.0);
        assert!(at.w > 0.0 && (at.x / at.w).abs() < 1.0 && (at.y / at.w).abs() < 1.0);
        let data = archives
            .read_name(&craft.race_entry.expect("some"))
            .expect("the race hull");
        assert!(
            oag_mesh::mesh::Flap::sites(&data)
                .iter()
                .all(Option::is_some)
        );
        let mut wanted = desktop.clone();
        wanted.rotate_left(2);
        assert_eq!(seen, wanted);
        let Outcome::Picked(chosen) = press(&mut page, Button::Cross) else {
            panic!("Cross picks");
        };
        assert_eq!(chosen.team, desktop[2]);
        assert_eq!(chosen.livery.as_deref(), Some(""));
        assert!(matches!(press(&mut page, Button::Circle), Outcome::Back));
    }

    // Right and left walk the row and wrap; a team step goes back to `Classic`.
    let picked = desktop[2].clone();
    let hulls_of = |team: &str| variants.hulls(team, &earned);
    let skins_of = |team: &str| variants.skins(team, oag_race::Mode::TimeTrial, &earned);
    let (mut page, _) = TeamSelect::open(&Opening {
        livery: "",
        hulls_of: &hulls_of,
        skins_of: &skins_of,
        source,
        title,
        layout: &front.layout,
        strings: &front.strings,
        records: &earned,
        teams: &offer.teams,
        mode: oag_race::Mode::TimeTrial,
        selected: &picked,
    })
    .expect("the page");
    let mut walk = |button| {
        press(&mut page, button);
        page.livery().to_owned()
    };
    for (button, hull) in [
        (Button::Right, "Alternative"),
        (Button::Right, "Eliminator"),
        (Button::Right, "extra"),
        (Button::Right, "zone01"),
        (Button::Right, ""),
        (Button::Left, "zone01"),
        (Button::Down, ""),
        (Button::Up, ""),
        (Button::Right, "Alternative"),
        (Button::Right, "Eliminator"),
        (Button::Right, "extra"),
    ] {
        assert_eq!(walk(button), hull, "{button:?}");
    }
    let Outcome::Picked(chosen) = press(&mut page, Button::Cross) else {
        panic!("Cross picks");
    };
    assert_eq!(
        chosen,
        Chosen {
            team: picked.clone(),
            livery: Some("extra".into())
        }
    );

    // The page opens on the hull picked, and turns and seats it from its own file.
    for stem in ["extra", "zone01"] {
        let (page, _) = TeamSelect::open(&Opening {
            livery: stem,
            hulls_of: &hulls_of,
            skins_of: &skins_of,
            source,
            title,
            layout: &front.layout,
            strings: &front.strings,
            records: &earned,
            teams: &offer.teams,
            mode: oag_race::Mode::TimeTrial,
            selected: &picked,
        })
        .expect("the page");
        assert_eq!(page.livery(), stem);
        let craft = page
            .craft(
                &mut archives,
                &front.strings,
                oag_display::space::Space::PSP,
            )
            .expect("the team's screen reads")
            .expect("a ship");
        assert_eq!(craft.entry, format!(r"Data\Ships\{picked}\{stem}_FE.vex"));
        assert_eq!(
            craft.race_entry,
            Some(format!(r"Data\Ships\{picked}\{stem}.vex"))
        );
        let data = archives.read_name(&craft.entry).expect("the hull");
        assert!(!data.is_empty());
    }
}

/// Red if a team's row holds another list than the desktop's ([`ship_livery`]) for a profile
/// that has earned nothing, part of it or all of it.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn the_row_holds_what_the_desktops_holds_at_every_loyalty() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let documents = oag_raceplay::catalogue::documents(&mut archives, &[title.plugin_definition]);
    let declared = oag_raceplay::catalogue::all_teams(&documents);
    let gate = ModelGate::read(title, &mut archives);
    let variants = Variants::read(source, title, Box::new(|_, _| true), Box::new(|_, _| true))
        .expect("the row");

    // The least loyalty any paint or hull of the disc asks for.
    let least = declared
        .iter()
        .flat_map(|team| {
            let skins = team.skins.iter().flat_map(|skin| &skin.unlock);
            skins.chain(team.hull_unlocks.iter().flat_map(|(_, rows)| rows))
        })
        .map(|row| row.loyalty)
        .filter(|loyalty| *loyalty > 0)
        .min()
        .expect("a locked paint or hull");
    let mut middle = Store::default();
    let mut full = Store::default();
    for (index, team) in declared.iter().enumerate() {
        full.record_loyalty(title, &team.id, 1_000_000);
        if index % 2 == 0 {
            middle.record_loyalty(title, &team.id, least);
        }
    }

    let mut held = Vec::new();
    for records in [Store::default(), middle, full] {
        let hulls_of = |team: &str| variants.hulls(team, &records);
        let skins_of = |team: &str| variants.skins(team, oag_race::Mode::SingleRace, &records);
        let (mut page, _) = TeamSelect::open(&Opening {
            livery: "",
            hulls_of: &hulls_of,
            skins_of: &skins_of,
            source,
            title,
            layout: &front.layout,
            strings: &front.strings,
            records: &records,
            teams: &offer.teams,
            mode: oag_race::Mode::SingleRace,
            selected: "",
        })
        .expect("the page");
        let mut values = 0;
        let mut seen = 0;
        loop {
            let team = page.selected().expect("a team").to_string();
            let details = declared.iter().find(|t| t.id == team);
            let desktop: Vec<String> = ship_livery(
                title,
                &team,
                details,
                &front.strings,
                &records,
                &gate,
                RaceOn {
                    mode: oag_race::Mode::SingleRace,
                    pictures: &[],
                },
            )
            .variants
            .into_iter()
            .map(|(id, _)| id)
            .collect();
            let row: Vec<String> = (0..page.liveries())
                .map(|_| {
                    let value = page.livery().to_owned();
                    press(&mut page, Button::Right);
                    value
                })
                .collect();
            assert_eq!(row, desktop, "{team}");
            values += row.len();
            seen += 1;
            if seen == offer.teams.len() {
                break;
            }
            press(&mut page, Button::Down);
        }
        held.push(values);
    }
    assert!(
        held[0] < held[1] && held[1] < held[2],
        "the three profiles must differ: {held:?}"
    );
}

/// Red if the page of an Eliminator race shows a team's craft in any paint but the mode's, which
/// is what the race then flies.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn an_eliminators_page_shows_the_modes_paint() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let title = oag_pulse::TITLE;
    let forced = title.race.eliminator_skin.expect("Pulse forces a paint");
    let mut report = Vec::new();
    let front = shell::load(source, SUPPORT, title, None, &mut report).expect("the front end");
    let offer = Offer::parse(&disc_offer::choices(source, None).expect("choices")).expect("offer");
    let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
    let variants = Variants::read(source, title, Box::new(|_, _| true), Box::new(|_, _| true))
        .expect("the row");
    let records = Store::default();
    let mode = oag_race::Mode::Eliminator;
    let hulls_of = |team: &str| variants.hulls(team, &records);
    let skins_of = |team: &str| variants.skins(team, mode, &records);
    let (mut page, _) = TeamSelect::open(&Opening {
        livery: "",
        hulls_of: &hulls_of,
        skins_of: &skins_of,
        source,
        title,
        layout: &front.layout,
        strings: &front.strings,
        records: &records,
        teams: &offer.teams,
        mode,
        selected: "",
    })
    .expect("the page");
    for _ in 0..offer.teams.len() {
        let team = page.selected().expect("a team").to_string();
        let craft = page
            .craft(&mut archives, &front.strings, oag_display::space::Space::PSP)
            .expect("the craft")
            .expect("a model");
        assert_eq!(page.livery(), forced, "{team}");
        let skin = craft.skin.unwrap_or_else(|| panic!("{team}: no paint"));
        assert!(
            skin.to_ascii_lowercase().contains("eliminator"),
            "{team}: {skin}"
        );
        assert!(craft.pack.ends_with("eliminator"), "{team}: {}", craft.pack);
        press(&mut page, Button::Down);
    }
}

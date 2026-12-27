//! `Team Selection` over the disc: the teams the desktop's screen lists, driven by presses.

use n3ds_drive::team_select::{Opening, Outcome, TeamSelect};
use n3ds_drive::{Button, Input, disc_offer, menu::SUPPORT, shell};
use oag_raceplay::front::Offer;
use oag_records::Store;

fn press(page: &mut TeamSelect, button: Button) -> Outcome {
    let mut input = Input::new();
    input.inject_press(button);
    page.update(&mut input)
}

/// Red if the page lists other teams than the desktop's, in another order, if a press stops
/// moving or picking, if a livery cycler shows for a skin no port flies, or if the turning
/// ship is not the picked team's, off the screen, or has no flap hinges to seat.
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

    for records in [Store::default(), {
        let mut earned = Store::default();
        for team in &desktop {
            earned.record_loyalty(title, team, 1_000_000);
        }
        earned
    }] {
        let (mut page, _) = TeamSelect::open(&Opening {
            hull_of: &|_| None,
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
            assert_eq!(page.liveries(), 0, "no livery row on a port");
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
        let Outcome::Picked(team) = press(&mut page, Button::Cross) else {
            panic!("Cross picks");
        };
        assert_eq!(team, desktop[2]);
        assert!(matches!(press(&mut page, Button::Circle), Outcome::Back));
    }

    // Where the race flies the Concept hull, the page turns it and seats it from its own file.
    let concept = desktop[2].clone();
    let shown = |team: &str| (team == concept).then(|| "extra".to_owned());
    let (page, _) = TeamSelect::open(&Opening {
        hull_of: &shown,
        source,
        title,
        layout: &front.layout,
        strings: &front.strings,
        records: &Store::default(),
        teams: &offer.teams,
        mode: oag_race::Mode::TimeTrial,
        selected: &concept,
    })
    .expect("the page");
    let craft_of = |team: &str, archives: &mut oag_assets::Archives| {
        page.craft_of(
            team,
            archives,
            &front.strings,
            oag_display::space::Space::PSP,
        )
        .expect("the team's screen reads")
        .expect("a ship")
    };
    let craft = craft_of(&concept, &mut archives);
    assert_eq!(craft.entry, format!(r"Data\Ships\{concept}\extra_FE.vex"));
    assert_eq!(
        craft.race_entry,
        Some(format!(r"Data\Ships\{concept}\extra.vex"))
    );
    let data = archives.read_name(&craft.entry).expect("the Concept hull");
    assert!(!data.is_empty());
    let ordinary = craft_of(&desktop[0], &mut archives);
    assert!(ordinary.entry.ends_with(r"\ship_FE.vex"));
}

//! `Team Selection` over the disc: the teams the desktop's screen lists, driven by presses.

use n3ds_drive::team_select::{Chosen, Opening, Outcome, TeamSelect};
use n3ds_drive::variants::Variants;
use n3ds_drive::{Button, Input, disc_offer, menu::SUPPORT, shell};
use oag_raceplay::front::Offer;
use oag_records::Store;

fn press(page: &mut TeamSelect, button: Button) -> Outcome {
    let mut input = Input::new();
    input.inject_press(button);
    page.update(&mut input)
}

/// Red if the page lists other teams than the desktop's, in another order, if a press stops
/// moving or picking, if the livery row holds a skin no port flies or a hull not opened, if it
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

    let variants = Variants::read(source, title, Box::new(|_, _| true)).expect("the row");
    let mut earned = Store::default();
    for team in &desktop {
        earned.record_loyalty(title, team, 1_000_000);
    }
    for (records, row) in [(Store::default(), 1), (earned.clone(), 3)] {
        let hulls_of = |team: &str| variants.hulls(team, &records);
        let (mut page, _) = TeamSelect::open(&Opening {
            hull: "",
            hulls_of: &hulls_of,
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
            assert_eq!(page.liveries(), row, "Classic and the hulls opened");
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
        assert_eq!(chosen.hull.as_deref(), Some(""));
        assert!(matches!(press(&mut page, Button::Circle), Outcome::Back));
    }

    // Right and left walk the row and wrap; a team step goes back to `Classic`.
    let picked = desktop[2].clone();
    let hulls_of = |team: &str| variants.hulls(team, &earned);
    let (mut page, _) = TeamSelect::open(&Opening {
        hull: "",
        hulls_of: &hulls_of,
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
        page.hull().map(str::to_owned)
    };
    for (button, hull) in [
        (Button::Right, "extra"),
        (Button::Right, "zone01"),
        (Button::Right, ""),
        (Button::Left, "zone01"),
        (Button::Down, ""),
        (Button::Up, ""),
        (Button::Right, "extra"),
    ] {
        assert_eq!(walk(button).as_deref(), Some(hull), "{button:?}");
    }
    let Outcome::Picked(chosen) = press(&mut page, Button::Cross) else {
        panic!("Cross picks");
    };
    assert_eq!(
        chosen,
        Chosen {
            team: picked.clone(),
            hull: Some("extra".into())
        }
    );

    // The page opens on the hull picked, and turns and seats it from its own file.
    for stem in ["extra", "zone01"] {
        let (page, _) = TeamSelect::open(&Opening {
            hull: stem,
            hulls_of: &hulls_of,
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
        assert_eq!(page.hull(), Some(stem));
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

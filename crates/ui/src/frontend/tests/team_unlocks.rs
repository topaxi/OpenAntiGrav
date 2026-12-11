//! Select Team's locked craft, `NEW` badge and `Home` count
//! (`docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`).

use oag_2048::frontend::states as w2048;

use super::super::*;
use super::wipeout2048::{boot_on, press, reach_the_grid, tick};
use crate::pointer::Pointer;

/// Feisar is `NATIVE_TEAMS`' third team; its craft are `SHIP_TYPES` indexes.
const FEISAR: usize = 2;
const FIGHTER: usize = 0;
const SPEED: usize = 2;

fn on_team() -> (Frontend, Input) {
    let xml = super::wipeout2048::XML.replace(
        "<Screen name=\"team\">",
        "<Screen name=\"team\"><TouchButton name=\"replay_unlock\"><Values \
         redirect=\"team_unlock_video\" x=\"480\" y=\"67\" width=\"428\" height=\"120\">\
         </Values></TouchButton>",
    );
    let xml = xml.replacen(
        "<Screen name=\"teamshell\">",
        "<Screen name=\"team_unlock_video\"><Image name=\"TextBox_JAPAN\"><Values x=\"15\" \
         y=\"424\" width=\"793\" height=\"101\" Color=\"0x80ffffff\"></Values><Text \
         name=\"ShipDetails\"><Values string=\"\" x=\"35\" y=\"435\"></Values></Text></Image>\
         </Screen><Screen name=\"teamshell\">",
        1,
    );
    let mut frontend = boot_on(&xml, 0);
    frontend.set_team_unlocks(
        vec![TeamLock {
            team: FEISAR,
            craft: FIGHTER,
            image: "locked.gtf".to_string(),
            text: Some(("RANK_TEXT", 7)),
        }],
        vec![(FEISAR, SPEED)],
        2,
    );
    frontend.set_team_ratings(vec![TeamRating {
        team: "Feisar2048",
        craft: SPEED,
        rows: [0.0; 4],
        description: Some("SPEED_DESCRIPTION".to_string()),
    }]);
    frontend.set_team_movies(vec![
        ((FEISAR, SPEED), "feisar.mp4".to_string()),
        ((FEISAR, FIGHTER), "locked.mp4".to_string()),
    ]);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Triangle);
    (frontend, input)
}

fn enter(frontend: &mut Frontend, input: &mut Input) {
    press(frontend, input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM));
}

fn texts(frontend: &Frontend) -> Vec<String> {
    frontend
        .draw_list()
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn a_locked_cell_is_previewed_with_its_text_and_no_hull_and_never_chosen() {
    let (mut frontend, mut input) = on_team();
    enter(&mut frontend, &mut input);
    assert!(frontend.team_hull().is_some(), "Feisar Speed's hull shows");
    // Down a row from Speed is the Fighter.
    press(&mut frontend, &mut input, Button::Down);
    assert_eq!(frontend.team_hull(), None, "a locked craft shows no hull");
    let drawn = texts(&frontend);
    assert!(drawn.iter().any(|text| text == "RB_LOCKED"), "{drawn:?}");
    assert!(drawn.iter().any(|text| text == "RANK_TEXT"), "{drawn:?}");
    assert_eq!(
        frontend.team_choice(),
        None,
        "previewing chooses nothing: the choice is still the start"
    );
}

#[test]
fn the_new_badge_counts_on_home_fades_and_is_seen_on_leaving() {
    let (mut frontend, mut input) = on_team();
    // `Home` shows the count of unseen craft before Select Team is opened.
    assert!(frontend.machine().is(w2048::HOME));
    assert!(texts(&frontend).iter().any(|text| text == "1"));
    assert!(frontend.map_ship_callout(), "nothing looked at yet");
    enter(&mut frontend, &mut input);
    let labels = |frontend: &Frontend| {
        texts(frontend)
            .iter()
            .filter(|text| *text == "ONL_CON_NEW")
            .count()
    };
    assert_eq!(
        labels(&frontend),
        2,
        "the cell's badge and the panel's circle"
    );
    for _ in 0..30 {
        tick(&mut frontend, &mut input, 0);
    }
    assert_eq!(labels(&frontend), 1, "the cell's badge has faded off");
    assert!(
        frontend.take_team_seen().is_empty(),
        "not until the screen is left"
    );
    press(&mut frontend, &mut input, Button::Circle);
    assert_eq!(frontend.take_team_seen(), vec![("Feisar2048", SPEED)]);
    assert_eq!(frontend.team_new_count(), 0);
    assert_eq!(frontend.map_ship_count(), None, "the map's button goes");
    assert!(!frontend.map_ship_callout());
}

#[test]
fn the_replay_tile_plays_an_open_crafts_movie_and_not_a_locked_ones() {
    let (mut frontend, mut input) = on_team();
    enter(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Down);
    press(&mut frontend, &mut input, Button::Square);
    assert!(
        frontend.machine().is(w2048::TEAM),
        "a locked craft has none"
    );
    press(&mut frontend, &mut input, Button::Up);
    assert!(frontend.pointer(&Pointer {
        at: Some((600.0, 100.0)),
        clicked: true,
        ..Pointer::default()
    }));
    tick(&mut frontend, &mut input, 0);
    assert!(frontend.machine().is(w2048::TEAM_UNLOCK_VIDEO));
    assert_eq!(frontend.unlock_movie(), Some("feisar.mp4"));
    assert!(
        !texts(&frontend)
            .iter()
            .any(|text| text == "SPEED_DESCRIPTION"),
        "the EU original shows no description on the replay"
    );
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM));
}

/// The padlock is untinted and a locked craft's panel has no ability icons.
#[test]
fn a_locked_cell_wears_an_opaque_padlock_and_its_panel_no_ability_icons() {
    const LOCK: &str = r"Data\FE\NewImages\teamgrid\lock.gtf";
    const ICON: &str = r"Data\FE\NewImages\teamgrid\Fighter.gtf";
    let (mut frontend, mut input) = on_team();
    let names = crate::frontend::team_info_textures()
        .into_iter()
        .chain([LOCK, ICON]);
    for (x, name) in names.enumerate() {
        frontend.placements.push((
            name.to_string(),
            Placed {
                x: x as u32 * 64,
                y: 0,
                width: 64,
                height: 64,
                quad_extent: None,
                quad_centre: None,
                blend: None,
                scale: [1.0, 1.0],
            },
        ));
    }
    enter(&mut frontend, &mut input);
    let sprites = |frontend: &Frontend| -> Vec<([f32; 4], [f32; 4])> {
        frontend
            .draw_list()
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Sprite { rect, color, .. } => Some((rect, color)),
                _ => None,
            })
            .collect()
    };
    // The lock is drawn 32 square.
    let locks: Vec<_> = sprites(&frontend)
        .into_iter()
        .filter(|(rect, _)| rect[2] == 32.0 && rect[3] == 32.0)
        .collect();
    assert!(
        !locks.is_empty() && locks.iter().all(|(_, color)| color[3] == 1.0),
        "{locks:?}"
    );
    // The ability icons are centred 83 above the panel's anchor, at y 224.
    let abilities = |frontend: &Frontend| {
        sprites(frontend)
            .iter()
            .filter(|(rect, _)| rect[1] == 192.0 && rect[0] > 700.0)
            .count()
    };
    assert!(abilities(&frontend) > 0, "an open craft shows them");
    press(&mut frontend, &mut input, Button::Down);
    assert_eq!(abilities(&frontend), 0);
}

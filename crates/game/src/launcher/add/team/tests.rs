use std::path::PathBuf;

use oag_display::space::SCREEN;
use oag_gameplay::input::{Button, Input};

use super::*;
use crate::launcher::Launcher;

fn game(name: &'static str, folder: &'static str, teams: usize) -> SkinGame {
    SkinGame {
        name,
        folder,
        teams: (0..teams)
            .map(|n| (format!("T{n}"), format!("Team {n}")))
            .collect(),
    }
}

fn asking(games: Vec<SkinGame>, phone: bool) -> Launcher {
    let mut launcher = Launcher::first_screen(PathBuf::from("images"));
    launcher.add.phone = phone;
    let picture = Unteamed {
        file: PathBuf::from("holiday.png"),
        name: "holiday".to_string(),
        games,
    };
    launcher.ask_teams(vec![picture], Then::Answer(String::new()));
    launcher
}

fn press(launcher: &mut Launcher, button: Button) {
    let mut input = Input::new();
    input.begin_frame(button.bit());
    launcher.update_add(&mut input, Button::Circle);
}

#[test]
fn when_two_games_could_take_a_skin_the_game_is_asked_first() {
    let games = vec![
        game("Wipeout Pulse", "wipeout-pulse", 12),
        game("Wipeout Pure", "wipeout-pure", 8),
    ];
    let mut launcher = asking(games, false);
    assert!(launcher.button_at("Wipeout Pulse").is_some());
    assert!(launcher.button_at("Team 0").is_none());
    press(&mut launcher, Button::Down);
    press(&mut launcher, Button::Cross);
    assert!(launcher.button_at("Team 7").is_some());
    assert!(launcher.button_at("Team 8").is_none(), "Pure's eight");
    press(&mut launcher, Button::Cross);
    let answers = launcher.take_team_answer().expect("answered");
    assert_eq!(answers.len(), 1);
    assert_eq!(
        (answers[0].folder, answers[0].team.as_str()),
        ("wipeout-pure", "T0")
    );
}

#[test]
fn every_team_button_is_on_the_screen_and_the_arrows_walk_the_grid() {
    for phone in [false, true] {
        let mut launcher = asking(vec![game("Wipeout Pulse", "wipeout-pulse", 12)], phone);
        for (_, [x, y, w, h]) in launcher.button_rects(launcher.buttons_top()) {
            assert!(
                x + w <= SCREEN.0 && y + h <= SCREEN.1,
                "phone {phone}: {y} {h}"
            );
        }
        // Right, then down a row: the fifth team.
        press(&mut launcher, Button::Right);
        press(&mut launcher, Button::Down);
        assert_eq!(launcher.add.focus, 4);
        press(&mut launcher, Button::Up);
        press(&mut launcher, Button::Up);
        assert_eq!(launcher.add.focus, 12, "Cancel is above the first row");
        press(&mut launcher, Button::Up);
        assert_eq!(launcher.add.focus, 9);
        press(&mut launcher, Button::Cross);
        let answers = launcher.take_team_answer().expect("answered");
        assert_eq!(answers[0].team, "T9");
    }
}

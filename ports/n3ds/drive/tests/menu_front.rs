//! The console's menu, driven by presses: RACEBOX, AI DRIVER, AI DIFFICULTY, START.

use n3ds_drive::menu::{Front, choice};
use n3ds_drive::{Button, Input};
use oag_raceplay::front::{Offer, Pick};
use oag_ui::language::StringTable;

const CHOICES: &str = "title\tWipeout Pulse\tWipeout Pulse\n\
                       mode\tsingle_race\tSINGLE RACE\n\
                       mode\ttime_trial\tTIME TRIAL\n\
                       kills\t5\t5\n\
                       circuit\t16_Track\tTALON\tData\\Environments\\16_Track\\track.vex\n\
                       team\tAssegai\tASSEGAI\n\
                       class\tVENOM\tVENOM\n\
                       weapons\tOn\tON\n\
                       weapons\tOff\tOFF\n";

fn press(front: &mut Front, button: Button) -> Option<Pick> {
    let mut input = Input::new();
    input.begin_frame(1 << button.index());
    front.update(&mut input, oag_ui::font::builtin())
}

#[test]
fn start_takes_the_picked_driver() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    assert_eq!(
        press(&mut front, Button::Cross),
        None,
        "RACEBOX opens a page"
    );
    // MODE, SPEED CLASS, WEAPONS, AI DRIVER.
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Right);
    // AI DIFFICULTY, from the default up one.
    press(&mut front, Button::Down);
    press(&mut front, Button::Right);
    // TEAM, TRACK, START.
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    let pick = press(&mut front, Button::Cross).expect("START is taken");
    assert_eq!(pick.driver, "openantigrav");
    let choice = choice(&pick, &offer);
    assert!(choice.ai_ours);
    assert_eq!(choice.difficulty, oag_ai::Difficulty::Ace);
}

#[test]
fn a_licence_row_opens_its_text_and_back_returns_to_the_list() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    // RACEBOX, EXTRAS; EXTRAS holds LICENCES alone.
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    press(&mut front, Button::Cross);
    assert_eq!(front.menu_mut().page().id, "licences");
    assert!(front.reading().is_none());
    assert!(press(&mut front, Button::Cross).is_none());
    let shown = front.reading().expect("a text is open");
    assert!(
        shown.iter().any(|draw| matches!(
            draw,
            oag_ui::frontend::Draw::FacedText { text, .. } if text.starts_with("OpenAntiGrav")
        )),
        "{shown:?}"
    );
    press(&mut front, Button::Circle);
    assert!(front.reading().is_none());
    assert_eq!(front.menu_mut().page().id, "licences");
}

#[test]
fn the_folders_title_is_the_one_it_names_and_it_must_name_one() {
    let offer = Offer::parse(CHOICES).expect("choices");
    assert_eq!(offer.title().name, oag_pulse::TITLE.name);
    let unnamed: String = CHOICES
        .lines()
        .filter(|line| !line.starts_with("title"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(Offer::parse(&unnamed).is_err());
}

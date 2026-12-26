//! The console's name and tag: who is asked, what an answer keeps, and what a card holds.

use n3ds_drive::naming::Naming;
use n3ds_drive::{Button, Input};
use oag_ui::language::StringTable;
use oag_ui_screens::player::{Player, Section};

fn press(naming: &mut Naming, button: Button) {
    let mut input = Input::new();
    input.begin_frame(1 << button.index());
    naming.update(&mut input, oag_pulse::TITLE, &StringTable::default());
}

#[test]
fn a_launch_asks_for_a_name_then_a_tag_and_keeps_both() {
    // No disc, so the grid: its first cell is `a`, and START accepts.
    let mut naming = Naming::new(Player::default(), None);
    naming.ask(oag_pulse::TITLE, &StringTable::default(), true);
    assert!(naming.is_open());
    press(&mut naming, Button::Cross);
    press(&mut naming, Button::Start);
    assert!(naming.is_open(), "Pulse goes on to the tag");
    press(&mut naming, Button::Cross);
    press(&mut naming, Button::Start);
    assert!(!naming.is_open());
    let player = naming.take_changed().expect("an answer changed them");
    assert_eq!((player.name.as_str(), player.tag.as_str()), ("a", "A"));
    assert_eq!(naming.take_changed(), None, "written once");
}

#[test]
fn a_run_nobody_drives_is_never_asked() {
    let mut naming = Naming::new(Player::default(), None);
    naming.ask(oag_pulse::TITLE, &StringTable::default(), false);
    assert!(!naming.is_open());
}

#[test]
fn a_declined_prompt_is_not_asked_again_and_stores_nothing() {
    let mut naming = Naming::new(Player::default(), None);
    naming.ask(oag_pulse::TITLE, &StringTable::default(), true);
    press(&mut naming, Button::Circle);
    assert!(!naming.is_open());
    naming.ask(oag_pulse::TITLE, &StringTable::default(), true);
    assert!(!naming.is_open());
    assert_eq!(naming.take_changed(), None);
}

#[test]
fn a_stored_name_survives_a_restart_beside_the_other_sections() {
    // As the ports write it: `[player]` merged over what the card held.
    let held = "language = \"German\"\n[audio]\nsfx_volume = 25\n";
    assert_eq!(Section::read(held), Player::default(), "an older file");
    let player = Player {
        name: "kim".into(),
        tag: "KIM".into(),
    };
    let written = oag_raceplay::front::merged(
        held,
        &Section {
            player: player.clone(),
        },
    )
    .expect("writes");
    assert_eq!(Section::read(&written), player);
    assert!(written.contains("sfx_volume = 25"), "{written}");
}

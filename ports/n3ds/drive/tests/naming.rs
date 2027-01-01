//! The console's name and tag: who is asked, what an answer keeps, and what a card holds.

use n3ds_drive::naming::Naming;
use n3ds_drive::{Button, Input};
use oag_raceplay::front::Kept;
use oag_ui::language::StringTable;
use oag_ui_screens::player::{Player, Section};
use oag_ui_screens::prompt::hints::ButtonNames;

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
fn a_console_names_its_buttons_under_the_prompt() {
    let strings = StringTable::default();
    let mut naming = Naming::new(Player::default(), None).with_button_names(ButtonNames {
        accept: "A",
        delete: "Y",
        back: "B",
    });
    naming.ask(oag_pulse::TITLE, &strings, true);
    assert_eq!(
        naming.hint(),
        Some("A TYPE   Y DELETE   START ACCEPT   B CANCEL")
    );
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

/// Both of the writes a port makes to its settings file, one after the other, then a restart's
/// reads: the OPTIONS rows (`Kept`) and the name (`Section`).
#[test]
fn a_changed_announcer_row_and_a_name_both_survive_a_restart() {
    let player = Player {
        name: "kim".into(),
        tag: "KIM".into(),
    };
    let named = oag_raceplay::front::merged(
        "",
        &Section {
            player: player.clone(),
        },
    )
    .expect("writes the name");
    let mut kept = Kept::default();
    assert!(kept.options.change("audio.speech_volume", "40"));
    let written = kept.text_over(&named).expect("writes the rows");
    let read = Kept::read(&written).expect("reads");
    assert_eq!(read.options.audio.speech_volume, 40);
    assert_eq!(Section::read(&written), player, "{written}");
}

//! The console's menu, driven by presses: RACEBOX, AI DRIVER, AI DIFFICULTY, START.

use n3ds_drive::menu::{Front, cell_choice, choice};
use n3ds_drive::{Button, Input};
use oag_display::display::CameraView;
use oag_raceplay::front::{Offer, Pick};
use oag_tables::race_campaign::{Cell, Difficulty, Mode};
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
    // RACE CAMPAIGN, RACEBOX.
    press(&mut front, Button::Down);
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

/// The AI DRIVER row is the race box's: a campaign cell flies the original's driver.
#[test]
fn a_campaign_cell_does_not_take_the_picked_driver() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let pick = Pick {
        driver: "openantigrav".to_owned(),
        ..offer.first()
    };
    assert!(choice(&pick, &offer).ai_ours, "a race box race does");
    let mut cell = Cell::authored("grid0_0_0".to_owned(), Mode::Race, "Venom".to_owned());
    cell.track = Some("16_Track".to_owned());
    let flown = cell_choice(&pick, &offer, &cell, Difficulty::Medium).expect("a race");
    assert!(!flown.ai_ours);
}

#[test]
fn a_licence_row_opens_its_text_and_back_returns_to_the_list() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    // RACE CAMPAIGN, RACEBOX, OPTIONS, RECORDS, EXTRAS; EXTRAS holds LICENCES alone.
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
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
fn the_options_rows_change_and_are_handed_to_the_host() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    press(&mut front, Button::Down);
    // RACE CAMPAIGN, RACEBOX, OPTIONS: DISPLAY, GRAPHICS, then AUDIO; SFX VOLUME is that page's
    // second row.
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    assert_eq!(front.menu_mut().page().id, "audio");
    press(&mut front, Button::Down);
    // Five steps down the row and back up one: nothing to write while the page is open.
    for button in [
        Button::Left,
        Button::Left,
        Button::Left,
        Button::Left,
        Button::Left,
        Button::Right,
    ] {
        press(&mut front, button);
        assert!(front.take_options().is_none(), "no save at a step");
    }
    press(&mut front, Button::Circle);
    let changed = front.take_options().expect("the page was left");
    assert_eq!(changed.audio.sfx_volume, 25);
    assert_eq!(changed.audio.music_volume, 100);
    assert!(front.take_options().is_none(), "one save");
    assert!(front.flush_options().is_none(), "nothing left over");
    // CONTROLS, all three rows, then the program is closed with the page open.
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    press(&mut front, Button::Right);
    press(&mut front, Button::Down);
    press(&mut front, Button::Right);
    press(&mut front, Button::Down);
    press(&mut front, Button::Right);
    assert!(front.take_options().is_none());
    let changed = front.flush_options().expect("unwritten");
    assert_eq!(changed.controls.scheme, "novice");
    assert_eq!(changed.controls.pilot_assist, "normal");
    assert_eq!(changed.controls.triggers, "thrust_brake");
    assert_eq!(
        changed.audio.sfx_volume, 25,
        "what was changed before stays"
    );
    assert!(front.flush_options().is_none(), "one save");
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

#[test]
fn a_language_step_is_handed_to_the_host_to_reload_in() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let languages = ["English", "German"].map(|name| oag_ui::menu::Choice::plain(name));
    let mut front = Front::new(&offer, &offer.first(), &StringTable::default(), 16.0)
        .expect("the menu")
        .with_languages(&languages, "English");
    press(&mut front, Button::Down);
    // RACE CAMPAIGN, RACEBOX, OPTIONS; DISPLAY, GRAPHICS, AUDIO, CONTROLS, PLAYER NAME,
    // PLAYER TAG, LANGUAGE.
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    for _ in 0..6 {
        press(&mut front, Button::Down);
    }
    assert!(front.take_language().is_none(), "nothing picked yet");
    press(&mut front, Button::Right);
    let options = front.take_language().expect("the row was stepped");
    assert_eq!(options.language.as_deref(), Some("German"));
    assert!(front.take_language().is_none(), "one reload");
}

#[test]
fn the_camera_view_row_steps_through_the_desktops_three_views() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    press(&mut front, Button::Down);
    // RACE CAMPAIGN, RACEBOX, OPTIONS; GRAPHICS is its second row.
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    assert_eq!(front.menu_mut().page().id, "graphics");
    press(&mut front, Button::Right);
    press(&mut front, Button::Circle);
    let changed = front.take_options().expect("the page was left");
    assert_eq!(changed.graphics.camera_view, CameraView::Far);
}

#[test]
fn the_screen_size_row_is_taken_and_scales_the_hud_and_the_pages() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    press(&mut front, Button::Down);
    // RACE CAMPAIGN, RACEBOX, OPTIONS; DISPLAY is its first row and holds SCREEN SIZE alone.
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    press(&mut front, Button::Cross);
    assert_eq!(front.menu_mut().page().id, "display");
    press(&mut front, Button::Left);
    press(&mut front, Button::Circle);
    let changed = front.take_options().expect("the page was left");
    let percent = changed.graphics.hud_safe_area.expect("a picked percent");
    assert!(percent < 100, "{percent}");
    assert!((changed.screen_scale(oag_pulse::TITLE) - f32::from(percent) / 100.0).abs() < 1e-4);
}

#[test]
fn a_menu_reads_the_triangle_and_the_circle_as_each_other_under_menu_back() {
    use n3ds_drive::replay::Pad;
    let held = |raw: Button, triangle_leaves: bool| {
        let pad = Pad {
            held: raw.bit() | Button::Cross.bit(),
            ..Pad::default()
        };
        pad.for_menu(triangle_leaves).held & !Button::Cross.bit()
    };
    assert_eq!(held(Button::Triangle, true), Button::Circle.bit());
    assert_eq!(held(Button::Circle, true), Button::Triangle.bit());
    assert_eq!(held(Button::Triangle, false), Button::Triangle.bit());
    assert_eq!(held(Button::Square, true), Button::Square.bit());
}

#[test]
fn the_3ds_names_its_own_buttons_and_follows_menu_back() {
    use n3ds_drive::buttons;
    use oag_title::prompts::Prompt;
    let prompts = oag_pulse::TITLE.prompts;
    let mut options = oag_raceplay::front::options::Options::default();
    for (choice, back, drawn) in [
        (
            "original",
            "B",
            [Prompt::Circle, Prompt::Cross, Prompt::Triangle],
        ),
        (
            "circle",
            "B",
            [Prompt::Circle, Prompt::Cross, Prompt::Triangle],
        ),
        (
            "triangle",
            "X",
            [Prompt::Circle, Prompt::Triangle, Prompt::Cross],
        ),
    ] {
        options.controls.menu_back = choice.to_owned();
        let menu = buttons::menu_buttons(&options, oag_pulse::TITLE);
        assert_eq!(buttons::back_name(menu), back, "{choice}");
        assert_eq!(buttons::button_names(menu).back, back, "{choice}");
        let substitution = buttons::substitution(prompts, menu.glyph_swap);
        // The disc's cross, circle and triangle stand-ins, each as the art of one Nintendo
        // button: the cross glyph is the south button (B), the circle the east (A).
        let shown = ['\u{3b5}', '\u{3b3}', '\u{3b2}']
            .map(|stand_in| substitution.button_drawn(stand_in, true));
        assert_eq!(shown, drawn.map(Some), "{choice}");
    }
}

#[test]
fn the_menu_back_row_reads_as_the_3dss_buttons() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front = Front::new(&offer, &offer.first(), &StringTable::default(), 16.0)
        .expect("the menu")
        .in_3ds_buttons();
    // RACE CAMPAIGN, RACEBOX, OPTIONS, then CONTROLS.
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    assert_eq!(front.menu_mut().page().id, "controls");
    let labels: Vec<String> = front
        .menu_mut()
        .page()
        .entries
        .iter()
        .filter_map(|entry| match entry {
            oag_ui::menu::Entry::Choice {
                setting, values, ..
            } if setting == "controls.menu_back" => Some(values),
            _ => None,
        })
        .flatten()
        .map(|choice| choice.label.clone())
        .collect();
    assert_eq!(labels, ["original", "B", "X"]);
}

#[test]
fn the_new_3dss_triggers_do_what_the_desktops_do() {
    use n3ds_drive::replay::Pad;
    use oag_gameplay::triggers::TriggerMode;
    let pressed = |mode, left, right| {
        let pad = Pad::default().with_triggers(mode, left, right);
        let at = pad.snapshot(&mut Input::default());
        let held = [Button::Cross, Button::L, Button::R].map(|b| at.buttons.is_held(b));
        (held, at.airbrake_left, at.airbrake_right)
    };
    // By default each trigger is its own airbrake, as the shoulder beside it.
    assert_eq!(
        pressed(TriggerMode::Airbrakes, true, false),
        ([false, true, false], 1.0, 0.0)
    );
    assert_eq!(
        pressed(TriggerMode::Airbrakes, false, true),
        ([false, false, true], 0.0, 1.0)
    );
    // The other mapping: ZR thrusts, ZL brakes with both and presses neither shoulder.
    assert_eq!(
        pressed(TriggerMode::ThrustBrake, true, true),
        ([true, false, false], 1.0, 1.0)
    );
}

#[test]
fn race_campaign_is_the_first_row_and_is_handed_to_the_host_once() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    assert!(!front.take_campaign());
    assert_eq!(press(&mut front, Button::Cross), None, "no race");
    assert!(front.take_campaign());
    assert!(!front.take_campaign());
}

#[cfg(feature = "sound")]
#[test]
fn the_announcer_row_turns_the_speech_bus_alone() {
    use oag_audio::Bus;
    use oag_raceplay::front::options::Volumes;
    let mut sound = n3ds_drive::sound::Sound::new(32_000);
    let mut gains = |volumes: &Volumes| {
        sound.set_mix(volumes);
        sound
            .mixer()
            .with_mixer(|mixer| (mixer.bus_gain(Bus::Sfx), mixer.bus_gain(Bus::Speech)))
    };
    let full = gains(&Volumes::default());
    let quiet = gains(&Volumes {
        speech_volume: 0,
        ..Volumes::default()
    });
    assert!(full.1 > 0.0, "{full:?}");
    assert_eq!(quiet, (full.0, 0.0));
}

#[test]
fn the_player_name_row_opens_the_prompt_instead_of_starting_a_race() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut front =
        Front::new(&offer, &offer.first(), &StringTable::default(), 16.0).expect("the menu");
    // RACE CAMPAIGN, RACEBOX, OPTIONS; PLAYER NAME is its fifth row.
    press(&mut front, Button::Down);
    press(&mut front, Button::Down);
    press(&mut front, Button::Cross);
    for _ in 0..4 {
        press(&mut front, Button::Down);
    }
    assert!(press(&mut front, Button::Cross).is_none(), "no race");
    assert!(front.naming().is_open());
    // The grid's first cell, then accept: a name, and the tag follows.
    press(&mut front, Button::Cross);
    press(&mut front, Button::Start);
    let player = front.take_player().expect("the name changed");
    assert_eq!(player.name, "a");
}

/// A time the file holds, on the class of the circuit the RECORDS page is on.
#[test]
fn the_records_page_lists_the_time_the_file_holds() {
    let offer = Offer::parse(CHOICES).expect("choices");
    let (store, _) = oag_records::parse(
        "[[records]]\ntitle = \"wipeout pulse\"\ntrack = 'data\\environments\\16_track\\track.vex'\n\
         mode = \"single_race\"\nclass = \"venom\"\nbest_total_ticks = 6042\n",
    )
    .expect("parses");
    let mut front = Front::new(&offer, &offer.first(), &StringTable::default(), 16.0)
        .expect("the menu")
        .with_records(store);
    assert_eq!(front.record_rows(), [], "not on the RECORDS page");
    // RACE CAMPAIGN, RACEBOX, OPTIONS, RECORDS.
    for _ in 0..3 {
        press(&mut front, Button::Down);
    }
    press(&mut front, Button::Cross);
    assert_eq!(front.menu_mut().page().id, "records");
    let rows = front.record_rows();
    let (_, venom) = rows
        .iter()
        .find(|(class, _)| class == "VENOM")
        .expect("Pulse's ladder has Venom");
    assert_eq!(*venom, "1.40.70");
    assert!(rows.iter().any(|(_, time)| time == "-"), "{rows:?}");
    let drawn = front.overlay(&|text| text.len() as f32 * 8.0).rows;
    assert!(
        drawn.iter().any(|draw| matches!(
            draw,
            oag_ui::frontend::Draw::Text { text, .. }
                | oag_ui::frontend::Draw::FacedText { text, .. } if text == "1.40.70"
        )),
        "the page draws the time"
    );
}

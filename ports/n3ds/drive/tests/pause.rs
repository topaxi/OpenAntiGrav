//! The pause pages of both ports: GAME OPTIONS opens their OPTIONS page, a row changed there
//! stands in the options the next race takes, and the race's own view does not undo it.

#[allow(dead_code)]
mod common;

use common::{pause_words, pause_words_saying};
use n3ds_drive::naming::Naming;
use n3ds_drive::pause::{Asked, Pause, ViewPick};
use n3ds_drive::shell::{PauseTrees, pause_menu};
use oag_core::buttons::{Button, Input};
use oag_display::display::CameraView;
use oag_raceplay::front::options::Options;
use oag_ui::language::StringTable;

const CONSOLES: [(&str, &str); 2] = [
    ("3ds", include_str!("../menu-support.txt")),
    ("psp", include_str!("../../../psp/race/menu-support.txt")),
];

fn open(support: &str, options: &Options) -> Pause {
    let mut options = options.clone();
    let view = options.graphics.camera_view;
    open_on(support, &mut options, &mut ViewPick::new(view), view).0
}

fn open_on(
    support: &str,
    options: &mut Options,
    view: &mut ViewPick,
    now: CameraView,
) -> (Pause, bool) {
    let menu = pause_menu(support, &pause_words(), oag_pulse::TITLE, "single_race")
        .expect("the pause page");
    Pause::open(menu, options, view, now, oag_pulse::TITLE)
}

struct Host {
    pause: Pause,
    naming: Naming,
    options: Options,
}

impl Host {
    fn press(&mut self, button: Button) -> Asked {
        let mut input = Input::new();
        input.begin_frame(button.bit());
        self.pause.update(
            &mut input,
            false,
            &mut self.naming,
            &mut self.options,
            oag_pulse::TITLE,
            &StringTable::default(),
        )
    }

    fn labels(&self) -> Vec<String> {
        let entries = &self.pause.menu().page().entries;
        entries
            .iter()
            .map(|entry| entry.label().to_string())
            .collect()
    }

    /// Moves to the row labelled `label` and takes it.
    fn open_row(&mut self, label: &str) -> Asked {
        let at = self
            .labels()
            .iter()
            .position(|held| held == label)
            .unwrap_or_else(|| panic!("no {label} in {:?}", self.labels()));
        while self.pause.menu().selected() != at {
            self.press(Button::Down);
        }
        self.press(Button::Cross)
    }
}

#[test]
fn game_options_changes_a_row_that_stays() {
    for (console, support) in CONSOLES {
        let mut options = Options::default();
        options.audio.sfx_volume = 50;
        let mut host = Host {
            pause: open(support, &options),
            naming: Naming::default(),
            options,
        };
        host.open_row("OPT_GAME_OPT");
        assert_eq!(host.pause.menu().page().id, "options", "{console}");
        let rows = host.labels();
        assert!(!rows.iter().any(|row| row == "LANGUAGE"), "{rows:?}");
        assert!(!rows.iter().any(|row| row == "POWER MODE"), "{rows:?}");
        host.open_row("AUDIO");
        // Seeded on what is kept, not on the row's default.
        assert_eq!(
            host.pause.menu().value_of("audio.sfx_volume"),
            Some("50"),
            "{console}"
        );
        while host.pause.menu().value_of("audio.sfx_volume").is_some()
            && host.labels()[host.pause.menu().selected()] != "SFX VOLUME"
        {
            host.press(Button::Down);
        }
        let asked = host.press(Button::Left);
        assert!(asked.changed && !asked.write, "{console}: {asked:?}");
        assert_ne!(host.options.audio.sfx_volume, 50, "{console}");
        let asked = host.press(Button::Circle);
        assert!(asked.write, "{console}: the page was left: {asked:?}");
        assert!(!host.pause.take_unwritten(), "{console}: written once");
    }
}

#[test]
fn restart_quit_and_continue_are_asked_for() {
    for (console, support) in CONSOLES {
        let ask = |label: &str| {
            let mut host = Host {
                pause: open(support, &Options::default()),
                naming: Naming::default(),
                options: Options::default(),
            };
            host.open_row(label)
        };
        assert!(ask("IG_PAUSE_REST").restart, "{console}");
        assert!(ask("IG_PAUSE_QUIT").quit, "{console}");
        assert!(ask("IG_PAUSE_CONT").resume, "{console}");
    }
}

#[test]
fn the_races_view_does_not_write_over_a_picked_one() {
    let mut pick = ViewPick::new(CameraView::Close);
    // The row picked another view while the race still has its own.
    assert_eq!(pick.taken(CameraView::Close), None);
    assert_eq!(pick.taken(CameraView::Far), Some(CameraView::Far));
    assert_eq!(pick.taken(CameraView::Far), None);
}

#[test]
fn a_view_chosen_with_select_is_on_the_row_as_the_pages_open() {
    for (console, support) in CONSOLES {
        let mut options = Options::default();
        options.graphics.camera_view = CameraView::Close;
        let mut view = ViewPick::new(CameraView::Close);
        let (pause, taken) = open_on(support, &mut options, &mut view, CameraView::Internal);
        assert!(taken, "{console}");
        assert_eq!(options.graphics.camera_view, CameraView::Internal);
        assert_eq!(
            pause.menu().value_of("graphics.camera_view"),
            Some(CameraView::Internal.to_string().as_str()),
            "{console}"
        );
        // Taken once: the row's own change is not written over by the parked race.
        let (_, again) = open_on(support, &mut options, &mut view, CameraView::Internal);
        assert!(!again, "{console}");
    }
}

#[test]
fn a_pause_tree_is_built_once_for_a_race_and_worded_again_in_another_language() {
    let english = pause_words();
    let other = pause_words_saying("autre ");
    for (console, support) in CONSOLES {
        let mut trees = PauseTrees::default();
        let mut labels = |strings: &StringTable, mode: &str, language: &str| {
            let menu = trees
                .menu(support, strings, oag_pulse::TITLE, mode, language)
                .expect("the pause page");
            let entries = &menu.page().entries;
            entries
                .iter()
                .map(|entry| entry.label().to_string())
                .collect::<Vec<_>>()
        };
        let first = labels(&english, "single_race", "English");
        assert_eq!(first.len(), 4, "{console}: {first:?}");
        // The same race: the tree held is copied, whatever words it is handed.
        assert_eq!(labels(&other, "single_race", "English"), first, "{console}");
        // Another language, and another mode, are built again.
        let worded = labels(&other, "single_race", "Autre");
        assert!(
            worded.iter().all(|row| row.starts_with("autre ")),
            "{worded:?}"
        );
        assert_eq!(labels(&english, "time_trial", "Autre"), first, "{console}");
    }
}

#[test]
fn the_pause_pages_name_the_3dss_buttons_too() {
    let mut menu = pause_menu(
        CONSOLES[0].1,
        &pause_words(),
        oag_pulse::TITLE,
        "single_race",
    )
    .expect("the pause page");
    n3ds_drive::buttons::relabel(&mut menu);
    let options = Options::default();
    let mut host = Host {
        pause: Pause::open(
            menu,
            &mut options.clone(),
            &mut ViewPick::new(options.graphics.camera_view),
            options.graphics.camera_view,
            oag_pulse::TITLE,
        )
        .0,
        naming: Naming::default(),
        options,
    };
    host.open_row("OPT_GAME_OPT");
    host.open_row("CONTROLS");
    host.open_row("BUTTONS");
    let labels: Vec<String> = host
        .pause
        .menu()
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
    assert_eq!(labels[1..], ["B", "X"], "{labels:?}");
}

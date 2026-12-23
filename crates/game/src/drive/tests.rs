use super::script::{MouseBtn, WheelMod};
use super::*;
use oag_gameplay::input::Button;

fn rows(spec: &[(&str, Option<&str>, Option<&str>)]) -> Vec<Row> {
    spec.iter()
        .enumerate()
        .map(|(index, (label, id, setting))| Row {
            index,
            id: id.map(str::to_string),
            label: (*label).to_string(),
            kind: "action",
            setting: setting.map(str::to_string),
            enabled: true,
            ..Row::default()
        })
        .collect()
}

fn screen(focus: usize, step: Option<(&'static str, &'static str)>, rows: Vec<Row>) -> Screen {
    let row = &rows[focus];
    Screen {
        kind: "page".into(),
        id: "race".into(),
        focus: Some(Focus {
            index: focus,
            id: row.id.clone(),
            label: row.label.clone(),
            setting: row.setting.clone(),
        }),
        step,
        rows,
        ..Screen::default()
    }
}

#[test]
fn a_script_parses_every_step_with_its_line() {
    let script = Script::parse(
        "until stage=menu within 99  # boot\nselect \"LAUNCH RACE\"; press cross down\nset race.mode=time_trial\nticks 5\nscreenshot a.png\ndrop \"a b.png\"\nexpect page!=race\nconfig controls.menu_back=circle\nquit",
    )
    .unwrap();
    let kinds: Vec<String> = script
        .steps
        .iter()
        .map(|(n, s)| format!("{n}:{s}"))
        .collect();
    assert_eq!(kinds.len(), 10);
    assert_eq!(kinds[8], "8:config controls.menu_back=circle");
    assert_eq!(kinds[6], "6:drop a b.png");
    assert_eq!(kinds[0], "1:until stage=menu within 99");
    assert_eq!(kinds[1], "2:select \"LAUNCH RACE\" within 1800");
    assert!(matches!(&script.steps[2].1, Step::Press(b) if b == &[Button::Cross, Button::Down]));
    assert!(
        matches!(&script.steps[3].1, Step::Set { setting, value, .. } if setting == "race.mode" && value == "time_trial")
    );
}

#[test]
fn a_wait_is_milliseconds_of_wall_time_and_prints_back() {
    let script = Script::parse("wait 2000\nticks 5").unwrap();
    assert!(matches!(script.steps[0].1, Step::Wait(2000)));
    assert_eq!(script.steps[0].1.to_string(), "wait 2000");
    for text in ["wait", "wait soon", "wait 1 2"] {
        assert!(Script::parse(text).is_err(), "{text:?}");
    }
}

#[test]
fn a_bad_script_names_its_line_and_the_fault() {
    for (text, fragment) in [
        ("press cross\nfly away", "line 2"),
        ("until nonsense=1", "not a state key"),
        ("press wibble", "not a button"),
        ("press circle@0", "seat 0 is the keyboard"),
        ("press circle@x", "not a seat number"),
        ("press circle@1 cross", "all plain or all"),
        ("press wibble@1", "not a button"),
        ("select a b", "one row"),
        ("config controls.menu_back", "not setting=value"),
        ("config a=b c=d", "one setting=value"),
        ("config graphics.renderer=vulkan", "does not apply"),
        ("config display.window_mode=borderless", "does not apply"),
        (
            "config controls.menu_back=bad",
            "takes original, circle, triangle",
        ),
        ("until stage=menu within soon", "not a number"),
        ("select \"open", "never closed"),
    ] {
        let why = Script::parse(text).unwrap_err();
        assert!(why.contains(fragment), "{text:?} -> {why}");
    }
}

#[test]
fn selecting_walks_down_a_list_and_finds_the_forward_button_by_pressing() {
    let list = rows(&[
        ("A", Some("a"), None),
        ("B", None, Some("x.b")),
        ("C", Some("c"), None),
    ]);
    let mut select = Select::new("c");
    // The screen does not say which way is forward: Down is tried first, and moves.
    assert_eq!(
        select.next(&screen(0, None, list.clone())),
        Ok(Next::Press(Button::Down))
    );
    assert_eq!(
        select.next(&screen(1, None, list.clone())),
        Ok(Next::Press(Button::Down))
    );
    assert_eq!(select.next(&screen(2, None, list)), Ok(Next::Done));
}

#[test]
fn a_press_that_moves_nothing_tries_the_next_direction() {
    let list = rows(&[("A", Some("a"), None), ("B", Some("b"), None)]);
    let mut select = Select::new("b");
    assert_eq!(
        select.next(&screen(0, None, list.clone())),
        Ok(Next::Press(Button::Down))
    );
    // A strip: Down did nothing, so Right is tried.
    assert_eq!(
        select.next(&screen(0, None, list.clone())),
        Ok(Next::Press(Button::Right))
    );
    assert_eq!(select.next(&screen(1, None, list)), Ok(Next::Done));
}

#[test]
fn a_screen_that_names_its_buttons_is_not_probed() {
    let list = rows(&[("A", Some("a"), None), ("B", Some("b"), None)]);
    let mut select = Select::new("b");
    assert_eq!(
        select.next(&screen(0, Some(("right", "left")), list)),
        Ok(Next::Press(Button::Right))
    );
}

#[test]
fn a_row_that_is_not_there_waits_naming_the_rows_that_are() {
    let list = rows(&[("A", Some("a"), None), ("B", None, Some("x.b"))]);
    let Ok(Next::Wait(why)) = Select::new("zzz").next(&screen(0, None, list)) else {
        panic!("a row a scan may yet add is waited for");
    };
    assert!(
        why.contains("no row \"zzz\"") && why.contains("\"a\"") && why.contains("\"x.b\""),
        "{why}"
    );
}

#[test]
fn a_row_is_found_by_id_setting_action_label_or_index() {
    let mut list = rows(&[
        ("Alpha", Some("a"), None),
        ("Beta", None, Some("x.b")),
        ("GO", None, None),
    ]);
    list[2].action = Some("launch_race".into());
    let s = screen(0, None, list);
    for target in ["a", "x.b", "beta", "#1", "launch_race"] {
        assert!(Select::new(target).row(&s).is_some(), "{target}");
    }
}

#[test]
fn a_choice_is_stepped_until_it_reads_the_value_and_refuses_one_it_lacks() {
    let mut list = rows(&[("MODE", None, Some("race.mode"))]);
    list[0].kind = "choice";
    list[0].values = vec![
        Opt {
            value: "a".into(),
            label: "Alpha".into(),
            unavailable: None,
        },
        Opt {
            value: "b".into(),
            label: "Beta".into(),
            unavailable: None,
        },
        Opt {
            value: "/x/c.toml".into(),
            label: "C".into(),
            unavailable: Some("still checking".into()),
        },
    ];
    list[0].value = Some("a".into());
    let mut set = SetChoice::new("race.mode", "Beta");
    assert_eq!(
        set.next(&screen(0, None, list.clone())),
        Ok(Next::Press(Button::Right))
    );
    list[0].value = Some("b".into());
    assert_eq!(set.next(&screen(0, None, list.clone())), Ok(Next::Done));
    let Ok(Next::Wait(why)) =
        SetChoice::new("race.mode", "c.toml").next(&screen(0, None, list.clone()))
    else {
        panic!(
            "an option that cannot be used yet is waited for, and a file is named by its file name"
        );
    };
    assert!(why.contains("cannot use it yet: still checking"), "{why}");
    let Ok(Next::Wait(why)) = SetChoice::new("race.mode", "gamma").next(&screen(0, None, list))
    else {
        panic!("a value the row lacks is waited for, in case a thread is still filling the list");
    };
    assert!(
        why.contains("does not offer") && why.contains("a=\"Alpha\""),
        "{why}"
    );
}

#[test]
fn a_state_line_is_json_and_a_condition_reads_it() {
    let state = State {
        tick: 7,
        stage: "menu".into(),
        page: Some("race".into()),
        screen: Some(screen(0, None, rows(&[("START", Some("go"), None)]))),
        ..State::default()
    };
    let line = state.to_line();
    assert!(
        line.starts_with("{\"tick\":7,\"stage\":\"menu\",\"page\":\"race\""),
        "{line}"
    );
    let script = Script::parse("expect focus=go page=RACE stage!=race").unwrap();
    let Step::Expect { conds } = &script.steps[0].1 else {
        panic!()
    };
    assert!(state.satisfies(conds));
    assert!(state.same_as(&State {
        tick: 99,
        ..state.clone()
    }));
}

#[test]
fn touch_steps_parse_and_name_what_is_wrong() {
    use script::Touch;
    let script = Script::parse(
        "touch tap 10 20\ntouch drag 0 0 100 50 8\ntouch pinch 600 300 80 160 12\ntouch twist 600 300 90 0 45 10",
    )
    .unwrap();
    let steps: Vec<&Step> = script.steps.iter().map(|(_, s)| s).collect();
    assert_eq!(steps[0], &Step::Touch(Touch::Tap { x: 10.0, y: 20.0 }));
    assert_eq!(
        steps[1],
        &Step::Touch(Touch::Drag {
            from: (0.0, 0.0),
            to: (100.0, 50.0),
            ticks: 8
        })
    );
    assert!(matches!(steps[2], Step::Touch(Touch::Pinch { r1, .. }) if *r1 == 160.0));
    assert!(matches!(steps[3], Step::Touch(Touch::Twist { a1, .. }) if *a1 == 45.0));
    for text in [
        "touch",
        "touch wave",
        "touch tap 1",
        "touch drag a b c d 1",
        "touch pinch 1 2 3 4 x",
    ] {
        assert!(Script::parse(text).is_err(), "{text:?}");
    }
    // Printed back, a step parses to itself.
    for (_, step) in &script.steps {
        let again = Script::parse(&step.to_string()).unwrap();
        assert_eq!(&again.steps[0].1, step);
    }
}

#[test]
fn config_takes_every_value_of_the_settings_it_applies_and_no_other() {
    use oag_display::display::ScenerySort;
    for (setting, values) in crate::drive::script::CONFIG_SETTINGS {
        let named: Vec<&str> = match *setting {
            "controls.menu_back" => oag_title::prompts::MenuBack::ALL
                .iter()
                .map(|choice| choice.name())
                .collect(),
            "graphics.scenery_sort" => [ScenerySort::Original, ScenerySort::Depth]
                .iter()
                .map(|sort| sort.name())
                .collect(),
            "graphics.perf_overlay" => {
                use oag_present::perf::Overlay;
                [Overlay::Off, Overlay::Fps, Overlay::Pacing, Overlay::Dev]
                    .iter()
                    .map(|mode| mode.name())
                    .collect()
            }
            "stereo.mode" => vec!["on", "off"],
            other => panic!("{other}: a setting this test does not know"),
        };
        assert_eq!(&named[..], *values);
        for value in *values {
            assert!(
                crate::drive::Script::parse(&format!("config {setting}={value}")).is_ok(),
                "{setting}={value}"
            );
        }
    }
}

/// The pointer steps that reach a craft's wheel zoom and drag turn.
#[test]
fn a_wheel_and_a_drag_parse_and_print_back() {
    let script = Script::parse("wheel -5; drag 120 -40").unwrap();
    assert_eq!(
        script.steps[0].1,
        Step::Wheel {
            m: WheelMod::Plain,
            detents: -5
        }
    );
    assert_eq!(
        script.steps[1].1,
        Step::Drag {
            button: MouseBtn::Left,
            dx: 120.0,
            dy: -40.0
        }
    );
    assert!(Script::parse("wheel x").is_err() && Script::parse("drag 1").is_err());
    for (_, step) in &script.steps {
        assert_eq!(&Script::parse(&step.to_string()).unwrap().steps[0].1, step);
    }
}

/// The photo-mode pointer steps: named buttons, modified wheels, held
/// buttons and a named EFFECTS row all parse and print back.
#[test]
fn the_photo_pointer_steps_parse_and_print_back() {
    let script = Script::parse(
        "click right; mbutton middle down; mbutton middle up; \
         wheel ctrl 3; wheel shift -2; drag middle 10 20; \
         mouse-rel 5 -5; fxrow exposure",
    )
    .unwrap();
    let steps: Vec<&Step> = script.steps.iter().map(|(_, step)| step).collect();
    assert_eq!(
        steps[0],
        &Step::Click {
            button: MouseBtn::Right
        }
    );
    assert_eq!(
        steps[1],
        &Step::MButton {
            button: MouseBtn::Middle,
            down: true
        }
    );
    assert_eq!(
        steps[2],
        &Step::MButton {
            button: MouseBtn::Middle,
            down: false
        }
    );
    assert_eq!(
        steps[3],
        &Step::Wheel {
            m: WheelMod::Ctrl,
            detents: 3
        }
    );
    assert_eq!(
        steps[4],
        &Step::Wheel {
            m: WheelMod::Shift,
            detents: -2
        }
    );
    assert_eq!(
        steps[5],
        &Step::Drag {
            button: MouseBtn::Middle,
            dx: 10.0,
            dy: 20.0
        }
    );
    assert_eq!(steps[6], &Step::MouseRel { dx: 5.0, dy: -5.0 });
    assert_eq!(steps[7], &Step::FxRow("exposure".to_string()));
    for (_, step) in &script.steps {
        assert_eq!(&Script::parse(&step.to_string()).unwrap().steps[0].1, step);
    }
    assert!(Script::parse("mbutton sideways down").is_err());
    assert!(Script::parse("wheel alt 2").is_err());
    assert!(Script::parse("fxrow").is_err());
}

#[test]
fn a_press_can_name_the_seat_that_taps() {
    let script = Script::parse("press circle@1 cross@2").unwrap();
    assert!(matches!(
        &script.steps[0].1,
        Step::SeatPress(taps) if taps == &[(1, Button::Circle), (2, Button::Cross)]
    ));
}

#[test]
fn a_wait_on_the_races_own_state_needs_no_pace_and_one_on_a_worker_does() {
    let waits = |text: &str| {
        let script = Script::parse(&format!("until {text}")).expect("parses");
        let Step::Until { conds, .. } = &script.steps[0].1 else {
            panic!("an until step");
        };
        waits_on_the_race_alone(conds)
    };
    assert!(waits("sim_tick=3000"));
    assert!(waits("endrace=photo"));
    assert!(!waits("endrace_option=ER_RETURN_GRID"));
    assert!(!waits("background_reads=idle"));
    assert!(!waits("sim_tick=3000 foliage_pending=0"));
    assert!(!waits("replay=playing"));
    assert!(!waits_on_the_race_alone(&[]));
}

#[test]
fn a_counter_that_stepped_past_the_tick_still_satisfies_at_least() {
    let script = Script::parse("until sim_tick>=600").expect("parses");
    let Step::Until { conds, .. } = &script.steps[0].1 else {
        panic!("an until step");
    };
    let held = |tick: &str| conds[0].holds(&[tick.to_string()]);
    assert!(!held("599"));
    assert!(held("600"));
    assert!(held("602"));
    assert!(!conds[0].holds(&[]));
    assert_eq!(conds[0].to_string(), "sim_tick>=600");
    assert!(waits_on_the_race_alone(conds));
    assert!(Script::parse("until stage>=race").is_err());
}

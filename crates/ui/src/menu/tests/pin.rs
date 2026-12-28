//! The shipped tree's SPEED CLASS row in Zone and Detonator: greyed, inert, and reading the
//! mode's word in place of a class: `super::super::pin`.

use super::*;
use crate::language::StringTable;

const CLASS: &str = "race.class";
const MODE: &str = "race.mode";

/// The shipped RACE page with every mode and Pulse's ladder offered, PHANTOM stored.
fn race_page(strings: &StringTable) -> Menu {
    let mut definition = Definition::built_in(strings).expect("the built-in menu parses");
    definition.relabel_from_disc(strings);
    let mut menu = Menu::new(definition);
    assert!(menu.open("race"));
    menu.supply(
        ValueSource::RaceModes,
        &mode_choices(strings, &oag_race::Mode::ALL),
    );
    let ladder: Vec<Choice> = ["venom", "flash", "rapier", "phantom"]
        .map(|name| Choice::labelled(name, name.to_uppercase()))
        .into();
    menu.supply(ValueSource::SpeedClasses, &ladder);
    assert!(menu.seed(CLASS, &Value::Text("phantom".to_string())));
    menu
}

fn in_mode(menu: &mut Menu, mode: oag_race::Mode) -> (bool, String, Option<Value>) {
    assert!(menu.seed(MODE, &Value::Text(mode.name().to_string())));
    let entry = menu
        .page()
        .entries
        .iter()
        .find(|entry| entry.setting() == Some(CLASS))
        .expect("the RACE page has a SPEED CLASS row");
    (
        menu.is_disabled(entry),
        menu.shown(entry)
            .expect("the row shows something")
            .to_string(),
        entry.chosen(),
    )
}

/// Zone and Detonator grey the row and word it `ZONE`; any other mode shows the stored class,
/// which neither of those two moved.
#[test]
fn speed_class_reads_zone_and_is_inert_in_zone_and_detonator() {
    use oag_race::Mode;
    let mut menu = race_page(&StringTable::default());
    let stored = Some(Value::Text("phantom".to_string()));
    for mode in Mode::ALL {
        let (inert, shown, held) = in_mode(&mut menu, mode);
        let fixed = matches!(mode, Mode::Zone | Mode::Detonator | Mode::ZoneBattle);
        assert_eq!(
            fixed,
            mode.fixed_class().is_some(),
            "{mode:?}: row and race agree"
        );
        assert_eq!(inert, fixed, "{mode:?}");
        // Zone Battle's Racebox reads `NONE` there, the others `ZONE`.
        let word = match mode {
            Mode::ZoneBattle => "NONE",
            _ if fixed => "ZONE",
            _ => "PHANTOM",
        };
        assert_eq!(shown, word, "{mode:?}");
        assert_eq!(held, stored, "{mode:?}: the pick is untouched");
    }
}

/// Left and right on the greyed row move nothing.
#[test]
fn the_pinned_speed_class_row_cannot_be_stepped() {
    let mut menu = race_page(&StringTable::default());
    let at = menu
        .page()
        .entries
        .iter()
        .position(|entry| entry.setting() == Some(CLASS))
        .expect("a SPEED CLASS row");
    in_mode(&mut menu, oag_race::Mode::Zone);
    while menu.selected() != at {
        press(&mut menu, &[Button::Down]);
    }
    let mut events = press(&mut menu, &[Button::Right]);
    events.extend(press(&mut menu, &[Button::Left]));
    assert_eq!(events, Vec::new());
    assert_eq!(in_mode(&mut menu, oag_race::Mode::SingleRace).1, "PHANTOM");
}

/// The booted title's own `Zone` words the row over the project's.
#[test]
fn the_discs_word_for_zone_wins_over_ours() {
    let mut strings = StringTable::default();
    strings.merge(
        [("Zone".to_string(), "Zone".to_string())]
            .into_iter()
            .collect(),
    );
    let mut menu = race_page(&strings);
    assert_eq!(in_mode(&mut menu, oag_race::Mode::Zone).1, "Zone");
}

/// A pin takes `shows` or `label`, never both and never neither.
#[test]
fn a_pin_takes_exactly_one_of_shows_and_label() {
    let tree = |pin: &str| {
        let text = format!(
            r#"
            toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }}
            root = "main"
            [[page]]
            id = "main"
            title = "MAIN"
            [[page.entry]]
            kind = "choice"
            label = "A"
            setting = "a"
            values = ["x", "y"]
            pinned = [{{ setting = "a", value = "x", {pin} }}]
            "#
        );
        Definition::parse(&text, &StringTable::default())
    };
    assert!(tree(r#"shows = "y""#).is_ok());
    assert!(tree(r#"label = "Z""#).is_ok());
    for bad in [
        r#"shows = "y", label = "Z""#,
        r#"shows = "y", string_id = "OAG_X""#,
        r#"disc_string_id = "Zone""#,
    ] {
        assert!(tree(bad).is_err(), "{bad}");
    }
}

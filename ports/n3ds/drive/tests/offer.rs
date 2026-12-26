//! A disc's own offer races: what the menu lists of a Pulse and a Pure image loads and ticks,
//! and a Classic circuit of Pure flies its own hull.

use n3ds_drive::disc_offer;
use n3ds_drive::field::{Field, hull_entry};
use n3ds_drive::menu::choice;
use n3ds_drive::pure_results::Pages;
use oag_gameplay::input::InputSnapshot;
use oag_raceplay::front::Offer;

fn offer_of(name: &str) -> (String, Offer) {
    let image = oag_testdata::image(name).expect("the image");
    let image = image.to_str().expect("a path").to_string();
    let offer = Offer::parse(&disc_offer::choices(&image).expect("choices")).expect("offer");
    (image, offer)
}

/// The countdown's words as the HUD frame says them, `READY` typed in and `GO` whole.
fn says_the_start_words(field: &mut Field) {
    let Some(oag_title::hud::StartCountdown::Rings(art)) = field.hud.art.start_countdown else {
        panic!("the ringed countdown");
    };
    let said = |field: &Field, word: &str| {
        let frame = field.hud_frame().expect("a HUD");
        [
            &frame.hud_text,
            &frame.small_text,
            &frame.default_text,
            &frame.skin_text,
        ]
        .iter()
        .flat_map(|list| list.iter())
        .any(|draw| matches!(draw, oag_ui::frontend::Draw::Text { text, .. } if text == word))
    };
    for (tick, id) in [(art.ready_tick + 40, art.ready_string), (art.go_tick + 2, art.go_string)] {
        while field.race.core.sim.world.tick < tick {
            field.tick(InputSnapshot::default());
        }
        let word = field.hud.strings.get(id).expect("the word").to_string();
        assert!(said(field, &word), "{word} at tick {tick}");
    }
}

/// The first pick races and ticks.
fn races(image: &str, offer: &Offer) -> Field {
    let mut pick = offer.first();
    pick.mode = oag_race::Mode::SingleRace.name().into();
    let mut field = Field::load(image, &choice(&pick, offer)).expect("the race");
    for _ in 0..60 {
        field.tick(InputSnapshot::default());
    }
    field
}

#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn pure_offers_five_classes_no_lists_and_races() {
    let (image, offer) = offer_of("pure-psp-eu.chd");
    let classes: Vec<_> = offer.classes.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(classes, ["VECTOR", "VENOM", "FLASH", "RAPIER", "PHANTOM"]);
    assert!(offer.kills.is_empty() && offer.weapons.is_empty());
    let mut pure = races(&image, &offer);
    says_the_start_words(&mut pure);
}

#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn a_pure_classic_circuit_flies_the_classic_hull() {
    let (image, offer) = offer_of("pure-psp-eu.chd");
    let found = offer.circuits.iter().find_map(|circuit| {
        let mut pick = offer.first();
        pick.circuit.clone_from(&circuit.id);
        let field = Field::load(&image, &choice(&pick, &offer)).expect("the race");
        field.circuit_hull.map(|hull| (field, hull))
    });
    let (field, hull) = found.expect("a circuit that swaps the hull");
    assert_eq!(
        hull_entry(
            field.title,
            oag_race::Mode::SingleRace,
            "Feisar",
            field.circuit_hull
        ),
        format!(r"Data\Ships\Feisar\{hull}.vex")
    );
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn pulse_offers_its_lists_and_races() {
    let (image, offer) = offer_of("pulse-psp-eu.chd");
    assert!(!offer.kills.is_empty() && !offer.weapons.is_empty());
    races(&image, &offer);
}

/// Pure's `All Player Results` names each craft's team as the disc's definition labels it,
/// not by the ship directory's id (`AG_Systems`).
#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn pure_results_name_the_teams_as_the_definition_does() {
    let (image, offer) = offer_of("pure-psp-eu.chd");
    let support = include_str!("../../../psp/race/menu-support.txt");
    let title = offer.title();
    let shell =
        n3ds_drive::shell::load(&image, support, title, &mut Vec::new()).expect("the front end");
    let mut field = races(&image, &offer);
    field.race.core.sim.set_autopilot(true);
    let slot = field.race.core.player_slot();
    while !field.race.core.sim.world.race[slot].finished {
        assert!(field.race.core.sim.world.tick < 30_000, "the lap never ends");
        field.tick(InputSnapshot::default());
    }
    let source = shell.pure_pages.expect("Pure's pages");
    let loaded = source
        .read(&image, title, &shell.strings)
        .expect("the pages read");
    let mut pages = Pages::of(&field, std::rc::Rc::new(loaded), &shell.strings);
    let later = field.race.core.sim.world.tick + 100;
    pages.press(&mut oag_core::buttons::Input::default(), true, later);
    let words: Vec<String> = pages
        .list(&shell.strings)
        .iter()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Text { text, .. } => Some(text.to_uppercase()),
            _ => None,
        })
        .collect();
    assert!(words.iter().any(|word| word == "AG SYSTEMS"), "{words:?}");
    assert!(!words.iter().any(|word| word.contains('_')), "{words:?}");
}

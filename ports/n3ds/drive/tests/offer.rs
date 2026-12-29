//! A disc's own offer races: what the menu lists of a Pulse and a Pure image loads and ticks,
//! and a Classic circuit of Pure flies its own hull.

use n3ds_drive::disc_offer;
use n3ds_drive::field::{Choice, Field, options};
use n3ds_drive::menu::choice;
use n3ds_drive::pure_results::Pages;
use oag_gameplay::input::InputSnapshot;
use oag_raceplay::front::Offer;
use oag_raceplay::hull_entry;

fn offer_of(name: &str) -> (String, Offer) {
    let image = oag_testdata::image(name).expect("the image");
    let image = image.to_str().expect("a path").to_string();
    let offer = Offer::parse(&disc_offer::choices(&image, None).expect("choices")).expect("offer");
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
    for (tick, id) in [
        (art.ready_tick + 40, art.ready_string),
        (art.go_tick + 2, art.go_string),
    ] {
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
    let found = offer.circuits.race.iter().find_map(|circuit| {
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
    let shell = n3ds_drive::shell::load(&image, support, title, None, &mut Vec::new())
        .expect("the front end");
    let mut field = races(&image, &offer);
    field.race.core.sim.set_autopilot(true);
    let slot = field.race.core.player_slot();
    while !field.race.core.sim.world.race[slot].finished {
        assert!(
            field.race.core.sim.world.tick < 30_000,
            "the lap never ends"
        );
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

/// The Zone CIRCUIT list is the desktop's, on each disc: Pulse's sixteen with a Zone
/// environment, Pure's own four.
#[test]
#[ignore = "needs Wipeout Pulse and Pure disc images in data/images/"]
fn each_disc_offers_the_desktops_zone_circuits() {
    const PULSE: [&str; 16] = [
        "16_Track", "32_Track", "03_Track", "19_Track", "10_Track", "26_Track", "21_Track",
        "05_Track", "04_Track", "20_Track", "30_Track", "14_Track", "17_Track", "01_Track",
        "13_Track", "29_Track",
    ];
    const PURE: [&str; 4] = ["Zone 1", "Zone 2", "Zone 3", "Zone 4"];
    for (name, expected) in [
        ("pulse-psp-eu.chd", &PULSE[..]),
        ("pulse-psp-usa.chd", &PULSE[..]),
        ("pure-psp-eu.chd", &PURE[..]),
    ] {
        let (image, offer) = offer_of(name);
        let listed: Vec<&str> = offer
            .circuits
            .zone
            .iter()
            .map(|item| item.id.as_str())
            .collect();
        assert_eq!(listed, expected, "{name}");
        let opened = oag_source::title::open_source(&image, Vec::new(), Vec::new()).expect("disc");
        let title = opened.title;
        let documents = oag_raceplay::catalogue::documents(
            &mut { opened.archives },
            &[title.plugin_definition],
        );
        let archives = oag_assets::Archives::open(&image, title).expect("archives");
        let (desktop, _) = oag_raceplay::catalogue::zone::tracks(
            |entry| archives.locate(entry).is_some(),
            title.race.zone,
            &documents,
        );
        let desktop: Vec<&str> = desktop.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(listed, desktop, "{name}");
    }
}

/// Every Zone circuit of Pure's loads and ticks: three of them no port reached before.
#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn pures_four_zone_circuits_race() {
    let (image, offer) = offer_of("pure-psp-eu.chd");
    for circuit in offer.circuits.zone.clone() {
        let mut pick = offer.first();
        pick.mode = oag_race::Mode::Zone.name().into();
        pick.circuit.clone_from(&circuit.id);
        let choice = choice(&pick, &offer);
        assert_eq!(choice.track, circuit.entry);
        let mut field = Field::load(&image, &choice).expect("the race");
        for _ in 0..60 {
            field.tick(InputSnapshot::default());
        }
    }
}

#[test]
#[ignore = "needs Wipeout Pulse and Pure disc images in data/images/"]
fn each_disc_opens_the_console_in_every_language_the_desktop_offers() {
    for name in [
        "pulse-psp-eu.chd",
        "pulse-psp-usa.chd",
        "pure-psp-eu.chd",
        "pure-psp-usa.chd",
    ] {
        let image = oag_testdata::image(name).expect("the image");
        let image = image.to_str().expect("a path");
        let title = oag_source::title::open_server_source(image, Vec::new(), Vec::new())
            .expect("the disc opens")
            .title;
        let load = |preferred| {
            n3ds_drive::shell::load(
                image,
                n3ds_drive::menu::SUPPORT,
                title,
                preferred,
                &mut Vec::new(),
            )
            .expect("the menu reads")
        };
        let shell = load(None);
        assert!(shell.languages.len() > 1 || name.contains("usa"), "{name}");
        assert!(shell.warning.is_some(), "{name}: no save notice");
        for language in &shell.languages {
            let mut spoken = load(Some(language.value.as_str()));
            assert_eq!(spoken.language, language.value, "{name}");
            let opened_again = disc_offer::choices(image, Some(&language.value)).expect("choices");
            let reused = disc_offer::choices_from(&mut spoken.archives, title, &spoken.strings)
                .expect("choices of the menu's own source");
            assert_eq!(reused, opened_again, "{name} {}", language.value);
            let offer = Offer::parse(&reused).expect("offer");
            assert!(!offer.circuits.race.is_empty(), "{name} {}", language.value);
        }
        if let Some(french) = shell.languages.iter().find(|one| one.value == "French") {
            assert_eq!(
                load(Some(&french.value))
                    .strings
                    .get("OAG_OPTIONS_LANGUAGE"),
                Some("LANGUE"),
                "{name}"
            );
        }
    }
}

/// The ports frame a race from the player team's `handlingstats.xml`, read from the disc.
/// Pulse's Zone craft is the team's own ship, so the desktop's Zone race must frame from the same five blocks
/// (`docs/gameplay/race-modes.md`, "Pure's Zone cameras are `Zone_01`'s own").
#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_pulse_zone_race_frames_from_the_file_the_ports_read() {
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    let choice = Choice {
        mode: oag_race::Mode::Zone,
        ..Choice::default()
    };
    let desktop = oag_raceplay::load_sim(&options(image, &choice))
        .expect("the Zone race loads")
        .stats;
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new()).expect("opens");
    let dir = disc.title.race.handling_dir_for(&choice.team);
    let entry = format!(r"{dir}\{}\handlingstats.xml", choice.team);
    let file = disc.archives.read_name(&entry).expect("the team's file");
    let ports = oag_tables::handling::from_blob(&file).expect("the file parses");
    assert_eq!(desktop.internal_camera, ports.internal_camera);
    assert_eq!(desktop.backward_camera, ports.backward_camera);
    assert_eq!(desktop.bonnet_camera, ports.bonnet_camera);
    assert_eq!(desktop.external_camera_far, ports.external_camera_far);
    assert_eq!(desktop.external_camera_close, ports.external_camera_close);
}

/// A change of language redoes the words alone where the faces stay. In every language of every
/// disc that gives the front end a fresh load would: strings, menu tree, footer, results
/// screens, and the faces and sheet it keeps.
#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn a_reworded_front_end_is_the_one_loaded_again() {
    for name in [
        "pulse-psp-eu.chd",
        "pulse-psp-usa.chd",
        "pure-psp-eu.chd",
        "pure-psp-usa.chd",
    ] {
        let image = oag_testdata::image(name).expect("the image");
        let image = image.to_str().expect("a path");
        let title = oag_source::title::open_server_source(image, Vec::new(), Vec::new())
            .expect("the disc opens")
            .title;
        let load = |preferred| {
            n3ds_drive::shell::load(
                image,
                n3ds_drive::menu::SUPPORT,
                title,
                preferred,
                &mut Vec::new(),
            )
            .expect("the menu reads")
        };
        let first = load(None);
        let from = n3ds_drive::shell::Worded {
            plugins: &first.plugins,
            language: &first.language,
            layout: &first.layout,
        };
        let mut reworded = Vec::new();
        for language in &first.languages {
            let mut archives =
                oag_assets::Archives::open(image, title).expect("the disc opens again");
            let words = n3ds_drive::shell::reword(
                &mut archives,
                n3ds_drive::menu::SUPPORT,
                title,
                &from,
                Some(&language.value),
                &mut Vec::new(),
            )
            .expect("the words read");
            let Some(words) = words else {
                continue;
            };
            reworded.push(language.value.clone());
            let fresh = load(Some(language.value.as_str()));
            let at = format!("{name} {}", language.value);
            assert_eq!(words.language, fresh.language, "{at}");
            assert_eq!(words.strings, fresh.strings, "{at}");
            assert_eq!(words.definition, fresh.definition, "{at}");
            assert_eq!(
                format!("{:?}", words.legend),
                format!("{:?}", fresh.legend),
                "{at}"
            );
            assert_eq!(words.end_race.is_some(), fresh.end_race.is_some(), "{at}");
            if let (Some(a), Some(b)) = (&words.end_race, &fresh.end_race) {
                assert_eq!(
                    format!("{:?} {:?} {:?}", a.results, a.menu, a.rewards),
                    format!("{:?} {:?} {:?}", b.results, b.menu, b.rewards),
                    "{at}"
                );
            }
            assert_eq!(fresh.placed, first.placed, "{at}");
            assert_eq!(fresh.body_role, first.body_role, "{at}");
            for (slot, (a, b)) in fresh.atlases.iter().zip(&first.atlases).enumerate() {
                let drawn = |atlas: &oag_ui::font::Atlas| {
                    (
                        atlas.line_height,
                        atlas.coverage.clone(),
                        atlas.luma.clone(),
                    )
                };
                assert!(
                    a.as_ref().map(drawn) == b.as_ref().map(drawn),
                    "{at}: face {slot}"
                );
            }
        }
        println!("{name}: reworded {reworded:?} of {}", first.languages.len());
        assert!(reworded.len() >= 2, "{name}: {reworded:?}");
    }
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn the_screen_size_percent_draws_the_hud_in_toward_the_middle() {
    let (image, offer) = offer_of("pulse-psp-eu.chd");
    let mut field = races(&image, &offer);
    let furthest = |field: &Field| {
        let frame = field.hud_frame().expect("a HUD");
        let [wide, high] = field.hud.space.size.into();
        frame
            .sprites
            .iter()
            .map(|sprite| match sprite {
                oag_ui::frontend::Draw::Sprite { rect, .. } => {
                    (rect[0] + rect[2] / 2.0 - wide / 2.0).abs()
                        + (rect[1] + rect[3] / 2.0 - high / 2.0).abs()
                }
                _ => 0.0,
            })
            .fold(0.0, f32::max)
    };
    let full = furthest(&field);
    field.set_screen_size(Some(80));
    let inset = furthest(&field);
    assert!((inset - full * 0.8).abs() < 0.5, "{full} {inset}");
}

#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn hud_style_off_leaves_the_pure_race_without_its_hud() {
    let (image, offer) = offer_of("pure-psp-eu.chd");
    let mut pick = offer.first();
    pick.mode = oag_race::Mode::SingleRace.name().into();
    let mut off = choice(&pick, &offer);
    off.hud_style = Some("OFF".to_string());
    let texts = |field: &Field| {
        let frame = field.hud_frame().expect("a HUD");
        frame.hud_text.len() + frame.small_text.len() + frame.default_text.len()
    };
    let shown = Field::load(&image, &choice(&pick, &offer)).expect("the race");
    let hidden = Field::load(&image, &off).expect("the race");
    assert!(texts(&shown) > 0, "a HUD with words");
    assert_eq!(texts(&hidden), 0);
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn the_camera_rows_reach_the_race_and_a_pad_opens_the_view() {
    use oag_raceplay::front::options::Graphics;
    let (image, offer) = offer_of("pulse-psp-eu.chd");
    let mut field = Field::load(&image, &choice(&offer.first(), &offer)).expect("the race");
    // At rest, so the speed's own widening is out of the angle.
    let angle = |field: &mut Field| {
        let slot = field.race.core.player_slot();
        field.race.core.sim.world.ships[slot]
            .physics
            .body
            .linear_velocity = Default::default();
        let fov = field.fov;
        field.race.camera_picture(fov, 400.0 / 240.0).fov
    };
    let plain = {
        field.load_camera(&Graphics::default());
        angle(&mut field)
    };
    let graphics = Graphics {
        fov: "125".parse().expect("a percent"),
        chase_camera: oag_display::display::ChaseCamera::Original,
        ..Graphics::default()
    };
    field.load_camera(&graphics);
    assert_eq!(
        field.race.chase_camera(),
        oag_display::display::ChaseCamera::Original
    );
    let set = angle(&mut field);
    assert!(set > plain, "{plain} {set}");
    let slot = field.race.core.player_slot();
    for _ in 0..30 {
        field.race.core.sim.world.ships[slot].physics.pad_timer = 1.0;
        field.tick(InputSnapshot::default());
    }
    let boosted = angle(&mut field);
    assert!(boosted > set, "{set} {boosted}");
    field.load_camera(&Graphics {
        boost_fov_kick: "0".parse().expect("off"),
        ..graphics
    });
    field.tick(InputSnapshot::default());
    assert_eq!(angle(&mut field), set);
}

/// Red if the shared options call drops the simulation's rows, the HUD's or the camera's.
#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn the_options_reach_the_race_the_hud_and_the_camera() {
    use oag_raceplay::front::options::Options;
    let (image, offer) = offer_of("pulse-psp-eu.chd");
    let mut field = Field::load(&image, &choice(&offer.first(), &offer)).expect("the race");
    let plain = field.hud_frame().expect("a HUD");
    let mut options = Options::default();
    options.controls.scheme = "novice".to_string();
    options.graphics.fov = "125".parse().expect("a percent");
    options.graphics.hud_safe_area = Some(80);
    field.apply_options(&options);
    assert_eq!(
        field.race.core.sim.control_scheme(),
        oag_gameplay::ControlScheme::Novice
    );
    assert_eq!(field.fov, options.graphics.fov);
    assert_ne!(field.hud_frame().expect("a HUD"), plain);
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn the_pause_rows_reach_the_race_that_goes_on() {
    use oag_display::display::CameraView;
    use oag_raceplay::front::options::Options;
    let (image, offer) = offer_of("pulse-psp-eu.chd");
    let mut field = Field::load(&image, &choice(&offer.first(), &offer)).expect("the race");
    let mut options = Options::default();
    options.apply(&mut field.race.core.sim);
    field.load_camera(&options.graphics);
    let untouched = field.hash();
    field.take_live_choices(&options);
    assert_eq!(field.hash(), untouched);
    options.controls.scheme = "novice".to_string();
    options.controls.pilot_assist = "extreme".to_string();
    options.graphics.camera_view = CameraView::Internal;
    options.graphics.fov = "125".parse().expect("a percent");
    field.take_live_choices(&options);
    assert_eq!(
        field.race.core.sim.control_scheme(),
        oag_gameplay::ControlScheme::Novice
    );
    assert_eq!(
        field.race.core.sim.pilot_assist_level(),
        oag_physics::pilot_assist::Level::Extreme
    );
    assert_eq!(field.race.camera_view(), CameraView::Internal);
    assert_eq!(field.fov, options.graphics.fov);
}

/// What `field` draws of its HUD at SCREEN SIZE `percent`, by the plain list, which remembers
/// nothing. Without the start's word.
fn plain_hud(field: &Field, percent: Option<u8>) -> oag_hud::Frame {
    let hud = &field.hud;
    if hud.hidden {
        return oag_hud::Frame::default();
    }
    let scale = hud.art.safe_area_scale(percent);
    let readout = field.readout();
    let readout = oag_hud::safe_area::anchor_to_craft(&readout, scale, hud.space, None);
    let list = oag_hud::draw_list(&hud.context().expect("a layout"), &readout);
    oag_hud::safe_area::safe_area_frame(list, scale, hud.space.size)
}

/// The HUD kept from picture to picture is the one laid out anew, on every tick of a race of
/// every mode: with weapons, over laps, looking back, and as SCREEN SIZE, HUD STYLE and the
/// language change under it.
fn keeps_the_same_hud(name: &str) {
    let (image, offer) = offer_of(name);
    let mut raced = 0;
    for mode in oag_race::Mode::ALL {
        let mut pick = offer.first();
        pick.mode = mode.name().into();
        let choice = choice(&pick, &offer);
        // Neither disc holds the Detonator's own tables.
        if choice.mode != mode || mode == oag_race::Mode::Detonator {
            continue;
        }
        let mut field = Field::load(&image, &choice).expect("the race");
        field.race.core.sim.set_autopilot(true);
        let mut percent = None;
        for tick in 0..4200 {
            let mut player = InputSnapshot::default();
            if (2300..2400).contains(&tick) {
                player
                    .buttons
                    .begin_frame(oag_core::buttons::Button::Triangle.bit());
            }
            field.tick(player);
            match tick {
                1500 => percent = Some(80),
                1700 => percent = None,
                1900 => field.hud.hidden = true,
                1950 => field.hud.hidden = false,
                2100 => field.hud.strings = oag_ui::language::StringTable::default(),
                _ => {}
            }
            field.set_screen_size(percent);
            let Some(mut kept) = field.hud_frame() else {
                continue;
            };
            let plain = plain_hud(&field, percent);
            let now = field.race.core.sim.world.tick;
            let word = oag_hud::start_countdown::shown_at(field.hud.art.start_countdown, now);
            if word.is_some_and(|shown| shown.word.is_some()) {
                // The word is behind the list.
                kept.sprites.truncate(plain.sprites.len());
                kept.hud_text.truncate(plain.hud_text.len());
                kept.small_text.truncate(plain.small_text.len());
                kept.default_text.truncate(plain.default_text.len());
                kept.skin_text.truncate(plain.skin_text.len());
            }
            assert!(
                format!("{kept:?}") == format!("{plain:?}"),
                "{name} {mode:?} tick {tick}: {kept:#?} is not {plain:#?}"
            );
        }
        // From the last change of the assets to the end.
        let followed = field.hud.followed();
        println!("{name} {mode:?}: {followed} of 2099 lists kept");
        if mode == oag_race::Mode::SingleRace {
            assert!(followed > 1000, "{name}: {followed} lists kept");
        }
        raced += 1;
    }
    assert!(raced >= 7, "{raced} modes");
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn pulses_kept_hud_is_the_one_laid_out_anew() {
    keeps_the_same_hud("pulse-psp-eu.chd");
}

#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn pures_kept_hud_is_the_one_laid_out_anew() {
    keeps_the_same_hud("pure-psp-eu.chd");
}

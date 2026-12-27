//! Prints every effect cue a scripted race raises, tick by tick, for
//! `scripts/check-cue-parity.sh`, which diffs a build with `view` against one without.
//!
//! `cue_dump <source> <single_race|eliminator|zone_battle> [track|-] [first_thrust_tick]`
//!
//! `cue_dump <source> autopilot <track> <team> <ticks> [single_race|time_trial|zone]` flies the race a console port's sound is
//! compared with instead: weapons on, seed 1, the original's driver on the opponents, the
//! autopilot on the player, and no scripted input (`ports/n3ds/check/src/bin/keys.rs`).

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input};
use oag_raceplay as race;
use oag_tables::weapons::Weapon;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[2] == "autopilot" {
        return autopilot(
            &args[1],
            &args[3],
            &args[4],
            args[5].parse().expect("ticks"),
            match args.get(6).map(String::as_str) {
                None | Some("single_race") => oag_race::Mode::SingleRace,
                Some("time_trial") => oag_race::Mode::TimeTrial,
                Some("zone") => oag_race::Mode::Zone,
                Some(other) => panic!("unknown mode {other}"),
            },
        );
    }
    let source = args[1].clone();
    let mode = match args[2].as_str() {
        "eliminator" => oag_race::Mode::Eliminator,
        "zone_battle" => oag_race::Mode::ZoneBattle,
        _ => oag_race::Mode::SingleRace,
    };
    let track = args.get(3).filter(|t| *t != "-").cloned();
    let first_thrust: u64 = args.get(4).map_or(0, |t| t.parse().expect("tick"));
    let options = race::Options {
        source,
        class: "VENOM".to_string(),
        mode,
        track,
        no_effects: false,
        ..race::Options::default()
    };
    #[cfg(feature = "view")]
    let mut race = {
        let l = race::load(&options).expect("load");
        race::Race::start(l.setup, l.view, l.modules)
    };
    #[cfg(not(feature = "view"))]
    let mut race = {
        let l = race::load_sim(&options).expect("load");
        let view = race::ViewSetup::headless_on(&options, &l.circuit);
        let mut race = race::Race::start(l.setup, view, l.modules);
        let opened = oag_source::title::open_source(&options.source, Vec::new(), Vec::new())
            .expect("source");
        let mut archives = opened.archives;
        let track = l.circuit.clone();
        let blob = archives.read_name(&track).expect("blob");
        let sounds = oag_raceplay::sound::load_race_sounds(
            &mut archives,
            &oag_raceplay::sound::SoundRequest {
                title: opened.title,
                mode: options.mode,
                track: &track,
                emitters: oag_sound::sfx::TrackEmitters::parse(&track, &blob),
                slot_teams: &race.core.slot_teams().to_vec(),
                language: None,
            },
            &mut Vec::new(),
        );
        race.hear(&sounds);
        hand_hull_locators(&mut race, &mut archives, opened.title);
        race
    };
    let grants = [
        Weapon::Mine,
        Weapon::Shield,
        Weapon::Turbo,
        Weapon::Rocket,
        Weapon::Missile,
        Weapon::Bomb,
        Weapon::Cannon,
        Weapon::LeachBeam,
        Weapon::Plasma,
        Weapon::Quake,
        Weapon::Autopilot,
    ];
    let mut buttons = Input::new();
    for tick in 0..7200u64 {
        if tick % 240 == 0 {
            let n = (tick / 240) as usize;
            race.core.sim.world.ships[0].pickup.weapon = Some(grants[n % grants.len()]);
            for slot in 1..8 {
                race.core.sim.world.ships[slot].pickup.weapon =
                    Some(grants[(n + slot) % grants.len()]);
            }
        }
        let mut held = if tick >= first_thrust {
            Button::Cross.bit()
        } else {
            0
        };
        // Fire on even grants, absorb on odd ones.
        if tick % 240 == 100 {
            held |= if (tick / 240) % 4 == 3 {
                Button::Circle.bit()
            } else {
                Button::Square.bit()
            };
        }
        if (tick / 90) % 7 == 3 {
            held |= Button::L.bit();
        }
        if (tick / 110) % 5 == 2 {
            held |= Button::R.bit();
        }
        buttons.begin_frame(held);
        let steer = if (tick / 150) % 3 == 0 { 0.6 } else { -0.2 };
        let snapshot = oag_gameplay::InputSnapshot {
            buttons,
            stick_x: steer,
            ..oag_gameplay::InputSnapshot::new()
        };
        race.tick(&PlayerInputs::single(snapshot));
        for event in race.core.sim.drain_cues() {
            println!("{tick} {:?} {}", event.cue, event.slot);
        }
    }
    for (slot, ship) in race.core.sim.world.ships.iter().enumerate().take(8) {
        println!("end {:?} {slot}", ship.physics.launch.grade);
    }
    eprintln!("state_hash {:016x}", race.core.sim.state_hash());
}

/// See the module doc.
fn autopilot(source: &str, track: &str, team: &str, ticks: u64, mode: oag_race::Mode) {
    let options = race::Options {
        source: source.to_string(),
        server_source: true,
        track: Some(track.to_string()),
        team: Some(team.to_string()),
        class: "VENOM".to_string(),
        mode,
        weapons_override: mode.weapons_choosable().then_some(true),
        seed: Some(1),
        // No mods, as a console mounts none.
        race_layering: Some(Default::default()),
        no_effects: false,
        ..race::Options::default()
    };
    #[cfg(feature = "view")]
    let loaded = race::load(&options).expect("load");
    #[cfg(feature = "view")]
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    #[cfg(not(feature = "view"))]
    let mut race = {
        let l = race::load_sim(&options).expect("load");
        let view = race::ViewSetup::headless_on(&options, &l.circuit);
        let mut race = race::Race::start(l.setup, view, l.modules);
        let mut opened =
            oag_source::title::open_source(source, Vec::new(), Vec::new()).expect("source");
        hand_hull_locators(&mut race, &mut opened.archives, opened.title);
        race
    };
    race.core
        .sim
        .use_original_ai(None, options.difficulty.level());
    // As a console does: the empty plans are taken, so the first tick learns none.
    let none = race.core.export_speed_plans().expect("plans");
    race.core.import_speed_plans(&none).expect("plans");
    race.core.sim.set_autopilot(true);
    let mut buttons = Input::new();
    for tick in 0..ticks {
        buttons.begin_frame(0);
        race.tick(&PlayerInputs::single(oag_gameplay::InputSnapshot {
            buttons,
            ..oag_gameplay::InputSnapshot::new()
        }));
        for event in race.core.sim.drain_cues() {
            println!("{tick} cue {:?} slot {}", event.cue, event.slot);
        }
        if tick + 1 == 1800 {
            println!("hash at tick 1800: {:016x}", race.core.sim.state_hash());
        }
    }
}

/// Hands a race without a view each slot's hull locators, as a port does.
#[cfg(not(feature = "view"))]
fn hand_hull_locators(
    race: &mut race::Race,
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
) {
    let mode = race.core.sim.world.mode();
    let locators = race
        .core
        .slot_teams()
        .iter()
        .map(|team| {
            let ships = title.race.ships_for(team);
            let craft = ships.own_craft(
                mode == oag_race::Mode::Zone,
                mode == oag_race::Mode::Detonator,
            );
            let hull = archives.read_name(&ships.hull_entry_name(team, craft, None));
            race::Race::hull_locators(&hull.expect("hull"))
        })
        .collect();
    race.set_hull_locators(title, locators);
}

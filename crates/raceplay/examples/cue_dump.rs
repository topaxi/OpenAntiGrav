//! Prints every effect cue a scripted race raises, tick by tick, for
//! `scripts/check-cue-parity.sh`, which diffs a build with `view` against one without.
//!
//! `cue_dump <source> <single_race|eliminator|zone_battle> [track|-] [first_thrust_tick]`

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input};
use oag_raceplay as race;
use oag_tables::weapons::Weapon;

fn main() {
    let args: Vec<String> = std::env::args().collect();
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
                track_blob: &blob,
                slot_teams: &race.core.slot_teams().to_vec(),
                language: None,
            },
            &mut Vec::new(),
        );
        race.hear(&sounds);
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

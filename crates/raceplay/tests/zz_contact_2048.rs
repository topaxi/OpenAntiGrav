//! A sweep for 2048's wall contacts over a scripted minute, printed and never asserted
//! (`docs/ghidra/functions/vita-2048-eu-v104/wall-contacts.md`). Returns at once unless
//! `OAG_SWEEP` is set. `OAG_SWEEP_TEAM` picks the craft.

use oag_core::buttons::{Button, Input};
use oag_gameplay::cue::Cue;
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_physics::pilot_assist::Level;
use oag_raceplay as race;

#[test]
#[ignore = "a printing sweep: set OAG_SWEEP to run it"]
fn zz_contact_2048() {
    if std::env::var("OAG_SWEEP").is_err() {
        return;
    }
    let source = oag_testdata::repo_root().join("data/extracted/vita/PCSF00007");
    if !source.is_dir() {
        return;
    }
    for (level, amplitude) in [
        (Level::Extreme, 1.0),
        (Level::Extreme, 0.5),
        (Level::Extreme, 0.0),
        (Level::Off, 1.0),
        (Level::Off, 0.5),
        (Level::Off, 0.0),
    ] {
        let mut loaded = race::load_event(
            &race::Options {
                source: source.display().to_string(),
                team: std::env::var("OAG_SWEEP_TEAM").ok(),
                ..race::Options::default()
            },
            "2048 - Event 1",
        )
        .expect("loading the event");
        if let oag_title::contact_cue::ContactCues::Impulse(law) = &mut loaded.setup.contact_cues {
            law.value.grind_played = true;
        }
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        race.core.sim.set_pilot_assist(level);
        for tick in 0..oag_race::COUNTDOWN_TICKS {
            let mut buttons = Input::new();
            buttons.begin_frame(if tick > 0 { Button::Cross.bit() } else { 0 });
            race.tick(&PlayerInputs::single(InputSnapshot {
                buttons,
                ..InputSnapshot::EMPTY
            }));
        }
        race.core.sim.drain_cues();
        let mut seen = race.core.sim.wall_contact_ticks_of(0);
        let (mut touching, mut speed, mut grinds, mut hits) = (Vec::new(), 0.0, 0, 0);
        for tick in 0..3600 {
            let mut buttons = Input::new();
            buttons.begin_frame(Button::Cross.bit());
            let phase = tick as f32 / 150.0 * std::f32::consts::TAU;
            race.tick(&PlayerInputs::single(InputSnapshot {
                buttons,
                stick_x: amplitude * phase.sin(),
                ..InputSnapshot::EMPTY
            }));
            let sim = &mut race.core.sim;
            for event in sim.drain_cues() {
                if event.slot != 0 {
                    continue;
                }
                match event.cue {
                    Cue::Grind | Cue::GrindShield => grinds += 1,
                    Cue::Collision | Cue::CollisionShield => hits += 1,
                    _ => {}
                }
            }
            let now = sim.wall_contact_ticks_of(0);
            touching.push(now > seen);
            seen = now;
            speed += sim.world.ships[0].physics.body.linear_velocity.length();
        }
        let mut lengths: Vec<usize> = touching
            .chunk_by(|a, b| a == b)
            .filter(|run| run[0])
            .map(<[bool]>::len)
            .collect();
        lengths.sort_unstable();
        println!(
            "OURS assist={level:?} amp={amplitude}: ticks {} episodes {} longest {} median {} grinds {grinds} hits {hits} speed {:.1}",
            lengths.iter().sum::<usize>(),
            lengths.len(),
            lengths.last().copied().unwrap_or(0),
            lengths.get(lengths.len() / 2).copied().unwrap_or(0),
            speed / 3600.0,
        );
    }
}

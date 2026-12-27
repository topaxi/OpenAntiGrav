//! `keys <image> <ticks> [track.vex team class [single_race|time_trial|zone]]`: the PSP's race with the autopilot
//! flying, its cues and the voices it tells its sound chip printed a line each, for a
//! comparison with the console's. The listener is the console's own chase camera. Prints the
//! state hash at tick 1800 and at the end.

use anyhow::{Context, Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::sound::Sound;
use n3ds_drive::{Input, TICK_SECONDS};
use oag_tables::handling;

#[path = "../../../../../crates/render/src/camera/backward.rs"]
#[allow(dead_code)]
mod backward;
#[path = "../../../../../crates/render/src/camera/chase.rs"]
#[allow(dead_code)]
mod chase;
#[path = "../../../../../crates/render/src/camera/internal.rs"]
#[allow(dead_code)]
mod internal;
#[path = "../../../app/src/view.rs"]
#[allow(dead_code)]
mod view;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image, ticks, rest @ ..] = args.as_slice() else {
        return Err(anyhow!(
            "usage: keys <image> <ticks> [track.vex team class [mode]]"
        ));
    };
    let mut choice = Choice {
        ai_ours: false,
        weapons: true,
        ..Choice::default()
    };
    if let [track, team, class, mode @ ..] = rest {
        (choice.track, choice.team, choice.class) = (track.clone(), team.clone(), class.clone());
        choice.mode = match mode.first().map(String::as_str) {
            None | Some("single_race") => oag_race::Mode::SingleRace,
            Some("time_trial") => oag_race::Mode::TimeTrial,
            Some("zone") => oag_race::Mode::Zone,
            Some(other) => return Err(anyhow!("unknown mode {other}")),
        };
    }
    let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
    let none = field.bake_plans().map_err(|e| anyhow!("{e}"))?;
    field.take_plans(&none).map_err(|e| anyhow!("{e}"))?;
    let mut sound = Sound::compressed();
    for line in sound
        .load(image, &choice, &mut field)
        .map_err(|e| anyhow!("{e}"))?
        .unwrap_or_default()
    {
        eprintln!("{line}");
    }
    eprintln!("waveforms {} B", sound.footprint());
    sound.log_keys();
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    let dir = oag_pulse::TITLE.race.handling_dir_for(&choice.team);
    let file = disc
        .archives
        .read_name(&format!(r"{dir}\{}\handlingstats.xml", choice.team))?;
    let stats = handling::from_blob(&file)?;
    let params = view::params_of(stats.external_camera_close);
    let slot = field.race.core.player_slot();
    let ship = &field.race.core.sim.world.ships[slot].physics;
    let mut camera = chase::Chase::snapped(view::target_of(ship), &params);
    field.race.core.sim.set_autopilot(true);
    let mut input = Input::default();
    let pad = Pad {
        held: 0,
        x: 0,
        y: 0,
        brake: false,
    };
    let mut commands = Vec::new();
    for _ in 0..ticks.parse::<u32>().context("ticks")? {
        let before = field.race.core.sim.world.ships[slot].physics.body.position;
        field.tick(pad.snapshot(&mut input));
        let ship = &field.race.core.sim.world.ships[slot].physics;
        let target = view::target_of(ship);
        if ship.body.position.distance_squared(before) > 100.0 {
            camera = chase::Chase::snapped(target, &params);
        } else {
            camera.advance(target, &params, TICK_SECONDS);
        }
        let listener = oag_raceplay::sound::listener_of_view(camera.view(target, &params));
        sound.tick(&mut field, listener);
        commands.clear();
        sound.commands(&mut commands);
        sound.advance();
        for line in sound.take_log() {
            println!("{line}");
        }
        if field.race.core.sim.world.tick == 1800 {
            println!("hash at tick 1800: {:016x}", field.hash());
        }
    }
    println!("final_state_hash {:016x}", field.hash());
    Ok(())
}

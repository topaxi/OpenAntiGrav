//! `keys <image> <ticks> [track.vex team class [single_race|time_trial|zone]]`: the PSP's race with the autopilot
//! flying, its cues and the voices it tells its sound chip printed a line each, for a
//! comparison with the console's. The listener is the race's own camera, as on the console. Prints the
//! state hash at tick 1800 and at the end.

use anyhow::{Context, Result, anyhow};
use n3ds_drive::Input;
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::sound::Sound;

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
        field.tick(pad.snapshot(&mut input));
        let fov = field.fov;
        let view = field.race.camera_picture(fov, 400.0 / 240.0).view;
        let listener = oag_raceplay::sound::listener_of_view(view);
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

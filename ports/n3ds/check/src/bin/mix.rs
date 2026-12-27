//! `mix <image> <ticks> <track.vex> <team> <class> <out.wav> [rate] [tuning=<weapon-mods.txt>]`: the console's race with
//! the autopilot flying, its sound rendered a tick at a time as the console's `mix` test file
//! renders it, written as a WAV. The listener is the race's own camera, as on the console. Prints the
//! state hash.

use anyhow::{Context, Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::sound::{RATE, Sound, Tape};
use n3ds_drive::{Button, Input};
use oag_raceplay::front::tuning::Tuning;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image, ticks, track, team, class, out, rest @ ..] = args.as_slice() else {
        return Err(anyhow!(
            "usage: mix <image> <ticks> <track.vex> <team> <class> <out.wav> [rate]"
        ));
    };
    let rate = rest
        .iter()
        .find(|word| !word.contains('='))
        .map_or(Ok(RATE), |rate| rate.parse())
        .context("rate")?;
    let tuning = match rest.iter().find_map(|word| word.strip_prefix("tuning=")) {
        Some(file) => Tuning::parse(&std::fs::read_to_string(file).context("tuning")?)
            .map_err(|e| anyhow!("{e}"))?,
        None => Tuning::default(),
    };
    let choice = Choice {
        track: track.clone(),
        team: team.clone(),
        class: class.clone(),
        tuning,
        ..Choice::default()
    };
    let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
    let mut sound = Sound::new(rate);
    for line in sound
        .load(image, &choice, &mut field)
        .map_err(|e| anyhow!("{e}"))?
        .unwrap_or_default()
    {
        println!("{line}");
    }
    let mixer = sound.mixer();
    let mut tape = Tape::default();
    field.race.core.sim.set_autopilot(true);
    let mut input = Input::default();
    let pad = Pad {
        held: Button::Cross.bit(),
        x: 0,
        y: 0,
        brake: false,
    };
    for _ in 0..ticks.parse::<u32>().context("ticks")? {
        field.tick(pad.snapshot(&mut input));
        let fov = field.fov;
        let view = field.race.camera_picture(fov, 400.0 / 240.0).view;
        let listener = oag_raceplay::sound::listener_of_view(view);
        sound.tick(&mut field, listener);
        tape.take_tick(&mixer);
    }
    std::fs::write(out, tape.wav(rate))?;
    println!("final_state_hash {:016x}", field.hash());
    Ok(())
}

//! `mix <image> <ticks> <track.vex> <team> <class> <out.wav> [rate] [tuning=<weapon-mods.txt>]`: the console's race with
//! the autopilot flying, its sound rendered a tick at a time as the console's `mix` test file
//! renders it, written as a WAV. The listener is the console's own chase camera. Prints the
//! state hash.

use anyhow::{Context, Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::sound::{RATE, Sound, Tape};
use oag_raceplay::front::tuning::Tuning;
use n3ds_drive::{Button, Input, TICK_SECONDS};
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
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    let file = disc
        .archives
        .read_name(&format!(r"Data\Ships\{team}\handlingstats.xml"))?;
    let stats = handling::from_blob(&file)?;
    let params = view::params_of(stats.external_camera_close);
    let slot = field.race.core.player_slot();
    let ship = &field.race.core.sim.world.ships[slot].physics;
    let mut camera = chase::Chase::snapped(view::target_of(ship), &params);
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
        tape.take_tick(&mixer);
    }
    std::fs::write(out, tape.wav(rate))?;
    println!("final_state_hash {:016x}", field.hash());
    Ok(())
}

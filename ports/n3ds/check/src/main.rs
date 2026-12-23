//! `n3ds-check <image> <outdir> [ticks]`: writes the circuit's three files for the console,
//! flies a pad script on `n3ds-drive` and on the desktop's own `oag_raceplay` race, says
//! the first tick where the craft differ, and writes `replay.bin`, and `lap.bin`: one clean
//! lap for the console's benchmark and its scenery check.

use anyhow::{Context as _, Result};
use n3ds_drive::replay::{self, Pad, State};
use n3ds_drive::{Button, Drive, Files, Input};
use oag_core::math::Vec3;
use oag_gameplay::PlayerInputs;

/// The pad of a driver who follows the path ahead, with the moments a comparison needs:
/// both airbrakes, a sideshift, a roll, and a stretch into a wall.
fn script(tick: u64, drive: &Drive) -> Pad {
    let body = &drive.world.ships[0].physics.body;
    let ahead = drive.ahead(60.0);
    let to = (ahead - body.position).normalize_or_zero();
    let mut steer = (to.dot(body.right()) * 3.0).clamp(-1.0, 1.0);
    let mut held = 0;
    if tick >= 250 {
        held |= Button::Cross.bit();
    }
    if steer > 0.75 {
        held |= Button::R.bit();
    } else if steer < -0.75 {
        held |= Button::L.bit();
    }
    match tick {
        // A full-lock stretch: into the wall.
        700..760 => steer = 1.0,
        // Both airbrakes.
        900..940 => held |= Button::L.bit() | Button::R.bit(),
        // Double tap: a sideshift.
        1100..1103 | 1108..1111 => held |= Button::R.bit(),
        1200..1203 => held |= Button::Left.bit(),
        1206..1209 => held |= Button::Right.bit(),
        1212..1215 => held |= Button::Left.bit(),
        // Full lock the other way, held long.
        1500..1600 => steer = -1.0,
        _ => {}
    }
    let pitch = if (1300..1340).contains(&tick) {
        -150
    } else {
        0
    };
    Pad {
        held,
        x: (steer * replay::PAD_TRAVEL) as i16,
        y: pitch,
    }
}

/// Follows the path ahead and nothing else.
fn follow(tick: u64, drive: &Drive) -> Pad {
    let body = &drive.world.ships[0].physics.body;
    let to = (drive.ahead(60.0) - body.position).normalize_or_zero();
    let steer = (to.dot(body.right()) * 3.0).clamp(-1.0, 1.0);
    let mut held = 0;
    if tick >= 250 {
        held |= Button::Cross.bit();
    }
    if steer > 0.75 {
        held |= Button::R.bit();
    } else if steer < -0.75 {
        held |= Button::L.bit();
    }
    Pad {
        held,
        x: (steer * replay::PAD_TRAVEL) as i16,
        y: 0,
    }
}

/// How a flight ends.
#[derive(Clone, Copy)]
struct Flight {
    pilot: fn(u64, &Drive) -> Pad,
    ticks: u64,
    /// Stop when this lap begins.
    until_lap: Option<u32>,
    lift: Option<u64>,
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: n3ds-check <image> <outdir> [ticks]";
    let image = args.next().context(usage)?;
    let out = std::path::PathBuf::from(args.next().context(usage)?);
    let ticks: u64 = args.next().map_or(Ok(1800), |t| t.parse())?;

    let mut archives = oag_pulse::open(&image)?;
    let title = oag_pulse::TITLE;
    let track = archives.read_name(oag_pulse::race::DEFAULT_TRACK)?;
    let team = oag_pulse::race::DEFAULT_TEAM;
    let handling =
        archives.read_name(&oag_tables_entry(title.race.handling_dir_for(team), team))?;
    let global = archives.read_name(r"Data\XML\HandlingStats.xml")?;
    std::fs::create_dir_all(&out)?;
    std::fs::write(out.join("track.vex"), &track)?;
    std::fs::write(out.join("handling.xml"), &handling)?;
    std::fs::write(out.join("global.xml"), &global)?;

    let files = Files {
        track: &track,
        handling: &handling,
        global: &global,
    };
    let options = oag_raceplay::Options {
        source: image,
        mode: oag_race::Mode::TimeTrial,
        class: n3ds_drive::CLASS.to_owned(),
        track: Some(oag_pulse::race::DEFAULT_TRACK.to_owned()),
        ..oag_raceplay::Options::default()
    };
    let scripted = Flight {
        pilot: script,
        ticks,
        until_lap: None,
        lift: None,
    };
    let record = fly(&files, &options, scripted)?;
    std::fs::write(out.join("replay.bin"), replay::write(&record))?;
    // A second flight that is not recorded: both craft are lifted off the circuit, so the
    // reset the original makes after four seconds in the air runs on both sides.
    println!("lifted at tick 700:");
    let lifted = Flight {
        lift: Some(700),
        ..scripted
    };
    fly(&files, &options, lifted)?;
    println!("one lap:");
    let lap = Flight {
        pilot: follow,
        ticks: 12_000,
        until_lap: Some(2),
        lift: None,
    };
    std::fs::write(
        out.join("lap.bin"),
        replay::write(&fly(&files, &options, lap)?),
    )?;
    Ok(())
}

fn fly(
    files: &Files<'_>,
    options: &oag_raceplay::Options,
    flight: Flight,
) -> Result<Vec<(Pad, State)>> {
    let mut drive = Drive::load(files).map_err(anyhow::Error::msg)?;
    let setup = oag_raceplay::load(options)?.setup;
    let mut race = oag_raceplay::Race::start(
        setup,
        oag_raceplay::ViewSetup::headless(),
        oag_raceplay::extensions::Prepared::default(),
    );

    let start = State::of(&drive);
    let desktop = &race.core.sim.world.ships[0].physics.body;
    println!(
        "start: drive {:?}, desktop {:?}",
        start.position.map(f32::from_bits),
        desktop.position.to_array()
    );
    let (mut mine, mut theirs) = (Input::default(), Input::default());
    let mut record = Vec::new();
    let mut first: Option<(u64, String)> = None;
    let (mut walls, mut top_speed) = (0, 0.0_f32);
    for tick in 0..flight.ticks {
        if flight
            .until_lap
            .is_some_and(|lap| u32::from(drive.world.race[0].lap) >= lap)
        {
            break;
        }
        if flight.lift == Some(tick) {
            let up = Vec3::Y * 400.0;
            drive.world.ships[0].physics.body.position += up;
            race.core.sim.world.ships[0].physics.body.position += up;
        }
        let pad = (flight.pilot)(tick, &drive);
        drive.tick(&pad.snapshot(&mut mine));
        race.tick(&PlayerInputs::single(pad.snapshot(&mut theirs)));
        let state = State::of(&drive);
        record.push((pad, state));
        walls += drive.wall_contacts;
        let ship = &drive.world.ships[0];
        top_speed = top_speed.max(ship.physics.body.linear_velocity.length());

        let other = &race.core.sim.world.ships[0].physics;
        let bits = |v: Vec3| v.to_array().map(f32::to_bits);
        let differs = [
            ("position", state.position == bits(other.body.position)),
            (
                "velocity",
                state.velocity == bits(other.body.linear_velocity),
            ),
            (
                "orientation",
                state.orientation == other.body.orientation.to_array().map(f32::to_bits),
            ),
            ("shield", state.shield == other.shield.to_bits()),
            ("lap", state.lap == race.core.sim.world.race[0].lap),
        ]
        .into_iter()
        .find(|(_, same)| !same);
        if first.is_none()
            && let Some((field, _)) = differs
        {
            first = Some((
                tick,
                format!(
                    "{field}: drive pos {:?} vel {:?}, desktop pos {:?} vel {:?}",
                    state.position.map(f32::from_bits),
                    state.velocity.map(f32::from_bits),
                    other.body.position.to_array(),
                    other.body.linear_velocity.to_array()
                ),
            ));
        }
    }
    let lap = drive.world.race[0].lap;
    println!(
        "{} ticks: lap {lap}, top speed {top_speed:.1}, wall ticks {walls}, pads {}, respawns {}, shield {:.1}, final hash {:016x}",
        record.len(),
        drive.pads_crossed,
        drive.respawns,
        drive.world.ships[0].physics.shield,
        drive.hash()
    );
    match first {
        None => println!("against oag-raceplay: MATCH on every tick"),
        Some((tick, what)) => {
            println!("against oag-raceplay: first differs at tick {tick}, {what}")
        }
    }
    Ok(record)
}

fn oag_tables_entry(dir: &str, team: &str) -> String {
    format!(r"{dir}\{team}\handlingstats.xml")
}

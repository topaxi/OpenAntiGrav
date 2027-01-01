//! `field <image> <outdir>`: makes the console's pack of one eight-craft race (what that
//! race reads of the disc, `oag_source::extract`), then flies the race from the disc and
//! from the pack on one input and compares all eight craft every tick. Writes `field.bin`,
//! the input and world hash of every tick, for the console to check itself against.

use std::path::Path;

use anyhow::{Context as _, Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::painter::{Fit, Painter, Vertex};
use n3ds_drive::replay::Pad;
use n3ds_drive::{Button, Input};
use oag_source::extract::{self, MANIFEST, Manifest};

const TICKS: u64 = 1800;

fn pad(tick: u64) -> Pad {
    // Holds the throttle from the lights and weaves, so the field passes and is passed.
    let mut held = 0;
    if tick >= 200 {
        held |= Button::Cross.bit();
    }
    let x = match (tick / 90) % 4 {
        1 => 60,
        3 => -60,
        _ => 0,
    };
    Pad { held, x, y: 0, brake: false }
}

/// What one craft ended a tick with.
#[derive(PartialEq, Eq, Debug)]
struct Craft {
    position: [u32; 3],
    velocity: [u32; 3],
    orientation: [u32; 4],
    shield: u32,
    lap: u32,
}

fn crafts(field: &Field) -> Vec<Craft> {
    let world = &field.race.core.sim.world;
    (0..usize::from(world.ship_count))
        .map(|slot| {
            let ship = &world.ships[slot];
            let body = &ship.physics.body;
            Craft {
                position: body.position.to_array().map(f32::to_bits),
                velocity: body.linear_velocity.to_array().map(f32::to_bits),
                orientation: body.orientation.to_array().map(f32::to_bits),
                shield: ship.physics.shield.to_bits(),
                lap: world.race[slot].lap,
            }
        })
        .collect()
}

fn fly(field: &mut Field) -> (Vec<Pad>, Vec<u64>, Vec<Vec<Craft>>) {
    let mut buttons = Input::default();
    let (mut pads, mut hashes, mut states) = (Vec::new(), Vec::new(), Vec::new());
    for tick in 0..TICKS {
        let pad = pad(tick);
        field.tick(pad.snapshot(&mut buttons));
        pads.push(pad);
        hashes.push(field.hash());
        states.push(crafts(field));
    }
    (pads, hashes, states)
}

fn pack(image: &str, out: &Path, choice: &Choice) -> Result<()> {
    oag_assets::record::start(Path::new(image));
    let loaded = Field::load(image, choice).map_err(|e| anyhow!("{e}"));
    let recording = oag_assets::record::stop().context("the recorder stopped early")?;
    let loaded = loaded?;
    for line in &loaded.report {
        println!("  {line}");
    }
    let rows = extract::write_files(Path::new(image), &recording, out)?;
    let kept: u64 = rows.iter().map(|row| row.kept).sum();
    println!("pack: {} files, {} KiB", rows.len(), kept >> 10);
    let manifest = Manifest {
        title: oag_pulse::TITLE.name.to_string(),
        extractor: "n3ds-check".to_string(),
        files: rows,
        ..Manifest::default()
    };
    std::fs::write(out.join(MANIFEST), manifest.to_text())?;
    Ok(())
}

fn compare(image: &str, disc: &str, choice: &Choice) -> Result<()> {
    let mut from_disc = Field::load(image, choice).map_err(|e| anyhow!("{e}"))?;
    let mut from_folder = Field::load(disc, choice).map_err(|e| anyhow!("{e}"))?;
    let (_, hashes, states) = fly(&mut from_disc);
    let (_, again, states_again) = fly(&mut from_folder);
    let differs =
        (0..hashes.len()).find(|&i| hashes[i] != again[i] || states[i] != states_again[i]);
    match differs {
        None => println!(
            "disc and folder: MATCH every tick, final hash {:016x}",
            hashes[hashes.len() - 1]
        ),
        Some(tick) => return Err(anyhow!("disc and folder: DIFFER at tick {tick}")),
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Another choice than the default is held against a folder `convert` wrote.
    if let [image, disc, track, team, class] = args.as_slice() {
        let choice = Choice {
            track: track.clone(),
            team: team.clone(),
            class: class.clone(),
            weapons: true,
            ai_ours: false,
            ..Choice::default()
        };
        return compare(image, disc, &choice);
    }
    // `--no-weapons` records the race a port without weapons flies.
    let mut args = args;
    let weapons = args.iter().all(|a| a != "--no-weapons");
    args.retain(|a| a != "--no-weapons");
    let choice = Choice {
        weapons,
        ..Choice::default()
    };
    let [image, out] = args.as_slice() else {
        return Err(anyhow!(
            "usage: field <image> <outdir> | field <image> <disc> <track.vex> <team> <class>"
        ));
    };
    let out = Path::new(out);
    let disc = out.join("disc");
    if disc.join(MANIFEST).exists() {
        std::fs::remove_dir_all(&disc)?;
    }
    std::fs::create_dir_all(&disc)?;
    pack(image, &disc, &choice)?;

    let mut from_disc = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
    let mut from_pack =
        Field::load(disc.to_str().context("a path")?, &choice).map_err(|e| anyhow!("{e}"))?;
    for miss in oag_assets::record::take_misses() {
        println!("the pack could not answer: {miss}");
    }
    let (pads, hashes, states) = fly(&mut from_disc);
    let (_, again, states_again) = fly(&mut from_pack);
    let differs =
        (0..hashes.len()).find(|&i| hashes[i] != again[i] || states[i] != states_again[i]);
    println!("teams {:?}", from_disc.teams);
    let world = &from_disc.race.core.sim.world;
    println!(
        "{} craft, {TICKS} ticks, person in slot {}, laps {:?}, places {:?}",
        world.ship_count,
        from_disc.race.core.player_slot(),
        world.race[..usize::from(world.ship_count)]
            .iter()
            .map(|race| race.lap)
            .collect::<Vec<_>>(),
        from_disc.race.core.places(),
    );
    match differs {
        None => println!(
            "disc and pack: MATCH every tick, final hash {:016x}",
            hashes[hashes.len() - 1]
        ),
        Some(tick) => println!("disc and pack: DIFFER at tick {tick}"),
    }

    let baked = Field::load(image, &choice)
        .and_then(|mut field| field.bake_plans())
        .map_err(|e| anyhow!("{e}"))?;
    let mut taken =
        Field::load(disc.to_str().context("a path")?, &choice).map_err(|e| anyhow!("{e}"))?;
    taken.take_plans(&baked).map_err(|e| anyhow!("{e}"))?;
    let (_, with_baked, states_baked) = fly(&mut taken);
    if with_baked != hashes || states_baked != states {
        return Err(anyhow!(
            "the baked speed plans fly another race than learned ones"
        ));
    }
    println!(
        "baked speed plans: MATCH every tick, {} KiB",
        baked.len() / 1024
    );
    std::fs::write(out.join("plans.bin"), &baked)?;
    {
        let hud = &from_disc.hud;
        let frame = from_disc.hud_frame();
        let mut painter = Painter::default();
        let mut vertices = vec![Vertex::default(); 12_000];
        let points = painter.lay(
            hud,
            frame.as_ref().unwrap_or(&Default::default()),
            None,
            Fit::of(hud.space.size, (400.0, 240.0)),
            &mut vertices,
            &mut [],
        );
        println!(
            "HUD drawn {}: sheet {}x{}, fonts {:?}, space {:?}, {} runs, {points} vertices",
            frame.is_some(),
            hud.sheet.width,
            hud.sheet.height,
            [
                &hud.font,
                &hud.small_font,
                &hud.default_font,
                &hud.skin_font
            ]
            .map(|f| (f.width, f.height, f.is_outlined())),
            hud.space.size,
            painter.runs().len(),
        );
        for id in [
            "IG_PAUSE_GPAUSED",
            "IG_PAUSE_CONT",
            "IG_PAUSE_REST",
            "IG_PAUSE_QUIT",
            "ER_RACE_AGAIN",
            "ER_RACE_STAN",
        ] {
            println!("  {id}: {:?}", hud.strings.get(id));
        }
        for line in from_disc.report.iter().filter(|l| l.contains("HUD")) {
            println!("  {line}");
        }
    }
    let mut file = b"OAGFIELD".to_vec();
    for (pad, hash) in pads.iter().zip(&hashes) {
        file.extend_from_slice(&pad.held.to_le_bytes());
        file.extend_from_slice(&pad.x.to_le_bytes());
        file.extend_from_slice(&pad.y.to_le_bytes());
        file.extend_from_slice(&hash.to_le_bytes());
    }
    std::fs::write(out.join("field.bin"), file)?;
    Ok(())
}

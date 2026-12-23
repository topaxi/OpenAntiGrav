//! The two runs that need no hands, over the lap in `lap.bin`, a tick a frame.
//!
//! `bench`: the lap with one eye and both, the GPU after the processor and then beside it,
//! without the wait for the screen; one table. The file may hold a number of ticks to stop
//! at.
//!
//! `sweep`: at every half second the chase view and the rear view are drawn twice, with the
//! visibility sets and with the view test alone, and the two pictures compared pixel by
//! pixel. A difference is scenery the sets take away from the picture; a pixel that turns to
//! bare sky is a candidate hole, to be judged against the desktop game, whose own sets hide
//! authored geometry too.

use std::time::Instant;

use ctru::prelude::*;
use n3ds_drive::replay::{self, Pad};

use crate::{Assets, REPORT, SKY, Session, World, gpu};

/// Ticks between two compared pictures.
const EVERY: usize = 30;
/// The most pairs of pictures a sweep keeps.
const KEPT: usize = 120;
/// Differing pixels from which a pair is kept, whatever they turned to.
const LARGE: usize = 2500;
/// Pixels turned to bare sky from which a pair is kept.
const HOLES: usize = 400;
/// Frames at the start of a pass whose times are not counted.
const SETTLE: usize = 4;

/// What the RomFS asks for, run; `None` when it asks for a race.
pub fn run(
    apt: &Apt,
    hid: &mut Hid,
    screen: &mut gpu::Gpu,
    world: &mut World,
    assets: &Assets,
) -> Result<Option<Vec<String>>, String> {
    let bench = std::fs::read_to_string("romfs:/bench").ok();
    let sweep = std::fs::metadata("romfs:/sweep").is_ok();
    if bench.is_none() && !sweep {
        return Ok(None);
    }
    let lap = std::fs::read("romfs:/lap.bin")
        .ok()
        .and_then(|bytes| replay::read(&bytes))
        .ok_or("lap.bin does not read")?;
    let lap: Vec<Pad> = lap.into_iter().map(|(pad, _)| pad).collect();
    if let Some(limit) = bench {
        let until = limit.trim().parse().unwrap_or(lap.len()).min(lap.len());
        return bench_lap(apt, hid, screen, world, assets, &lap[..until]).map(Some);
    }
    sweep_lap(apt, hid, screen, world, assets, &lap).map(Some)
}

/// `false` once START is down or the system wants the program gone.
fn goes_on(apt: &Apt, hid: &mut Hid) -> bool {
    hid.scan_input();
    apt.main_loop() && !hid.keys_down().contains(KeyPad::START)
}

fn ms_since(since: u64) -> f32 {
    // SAFETY: reads the system tick counter.
    let at = unsafe { ctru_sys::svcGetSystemTick() };
    (at - since) as f32 / ctru_sys::SYSCLOCK_ARM11 as f32 * 1e3
}

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

fn bench_lap(
    apt: &Apt,
    hid: &mut Hid,
    screen: &mut gpu::Gpu,
    world: &mut World,
    assets: &Assets,
    lap: &[Pad],
) -> Result<Vec<String>, String> {
    println!("benchmark: {} frames a pass, 4 passes", lap.len());
    let mut table = vec![
        format!("lap of {} ticks, ms a frame", lap.len()),
        "            mean  95% worst over16.7".to_owned(),
    ];
    for (name, overlapped, slider) in [
        ("serial 1eye", false, 0.0),
        ("serial 2eye", false, 1.0),
        ("beside 1eye", true, 0.0),
        ("beside 2eye", true, 1.0),
    ] {
        if overlapped && !screen.overlapped() {
            return Err("no memory for a second command buffer".to_owned());
        }
        println!("{name}...");
        // SAFETY: the screens are open and nothing is queued for the right one yet.
        unsafe { ctru_sys::gfxSet3D(slider > 0.0) };
        let mut session = Session::new(assets)?;
        let mut frames = Vec::with_capacity(lap.len());
        let (mut cpu, mut gpu_time, mut sim, mut draws) = (0.0, 0.0, 0.0, 0);
        let mut last = now();
        for (i, &pad) in lap.iter().enumerate() {
            if !goes_on(apt, hid) {
                return Ok(table);
            }
            let before = now();
            session.tick(pad);
            let ticked = ms_since(before);
            let visible = world.visible(&session, true);
            screen.begin_frame(false);
            world.draw(screen, &session, &visible, slider);
            let (processing, drawing, _) = screen.end_frame(false);
            let each = ms_since(last);
            last = now();
            if i >= SETTLE {
                frames.push(each);
                cpu += processing;
                gpu_time += drawing;
                sim += ticked;
                draws = draws.max(visible.len());
            }
        }
        let count = frames.len().max(1);
        frames.sort_by(f32::total_cmp);
        let at = |share: usize| {
            frames
                .get((count - 1) * share / 100)
                .copied()
                .unwrap_or(0.0)
        };
        let mean = frames.iter().sum::<f32>() / count as f32;
        let over = frames.iter().filter(|&&ms| ms > 16.7).count();
        table.push(format!(
            "{name} {mean:4.1} {:4.1} {:5.1} {over}",
            at(95),
            at(100)
        ));
        let count = count as f32;
        table.push(format!(
            " CPU {:.1} GPU {:.1} sim {:.2} n<={draws}",
            cpu / count,
            gpu_time / count,
            sim / count
        ));
        // Kept after every pass: a later one that hangs leaves the earlier figures.
        std::fs::write(REPORT, table.join("\n") + "\n").ok();
    }
    Ok(table)
}

fn sweep_lap(
    apt: &Apt,
    hid: &mut Hid,
    screen: &mut gpu::Gpu,
    world: &mut World,
    assets: &Assets,
    lap: &[Pad],
) -> Result<Vec<String>, String> {
    if !screen.overlapped() {
        return Err("no memory for a second command buffer".to_owned());
    }
    println!("sweep: {} ticks", lap.len());
    // SAFETY: the screens are open.
    unsafe { ctru_sys::gfxSet3D(false) };
    let started = Instant::now();
    let mut session = Session::new(assets)?;
    let mut lines = Vec::new();
    let (mut samples, mut differing, mut kept, mut worst) = (0, 0, 0, 0);
    for (tick, &pad) in lap.iter().enumerate() {
        session.tick(pad);
        if tick % EVERY != 0 {
            continue;
        }
        if !goes_on(apt, hid) {
            break;
        }
        for rear in [false, true] {
            session.look_back = rear;
            let mut picture = |sets: bool| {
                let visible = world.visible(&session, sets);
                screen.begin_frame(false);
                world.draw(screen, &session, &visible, 0.0);
                screen.end_frame(false);
                (screen.pixels(0), visible.len())
            };
            let (all, all_draws) = picture(false);
            let (sets, sets_draws) = picture(true);
            let pixels = all
                .chunks_exact(4)
                .zip(sets.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count();
            // The clear colour as the target stores it.
            let sky = SKY.to_le_bytes();
            let holes = all
                .chunks_exact(4)
                .zip(sets.chunks_exact(4))
                .filter(|(a, b)| *b == sky && *a != sky)
                .count();
            samples += 1;
            // The camera and craft, as the desktop's `--camera-pose` and `--pose` take them.
            let at = session.view().0.inverse();
            let body = session.drive.world.ships[0].physics.body.position;
            let pose = [
                at.w_axis.truncate(),
                -at.z_axis.truncate(),
                at.y_axis.truncate(),
            ]
            .map(|v| format!("{:.3},{:.3},{:.3}", v.x, v.y, v.z))
            .join(",");
            let craft = format!("{:.3},{:.3},{:.3}", body.x, body.y, body.z);
            let view = if rear { "rear" } else { "chase" };
            if pixels > 0 {
                differing += 1;
                worst = worst.max(pixels);
                lines.push(format!(
                    "tick {tick} {view}: {pixels} pixels, {holes} to sky, draws {sets_draws}/{all_draws} camera {pose} craft {craft}"
                ));
                if (holes > HOLES || pixels > LARGE) && kept < KEPT {
                    kept += 1;
                    let at = format!("sdmc:/oag-n3ds/sweep-{tick}-{view}");
                    std::fs::write(format!("{at}-all.raw"), &all).ok();
                    std::fs::write(format!("{at}-sets.raw"), &sets).ok();
                }
            }
        }
        session.look_back = false;
    }
    let mut table = vec![format!(
        "{samples} pictures, {differing} differ, most {worst} of 96000 pixels, {:.0} s",
        started.elapsed().as_secs_f64()
    )];
    std::fs::write(
        "sdmc:/oag-n3ds/sweep.txt",
        table
            .iter()
            .chain(&lines)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
    .ok();
    table.extend(lines.into_iter().take(20));
    Ok(table)
}

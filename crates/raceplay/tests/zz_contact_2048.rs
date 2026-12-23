//! A sweep for 2048's wall contacts over scripted half minutes from the original's grid pose, printed
//! and never asserted (`docs/ghidra/functions/vita-2048-eu-v104/wall-contacts.md`). Returns at once
//! unless `OAG_SWEEP` is set; `OAG_SWEEP_EVENT` picks the campaign event.

use oag_core::buttons::{Button, Input};
use oag_core::math::{Mat3, Quat, Vec3};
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
    let source = source.display().to_string();
    let Ok(event) = std::env::var("OAG_SWEEP_EVENT") else {
        let opened = oag_source::title::open_source(&source, Vec::new(), Vec::new()).unwrap();
        let mut archives = opened.archives;
        let bytes = archives.read_name(oag_2048::campaign::SP_XML).unwrap();
        let doc = oag_2048::campaign::parse(&String::from_utf8(bytes).unwrap());
        for event in oag_tables::mjolnir::campaign::events(&doc) {
            let mode = oag_2048::campaign::race_terms(&doc, &event).map(|t| t.mode);
            let track = event
                .track
                .and_then(|r| oag_2048::campaign::track_for(&doc, r));
            if mode == Some("time_trial") {
                println!(
                    "EVENT {:?} laps {:?} class {:?} {track:?}",
                    event.name, event.laps, event.speed_class
                );
            }
        }
        return;
    };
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
                source: source.clone(),
                ..race::Options::default()
            },
            &event,
        )
        .expect("loading the event");
        if let oag_title::contact_cue::ContactCues::Impulse(law) = &mut loaded.setup.contact_cues {
            law.value.grind_played = true;
        }
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        race.core.sim.set_pilot_assist(level);
        for _ in 0..(oag_race::COUNTDOWN_TICKS + 60) {
            race.tick(&PlayerInputs::none());
        }
        println!(
            "OWN start {:?}",
            race.core.sim.world.ships[0].physics.body.position
        );
        let up = Vec3::new(0.0, 1.0, 0.025).normalize();
        let forward = Vec3::new(0.0, 0.025, -1.0).normalize();
        let back = (-forward - up * (-forward).dot(up)).normalize();
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.position = Vec3::new(671.3, 263.47, 1430.7);
        body.orientation = Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)).normalize();
        body.linear_velocity = Vec3::ZERO;
        body.angular_velocity = Vec3::ZERO;
        race.core.sim.drain_cues();

        let mut seen = race.core.sim.wall_contact_ticks_of(0);
        let (mut touching, mut speed, mut grinds, mut hits) = (Vec::new(), 0.0, 0, 0);
        for tick in 0..1800 {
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
        // The original steps at 30 Hz: a frame of its is two ticks here.
        let frames: Vec<bool> = touching.chunks(2).map(|c| c.contains(&true)).collect();
        let mut lengths: Vec<usize> = frames
            .chunk_by(|a, b| a == b)
            .filter(|run| run[0])
            .map(<[bool]>::len)
            .collect();
        lengths.sort_unstable();
        println!(
            "OURS assist={level:?} amp={amplitude}: frames {} episodes {} longest {} median {} grinds {grinds} hits {hits} speed {:.1}",
            lengths.iter().sum::<usize>(),
            lengths.len(),
            lengths.last().copied().unwrap_or(0),
            lengths.get(lengths.len() / 2).copied().unwrap_or(0),
            speed / 1800.0,
        );
    }
}

/// One step of ours from each captured frame against the original's next frame, at the frame's `dt`
/// in one step and in two of half. Rows: `t steer vel rate r0 up fw pos imp walls`, from a capture of
/// `scripts/vita-2048-wall-contacts.py`; `OAG_2048_WALL=<file>` names them.
#[test]
#[ignore = "a printing walk: set OAG_2048_WALL to a flattened capture"]
fn zz_step_2048() {
    let Ok(path) = std::env::var("OAG_2048_WALL") else {
        return;
    };
    let source = oag_testdata::repo_root().join("data/extracted/vita/PCSF00007");
    if !source.is_dir() {
        return;
    }
    let loaded = race::load_event(
        &race::Options {
            source: source.display().to_string(),
            ..race::Options::default()
        },
        "2048 - Event 3-1",
    )
    .expect("loading the event");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let mut template = race.core.sim.world.ships[0].physics;
    template.hover_cap = None;
    template.on_grid = false;
    let files = std::fs::read_to_string(path).expect("the list of captures");
    for file in files.lines() {
        let rows: Vec<Vec<f32>> = std::fs::read_to_string(file)
            .expect("reading the capture")
            .lines()
            .map(|l| l.split(' ').map(|v| v.parse().expect("a number")).collect())
            .collect();
        let v3 = |r: &[f32], at: usize| Vec3::new(r[at], r[at + 1], r[at + 2]);
        for steps in [1_u32, 2] {
            let (mut n, mut same, mut theirs_n, mut ours_n) = (0, 0, 0, 0);
            let (mut pos_err, mut vel_err, mut hit_err) = (Vec::new(), Vec::new(), Vec::new());
            for pair in rows.windows(2) {
                let (from, to) = (&pair[0], &pair[1]);
                let dt = to[0] - from[0];
                if dt > 0.036 || dt < 0.03 {
                    continue;
                }
                let (vel, rate, up, fw, pos) = (
                    v3(from, 2),
                    v3(from, 5),
                    v3(from, 11),
                    v3(from, 14),
                    v3(from, 17),
                );
                let mut state = template;
                let up = up.normalize();
                let back = (-fw - up * (-fw).dot(up)).normalize();
                state.body.position = pos;
                state.body.orientation =
                    Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)).normalize();
                state.body.linear_velocity = vel;
                state.body.angular_velocity = -(up.cross(fw) * rate.x + up * rate.y + fw * rate.z);
                state.grounded = 1.0;
                state.grounded_prev = 1.0;
                state.thrust = 100.0;
                let controls = oag_physics::ShipControls {
                    steer_x: to[1],
                    thrust: 1.0,
                    ..Default::default()
                };
                let sim = &race.core.sim;
                let mut touched = false;
                for _ in 0..steps {
                    let evaluated = oag_physics::step(
                        &mut state,
                        &controls,
                        &sim.world.ships[0].handling,
                        &sim.step_environment(),
                        sim.collision(),
                        dt / steps as f32,
                    );
                    touched |= evaluated.wall.contacts > 0;
                }
                let theirs = to[21] > 0.0;
                n += 1;
                same += u32::from(theirs == touched);
                theirs_n += u32::from(theirs);
                ours_n += u32::from(touched);
                pos_err.push((state.body.position - v3(to, 17)).length());
                vel_err.push((state.body.linear_velocity - v3(to, 2)).length());
                if theirs && touched {
                    hit_err.push((state.body.linear_velocity - v3(to, 2)).length());
                }
            }
            pos_err.sort_by(f32::total_cmp);
            vel_err.sort_by(f32::total_cmp);
            hit_err.sort_by(f32::total_cmp);
            println!(
                "HITS {} x{steps}: {} frames both touch, velocity median {:.4} p25 {:.4} within 0.05 {}",
                file.rsplit('/').next().unwrap_or(file),
                hit_err.len(),
                hit_err.get(hit_err.len() / 2).copied().unwrap_or(0.0),
                hit_err.get(hit_err.len() / 4).copied().unwrap_or(0.0),
                hit_err.iter().filter(|e| **e < 0.05).count(),
            );
            println!(
                "STEP {} x{steps}: {n} frames, contact theirs {theirs_n} ours {ours_n} agree {same}, position off median {:.4} p90 {:.4}, velocity median {:.3} p90 {:.3}",
                file.rsplit('/').next().unwrap_or(file),
                pos_err[n as usize / 2],
                pos_err[n as usize * 9 / 10],
                vel_err[n as usize / 2],
                vel_err[n as usize * 9 / 10],
            );
        }
    }
}

/// Half a minute of our craft physics alone from the original's grid pose, the stick and throttle as
/// the captures drove them, stepped at 30 Hz as the original steps and at 60 Hz as the race does.
#[test]
#[ignore = "a printing sweep: set OAG_SWEEP to run it"]
fn zz_rate_2048() {
    if std::env::var("OAG_SWEEP").is_err() {
        return;
    }
    let source = oag_testdata::repo_root().join("data/extracted/vita/PCSF00007");
    if !source.is_dir() {
        return;
    }
    let loaded = race::load_event(
        &race::Options {
            source: source.display().to_string(),
            ..race::Options::default()
        },
        "2048 - Event 3-1",
    )
    .expect("loading the event");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let mut template = race.core.sim.world.ships[0].physics;
    template.hover_cap = None;
    template.on_grid = false;
    for level in [Level::Extreme, Level::Off] {
        race.core.sim.set_pilot_assist(level);
        for amplitude in [1.0_f32, 0.5, 0.0] {
            for hz in [30_u32, 60] {
                let dt = 1.0 / hz as f32;
                let mut state = template;
                let up = Vec3::new(0.0, 1.0, 0.025).normalize();
                let forward = Vec3::new(0.0, 0.025, -1.0).normalize();
                let back = (-forward - up * (-forward).dot(up)).normalize();
                state.body.position = Vec3::new(671.3, 263.47, 1430.7);
                state.body.orientation =
                    Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)).normalize();
                state.body.linear_velocity = Vec3::ZERO;
                state.body.angular_velocity = Vec3::ZERO;
                state.thrust = 100.0;
                let mut touching = Vec::new();
                let mut speed = 0.0;
                for step in 0..30 * hz {
                    let t = step as f32 * dt;
                    let controls = oag_physics::ShipControls {
                        steer_x: amplitude * (std::f32::consts::TAU * t / 2.5).sin(),
                        thrust: 1.0,
                        ..Default::default()
                    };
                    let sim = &race.core.sim;
                    let evaluated = oag_physics::step(
                        &mut state,
                        &controls,
                        &sim.world.ships[0].handling,
                        &sim.step_environment(),
                        sim.collision(),
                        dt,
                    );
                    touching.push(evaluated.wall.contacts > 0);
                    speed += state.body.linear_velocity.length();
                }
                let frames: Vec<bool> = touching
                    .chunks((hz / 30) as usize)
                    .map(|c| c.contains(&true))
                    .collect();
                let mut lengths: Vec<usize> = frames
                    .chunk_by(|a, b| a == b)
                    .filter(|run| run[0])
                    .map(<[bool]>::len)
                    .collect();
                lengths.sort_unstable();
                println!(
                    "RATE {hz}Hz assist={level:?} amp={amplitude}: frames {} episodes {} longest {} median {} speed {:.1}",
                    lengths.iter().sum::<usize>(),
                    lengths.len(),
                    lengths.last().copied().unwrap_or(0),
                    lengths.get(lengths.len() / 2).copied().unwrap_or(0),
                    speed / touching.len() as f32,
                );
            }
        }
    }
}

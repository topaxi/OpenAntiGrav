//! `--pose-hold` puts a posed craft back on its pose at the last tick, and nothing else does.
//!
//! A craft resting after GO on a banked slot turns, in the original as in ours (bank-to-yaw, see
//! `docs/physics/grid-state.md`, "A resting craft after GO turns, in the original too"). A
//! comparison pair poses ours at the original's pose at race clock `T` and runs the countdown and
//! `T` seconds, so without the hold ours turns a second time. Amphiseum Black's start slot is
//! banked: 900 ticks turn it about 1.3 degrees.

use std::path::Path;
use std::process::Command;

const TICKS: &str = "900";

/// The heading (degrees) and position of the first and last rows of a posed, inputless run.
fn run(image: &Path, scratch: &Path, hold: bool) -> ((f64, [f64; 3]), (f64, [f64; 3])) {
    let out = scratch.join(format!("hold-{hold}.csv"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--mode",
            "time_trial",
            "--class",
            "venom",
        ])
        .args(["--track", r"Data\Environments\09_Track\track.vex"])
        .arg("--pose=-527.0,3.5039,107.0888,-1.7")
        .args(["--ticks", TICKS])
        .arg("--trace-out")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"));
    if hold {
        command.arg("--pose-hold");
    }
    assert!(command.status().expect("running oag-game").success());
    let text = std::fs::read_to_string(&out).expect("reading the trace");
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().expect("a header").split(',').collect();
    let column = |name: &str| header.iter().position(|h| *h == name).expect(name);
    let rows: Vec<Vec<f64>> = lines
        .map(|line| line.split(',').map(|v| v.parse().unwrap_or(0.0)).collect())
        .collect();
    let pose = |row: &Vec<f64>| {
        let heading = row[column("fwd_x")]
            .atan2(-row[column("fwd_z")])
            .to_degrees();
        let position = ["pos_x", "pos_y", "pos_z"].map(|c| row[column(c)]);
        (heading, position)
    };
    let last = rows.last().expect("rows");
    assert_eq!(last[column("tick")].to_string(), TICKS);
    (pose(&rows[0]), pose(last))
}

fn scratch() -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir("pose-hold")
}

#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn a_held_pose_is_the_start_pose_after_the_clock_has_run() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = scratch();
    let (start, end) = run(&image, &scratch, false);
    let (held_start, held_end) = run(&image, &scratch, true);
    std::fs::remove_dir_all(&scratch).ok();

    // Unheld, the resting craft turns: the double count the hold exists for.
    assert!(
        (end.0 - start.0).abs() > 0.5,
        "an unheld resting craft on a banked slot turns: {start:?} -> {end:?}"
    );
    // Held, the last row is the start pose, exactly (the same f32s written back).
    assert_eq!(held_end, held_start, "the held pose at tick {TICKS}");
    assert_eq!(held_start, start, "the hold does not move the start");
}

/// Platinum Rush's ribbon follows the hull when the pose is put back (Pulse PS2's pair, a streak
/// at the angle the resting craft had turned to).
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn a_held_pose_takes_the_engine_ribbon_with_the_hull() {
    use oag_core::math::Quat;

    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        track: Some(r"Data\Environments\13_Track\track.vex".to_string()),
        seed: Some(1),
        opponents: false,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let held = oag_game::race_capture::pose_hold::StartPose::of(&race);
    let input = oag_gameplay::PlayerInputs::none();
    for _ in 0..120 {
        race.tick(&input);
    }
    // The resting craft turns under the clock (bank-to-yaw): put it a third of a turn round,
    // then let the ribbon lay samples along the turned hull.
    race.place_player(
        race.core.ship().physics.body.position,
        Quat::from_rotation_y(0.6) * race.core.ship().physics.body.orientation,
    );
    for _ in 0..20 {
        race.tick(&input);
    }
    let (_, back_turned) = race.exhaust().newest_trail_sample().expect("a trail");
    assert!(
        back_turned.dot(-race.core.ship().physics.body.forward()) > 0.999,
        "the ribbon is laid along the hull as it is flown"
    );

    held.restore(&mut race);
    let (head, back) = race.exhaust().newest_trail_sample().expect("a trail");
    let hull_back = -race.core.ship().physics.body.forward();
    assert!(
        back.dot(hull_back) > 0.999,
        "the ribbon points back along the restored hull: {back:?} against {hull_back:?}"
    );
    let nozzle = race.nozzle().expect("an engine flare");
    assert!(
        (head - nozzle).length() < 0.05,
        "the ribbon's head is at the restored nozzle: {head:?} against {nozzle:?}"
    );
}

/// Tech de Ra's start grid is inside a stretch whose spline points dim the hull's lights and the
/// posed place is not: a held frame lights the hull by the place it stands, not by where the
/// craft had drifted when the ticks ran out.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_held_frame_takes_the_hull_light_of_its_own_place() {
    use oag_core::math::Vec3;

    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        track: Some(r"Data\Environments\04_Track\track.vex".to_string()),
        seed: Some(1),
        opponents: false,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let input = oag_gameplay::PlayerInputs::none();
    let grid = race.core.ship().physics.body.position;
    let turn = race.core.ship().physics.body.orientation;
    let grid_light = race.ship_hull_scale(0);

    race.place_player(Vec3::new(-591.75, 142.80, -204.82), turn);
    race.tick(&input);
    let held = oag_game::race_capture::pose_hold::StartPose::of(&race);
    let posed_light = race.ship_hull_scale(0);
    assert_ne!(
        posed_light, grid_light,
        "the two places are lit differently"
    );

    race.place_player(grid, turn);
    race.tick(&input);
    held.restore_for_frame(&mut race);
    assert_eq!(race.ship_hull_scale(0), posed_light);
}

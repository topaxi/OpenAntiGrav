//! One craft round a Pulse circuit. The buttons sit where the PSP's do: B thrusts, A
//! absorbs, Y fires, X looks back, L and R are the airbrakes, the circle pad or d-pad
//! steers and pitches. START quits, SELECT restarts. The lower screen shows the race.
//!
//! From its RomFS (`n3ds-packer`, `n3ds-check`): `circuit.pack`, `ship.pack`, `track.vex`,
//! `handling.xml`, `global.xml` and, to compare this machine with the desktop, `replay.bin`,
//! which is flown once before the race starts. Figures go to `sdmc:/oag-n3ds/drive.txt`.
//! With a `bench` or `sweep` file and `lap.bin` beside them it measures that lap or checks
//! its scenery instead (`measure.rs`).

use ctru::prelude::*;
use n3ds_drive::replay::{self, Pad, State};
use n3ds_drive::{Button, Drive, Files, Input, TICK_SECONDS};
use oag_console_pack as pack;
use oag_core::math::{Mat4, Vec3};
use oag_race::chase_rig::ChaseParams;
use scene::Scene;

#[allow(dead_code)] // the flight path is the circuit program's
mod camera;
#[path = "camera_math.rs"]
mod math;
mod gpu;
#[allow(dead_code)] // the figures `sim` prints and this program does not
mod machine;
mod measure;
mod moving;
mod scene;
mod view;
// The chase camera the desktop draws with, the file itself.
#[path = "../../../../crates/render/src/camera/chase.rs"]
#[allow(dead_code)]
mod chase;

// The rear view the desktop draws while looking back, and the constant it takes from
// the cockpit view, the files themselves.
#[path = "../../../../crates/render/src/camera/backward.rs"]
#[allow(dead_code)]
mod backward;
#[path = "../../../../crates/render/src/camera/internal.rs"]
#[allow(dead_code)]
mod internal;

const REPORT: &str = "sdmc:/oag-n3ds/drive.txt";
const SKY: u32 = 0x3048_70ff;
/// The most ticks a late frame catches up with.
const MOST_TICKS: u32 = 2;

/// What is drawn: the circuit, the craft, and where the camera can see from where.
struct World {
    circuit: Scene,
    ship: Scene,
    hull: Vec<usize>,
    points: Vec<pack::PathPoint>,
}

impl World {
    /// The circuit's draws the camera at `session` can see; without `sets` only the view
    /// test culls.
    fn visible(&self, session: &Session, sets: bool) -> Vec<usize> {
        let (view, fov, eye_at) = session.view();
        let body = session.drive.world.ships[0].physics.body.position;
        let visible_from = |p: Vec3| {
            self.points
                .iter()
                .min_by(|a, b| {
                    let d = |q: &pack::PathPoint| Vec3::from_array(q.position).distance_squared(p);
                    d(a).total_cmp(&d(b))
                })
                .map_or(u64::MAX, |point| point.visible)
        };
        let in_sight = if sets {
            visible_from(eye_at) | visible_from(body)
        } else {
            u64::MAX
        };
        (0..self.circuit.draws.len())
            .filter(|&i| {
                let draw = &self.circuit.draws[i];
                draw.sections & in_sight != 0
                    && camera::sees_at(&view, draw.centre, draw.radius, fov)
            })
            .collect()
    }

    /// Draws `visible` and the craft, for one eye at `slider` 0 and for both above it.
    fn draw(&mut self, screen: &mut gpu::Gpu, session: &Session, visible: &[usize], slider: f32) {
        let (view, fov, _) = session.view();
        let model = view * session.model();
        let eyes: &[(usize, f32)] = if slider > 0.0 {
            &[(0, 1.0), (1, -1.0)]
        } else {
            &[(0, 0.0)]
        };
        for &(eye, side) in eyes {
            screen.eye(eye, SKY, camera::eye_rows_at(view, side, slider, fov));
            self.circuit.draw(screen, visible);
            if !session.look_back {
                screen.matrix(camera::eye_rows_at(model, side, slider, fov));
                self.ship.draw(screen, &self.hull);
            }
        }
    }
}

struct Assets {
    track: Vec<u8>,
    handling: Vec<u8>,
    global: Vec<u8>,
}

impl Assets {
    fn drive(&self) -> Result<Drive, String> {
        Drive::load(&Files {
            track: &self.track,
            handling: &self.handling,
            global: &self.global,
        })
    }
}

/// The craft, the camera behind it and the buttons' edges.
struct Session {
    drive: Drive,
    params: ChaseParams,
    camera: chase::Chase,
    buttons: Input,
    /// Looking back is the view's own: the simulation never reads it.
    look_back: bool,
}

impl Session {
    fn new(assets: &Assets) -> Result<Self, String> {
        let drive = assets.drive()?;
        let params = view::params_of(drive.camera);
        let camera = chase::Chase::snapped(view::target_of(&drive.world.ships[0].physics), &params);
        Ok(Self {
            drive,
            params,
            camera,
            buttons: Input::default(),
            look_back: false,
        })
    }

    fn tick(&mut self, pad: Pad) {
        let snapshot = pad.snapshot(&mut self.buttons);
        self.look_back =
            snapshot.buttons.is_held(Button::Triangle) && !self.drive.world.race[0].finished;
        self.drive.tick(&snapshot);
        let target = view::target_of(&self.drive.world.ships[0].physics);
        if self.drive.moved {
            self.camera = chase::Chase::snapped(target, &self.params);
        } else {
            self.camera.advance(target, &self.params, TICK_SECONDS);
        }
    }

    /// [`view::of`] for the craft flown.
    fn view(&self) -> (Mat4, f32, Vec3) {
        view::of(
            &self.drive.world.ships[0].physics,
            &self.camera,
            &self.params,
            self.drive.rear,
            self.drive.rear_rig,
            self.look_back,
        )
    }

    /// Where the hull is drawn.
    fn model(&self) -> Mat4 {
        view::model(&self.drive.world.ships[0].physics)
    }
}

/// Flies the desktop's recording and says whether this machine got the same.
fn check(assets: &Assets, recording: &[u8]) -> Vec<String> {
    let Some(ticks) = replay::read(recording) else {
        return vec!["replay.bin does not read".to_owned()];
    };
    let mut drive = match assets.drive() {
        Ok(drive) => drive,
        Err(error) => return vec![error],
    };
    let mut buttons = Input::default();
    machine::clear_fp_flags();
    let started = std::time::Instant::now();
    let mut first = None;
    for (tick, (pad, want)) in ticks.iter().enumerate() {
        drive.tick(&pad.snapshot(&mut buttons));
        let got = State::of(&drive);
        if first.is_none()
            && let Some(field) = got.difference(want)
        {
            first = Some((tick, field, got, *want));
        }
    }
    let each = started.elapsed().as_secs_f64() * 1e3 / ticks.len().max(1) as f64;
    let flags = machine::fpscr();
    let mut lines = match first {
        None => vec![format!("SAME AS DESKTOP: {} ticks", ticks.len())],
        Some((tick, field, got, want)) => {
            let mut lines = vec![format!("DIFFERS at tick {tick}: {field}")];
            lines.push(format!("got  {:08x?}", got.position));
            lines.push(format!("want {:08x?}", want.position));
            lines
        }
    };
    lines.push(format!("{each:.2} ms a tick, final {:016x}", drive.hash()));
    lines.push(format!("pads {}, FPSCR {flags:08x}", drive.pads_crossed));
    lines
}

fn clock(ticks: u64) -> String {
    let hundredths = ticks * 100 / 60;
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

/// The lower screen, redrawn in place.
fn hud(session: &Session, verdict: &[String], frame: &str) {
    let drive = &session.drive;
    let ship = &drive.world.ships[0];
    let race = &drive.world.race[0];
    let tick = drive.world.tick;
    let speed = ship.physics.body.linear_velocity.length() * oag_core::math::SPEED_TO_KMH;
    let shield = ship.physics.shield / ship.handling.dimensions.shield.max(1.0) * 100.0;
    let counting = oag_race::COUNTDOWN_TICKS.saturating_sub(tick);
    let status = if counting > 0 {
        format!("START IN {}", counting.div_ceil(60))
    } else {
        String::new()
    };
    let laps = race
        .laps_target
        .map_or_else(String::new, |n| format!("/{n}"));
    let best = race
        .best_lap_ticks
        .map_or_else(|| "-".to_owned(), |t| clock(u64::from(t)));
    let mut lines = vec![
        status,
        format!("  SPEED   {speed:4.0} km/h"),
        format!("  LAP     {}{laps}", race.lap.max(1)),
        format!("  TIME    {}", clock(race.lap_ticks(tick))),
        format!("  BEST    {best}"),
        format!("  SHIELD  {shield:3.0} %"),
        String::new(),
        format!(
            "respawns {}  speed pads {}",
            drive.respawns, drive.pads_crossed
        ),
        frame.to_owned(),
        String::new(),
    ];
    lines.extend(verdict.iter().cloned());
    lines.resize(25, String::new());
    print!("\x1b[1;1H");
    for line in lines {
        println!("{line:<39.39}");
    }
    print!("\x1b[26;1HB go  A absorb  Y fire  X look back");
    print!("\x1b[27;1HL/R brake  SELECT new  START quit");
}

/// The 3DS's keys as the original's buttons, each where the PSP has it.
fn held(keys: KeyPad) -> u32 {
    [
        (KeyPad::B, Button::Cross),
        (KeyPad::A, Button::Circle),
        (KeyPad::Y, Button::Square),
        (KeyPad::X, Button::Triangle),
        (KeyPad::L, Button::L),
        (KeyPad::R, Button::R),
        (KeyPad::DPAD_UP, Button::Up),
        (KeyPad::DPAD_DOWN, Button::Down),
        (KeyPad::DPAD_LEFT, Button::Left),
        (KeyPad::DPAD_RIGHT, Button::Right),
    ]
    .iter()
    .filter(|(key, _)| keys.contains(*key))
    .fold(0, |mask, (_, button)| mask | button.bit())
}

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

fn run(apt: &Apt, hid: &mut Hid) -> Result<(), String> {
    let read =
        |name: &str| std::fs::read(format!("romfs:/{name}")).map_err(|e| format!("{name}: {e}"));
    println!("loading...");
    let assets = Assets {
        track: read("track.vex")?,
        handling: read("handling.xml")?,
        global: read("global.xml")?,
    };
    let Some(mut screen) = gpu::Gpu::new(0x20_0000) else {
        return Err("citro3d did not start".to_owned());
    };
    let mut world = {
        let bytes = read("circuit.pack")?;
        let circuit = pack::read(&bytes).map_err(|e| e.to_string())?;
        let hull = read("ship.pack")?;
        let ship = pack::read(&hull).map_err(|e| e.to_string())?;
        let ship = Scene::load(&ship)?;
        World {
            points: circuit.path.clone(),
            circuit: Scene::load(&circuit)?,
            hull: (0..ship.draws.len()).collect(),
            ship,
        }
    };
    if let Some(lines) = measure::run(apt, hid, &mut screen, &mut world, &assets)? {
        println!("\x1b[2J\x1b[H{}", lines.join("\n"));
        std::fs::write(REPORT, lines.join("\n") + "\n").ok();
        println!("\nDONE - START quits");
        while apt.main_loop() {
            hid.scan_input();
            if hid.keys_down().contains(KeyPad::START) {
                break;
            }
            // SAFETY: the screens are open.
            unsafe {
                ctru_sys::gfxFlushBuffers();
                ctru_sys::gspWaitForEvent(ctru_sys::GSPGPU_EVENT_VBlank0, true);
            }
        }
        return Ok(());
    }
    let mut verdict = match read("replay.bin") {
        Ok(recording) => {
            println!("comparing with the desktop...");
            check(&assets, &recording)
        }
        Err(_) => Vec::new(),
    };
    let mut report = verdict.clone();
    report.extend(machine::memory());
    let loading = std::time::Instant::now();
    let mut session = Session::new(&assets)?;
    report.push(format!(
        "craft and collision loaded in {:.0} ms",
        loading.elapsed().as_secs_f64() * 1e3
    ));
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    verdict.truncate(5);
    println!("\x1b[2J");

    if !screen.overlapped() {
        return Err("no memory for a second command buffer".to_owned());
    }
    let mut last = now();
    let mut owed = 0.0_f64;
    let tick_seconds = f64::from(TICK_SECONDS);
    let (mut frames, mut late, mut cpu_sum, mut gpu_sum, mut sim_sum) = (0_u32, 0, 0.0, 0.0, 0.0);
    let mut since = now();
    let mut line = String::new();
    let ticks_a_second = f64::from(ctru_sys::SYSCLOCK_ARM11);
    while apt.main_loop() {
        // SAFETY: reads the slider's position, 0 to 1.
        let slider = unsafe { ctru_sys::osGet3DSliderState() };

        // Fixed ticks: a late frame runs two, never a longer one. A frame within 2 ms of
        // one tick counts as one, so the screen's 59.8 Hz never drops or doubles one.
        // A frame ends with the wait for the screen, so the time and the keys are read
        // straight after it: the lower screen's redraw would otherwise make one frame long
        // and the next short, and the keys would be a frame old. The ticks and the culling
        // run while the GPU draws the frame before.
        let at = now();
        hid.scan_input();
        let down = hid.keys_down();
        if down.contains(KeyPad::START) {
            break;
        }
        if down.contains(KeyPad::SELECT) {
            session = Session::new(&assets)?;
            (last, owed) = (at, 0.0);
        }
        let (x, y) = hid.circlepad_position();
        let pad = Pad {
            held: held(hid.keys_held()),
            x,
            y,
        };
        let mut passed = (at - last) as f64 / ticks_a_second;
        last = at;
        if (passed - tick_seconds).abs() < 0.002 {
            passed = tick_seconds;
        }
        owed += passed;
        let before = now();
        let mut ran = 0;
        while owed >= tick_seconds - 1e-9 && ran < MOST_TICKS {
            session.tick(pad);
            owed -= tick_seconds;
            ran += 1;
        }
        if owed > tick_seconds {
            owed = 0.0;
        }
        late += u32::from(ran > 1);
        sim_sum += (now() - before) as f64 / ticks_a_second * 1e3;

        let visible = world.visible(&session, true);

        // The figures and the lower screen, before the frame is recorded: nothing may sit
        // between the wait for the screen, at its end, and the next time sample.
        if frames > 0 && frames % 60 == 0 {
            let each = (now() - since) as f64 / ticks_a_second * 1e3 / 60.0;
            since = now();
            line = format!(
                "{each:.1}ms CPU {:.1} GPU {:.1} sim {:.1} late {late}",
                cpu_sum / 60.0,
                gpu_sum / 60.0,
                sim_sum / 60.0
            );
            report.push(format!("frame {frames} draws {}: {line}", visible.len()));
            (cpu_sum, gpu_sum, sim_sum, late) = (0.0, 0.0, 0.0, 0);
            if frames % 600 == 0 {
                std::fs::write(REPORT, report.join("\n") + "\n").ok();
            }
        }
        if frames % 6 == 3 {
            hud(&session, &verdict, &line);
            // SAFETY: the screens are open. The console's text is in cached memory.
            unsafe { ctru_sys::gfxFlushBuffers() };
        }

        screen.begin_frame(true);
        world.draw(&mut screen, &session, &visible, slider);
        let (processing, drawing, _) = screen.end_frame(true);
        cpu_sum += f64::from(processing);
        gpu_sum += f64::from(drawing);
        frames += 1;
    }
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    Ok(())
}

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.bottom_screen.borrow_mut());
    machine::set_fast(true);
    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    // SAFETY: mounts the `.3dsx`'s own file system; the name is static.
    unsafe {
        let _ = ctru_sys::romfsMountSelf(c"romfs".as_ptr());
    };
    if let Err(why) = run(&apt, &mut hid) {
        println!("{why}\nPress START to quit.");
        std::fs::write(REPORT, format!("{why}\n")).ok();
        while apt.main_loop() {
            hid.scan_input();
            if hid.keys_down().contains(KeyPad::START) {
                break;
            }
            gfx.wait_for_vblank();
        }
    }
}

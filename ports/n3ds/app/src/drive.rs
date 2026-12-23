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
use oag_race::chase_rig::{ChaseParams, Target};

#[allow(dead_code)] // the flight path is the circuit program's
mod camera;
mod gpu;
#[allow(dead_code)] // the figures `sim` prints and this program does not
mod machine;
mod measure;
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
/// The two lines `oag_raceplay` widens its view by: degrees a unit of forward speed, and
/// the field of view's authored shape (`speed_widened_fov_deg`, `AUTHORED_ASPECT`).
const SPEED_FOV_GAIN_DEG: f32 = 0.075;
const AUTHORED_ASPECT: f32 = 480.0 / 272.0;
/// The drawn hull's turn and scale (`oag_raceplay`'s `drawable::model_matrix_of`).
const MODEL_YAW: f32 = std::f32::consts::PI;
const MODEL_SCALE: f32 = 0.75;
/// The most ticks a late frame catches up with.
const MOST_TICKS: u32 = 2;

/// One pack's geometry and textures, loaded for drawing.
struct Scene {
    draws: Vec<pack::Draw>,
    materials: Vec<pack::Material>,
    linear: Vec<gpu::Texture>,
    video: Vec<Option<gpu::Texture>>,
    vertices: gpu::Linear,
    indices: gpu::Linear,
    placed: Vec<(usize, usize)>,
}

impl Scene {
    fn load(circuit: &pack::Pack<'_>) -> Result<Self, &'static str> {
        let linear = circuit
            .pica
            .textures
            .iter()
            .map(|source| gpu::Texture::new(source, false).ok_or("out of memory for textures"))
            .collect::<Result<Vec<_>, _>>()?;
        let video = circuit
            .pica
            .textures
            .iter()
            .map(|source| gpu::Texture::new(source, true))
            .collect();
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let mut placed = Vec::new();
        for geometry in &circuit.pica.geometry {
            placed.push((vertices.len(), indices.len()));
            vertices.extend_from_slice(geometry.vertices);
            indices.extend_from_slice(geometry.indices);
        }
        Ok(Self {
            draws: circuit.draws.clone(),
            materials: circuit.materials.clone(),
            linear,
            video,
            vertices: gpu::Linear::copy_of(&vertices).ok_or("out of memory for vertices")?,
            indices: gpu::Linear::copy_of(&indices).ok_or("out of memory for indices")?,
            placed,
        })
    }

    fn draw(&mut self, screen: &mut gpu::Gpu, which: &[usize]) {
        let mut state = None;
        let mut bound = None;
        for &i in which {
            let draw = &self.draws[i];
            let wanted = (draw.material, draw.culled, draw.writes_depth);
            if state != Some(wanted) {
                state = Some(wanted);
                let material = &self.materials[usize::from(draw.material)];
                screen.material(material, draw.culled, draw.writes_depth);
            }
            if bound != Some(draw.texture) {
                bound = Some(draw.texture);
                let at = usize::from(draw.texture);
                let texture = match self.video.get_mut(at) {
                    Some(Some(texture)) => Some(texture),
                    _ => self.linear.get_mut(at),
                };
                screen.texture(texture);
            }
            screen.draw(
                &self.vertices,
                self.placed[i].0,
                &self.indices,
                self.placed[i].1,
                draw.indices,
            );
        }
    }
}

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

/// `oag_raceplay`'s `camera::chase_params` and `target_of`.
fn params_of(drive: &Drive) -> ChaseParams {
    let block = drive.camera;
    ChaseParams {
        fov: block.fov,
        lookat_height: block.lookat_height,
        lookat_length: block.lookat_length,
        pos_height: block.pos_height,
        pos_length: -block.pos_length,
        spring_horiz: block.spring_horiz,
        spring_vert: block.spring_vert,
        craft_scale: MODEL_SCALE,
        view_sheared: false,
    }
}

fn target_of(drive: &Drive) -> Target {
    let body = &drive.world.ships[0].physics.body;
    Target {
        position: body.position,
        forward: body.forward(),
        up: body.up(),
    }
}

impl Session {
    fn new(assets: &Assets) -> Result<Self, String> {
        let drive = assets.drive()?;
        let params = params_of(&drive);
        let camera = chase::Chase::snapped(target_of(&drive), &params);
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
        let target = target_of(&self.drive);
        if self.drive.moved {
            self.camera = chase::Chase::snapped(target, &self.params);
        } else {
            self.camera.advance(target, &self.params, TICK_SECONDS);
        }
    }

    /// The view matrix and the vertical field of view in radians: the authored one,
    /// widened with speed, fitted to this narrower screen.
    fn view(&self) -> (Mat4, f32, Vec3) {
        let target = target_of(&self.drive);
        let body = &self.drive.world.ships[0].physics.body;
        let speed = body.linear_velocity.dot(body.forward());
        let rear = self.drive.rear;
        let rig = self.drive.rear_rig;
        let (authored, widen) = if self.look_back {
            (rear.fov, rig.speed_widen.value)
        } else {
            (self.params.fov, true)
        };
        let gain = if widen { SPEED_FOV_GAIN_DEG } else { 0.0 };
        let degrees = (authored + gain * speed).clamp(1.0, 179.0);
        let half = (degrees.to_radians() * 0.5).tan() * AUTHORED_ASPECT / (400.0 / 240.0);
        let fov = 2.0 * half.atan();
        if !self.look_back {
            let eye = self.camera.eye(target, &self.params);
            return (self.camera.view(target, &self.params), fov, eye);
        }
        let behind = backward::BackwardParams {
            fov: rear.fov,
            length: rear.length,
            pitch: rear.pitch,
            rise: rig.rise.value,
            speed_widen: rig.speed_widen.value,
            hides_hull_fx: rig.hides_hull_fx.value,
            hides_absorb: rig.hides_absorb.value,
        };
        let ship = &self.drive.world.ships[0].physics;
        let view = backward::view(
            target,
            &behind,
            ship.roll_phase,
            ship.steer_lean,
            Vec3::ZERO,
        );
        (view, fov, backward::eye(target, &behind, Vec3::ZERO))
    }

    /// Where the hull is drawn.
    fn model(&self) -> Mat4 {
        let ship = &self.drive.world.ships[0];
        let roll = oag_race::roll::display_rotation(
            Vec3::NEG_Z,
            ship.physics.roll_phase,
            ship.physics.steer_lean,
        );
        Mat4::from_rotation_translation(
            ship.physics.body.orientation * roll,
            ship.physics.body.position,
        ) * Mat4::from_rotation_y(MODEL_YAW)
            * Mat4::from_scale(Vec3::splat(MODEL_SCALE))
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

//! A Single Race of eight round a Pulse circuit: the desktop's own `oag_raceplay` race,
//! headless, drawn from the console packs. Buttons as in the time trial (`drive.rs`).
//!
//! From its RomFS (`n3ds-check`'s `field`, `n3ds-packer`): `disc/` (what the race reads of
//! the user's disc), `circuit.pack`, `ship-<team>.pack`, `handling.xml` (the camera) and
//! `field.bin`, a race flown on the desktop: it is flown again here first, which compares
//! the two tick by tick and times every part of the tick. With a `serial` file the GPU
//! draws after the CPU, as citro3d does it, instead of beside it. Figures go to
//! `sdmc:/oag-n3ds/race.txt`, and nothing else is written.

use ctru::prelude::*;
use n3ds_drive::field::Field;
use n3ds_drive::replay::Pad;
use n3ds_drive::{Button, Input, TICK_SECONDS};
use oag_console_pack as pack;
use oag_core::math::{Mat4, Vec3};
use oag_race::chase_rig::ChaseParams;
use oag_tables::handling;

#[allow(dead_code)] // the flight path is the circuit program's
mod camera;
#[allow(dead_code)] // reading the picture back is the time trial's sweep
mod gpu;
#[allow(dead_code)] // the figures `sim` prints and this program does not
mod machine;
mod scene;
mod shadow;
mod view;
// The chase camera the desktop draws with, the file itself.
#[path = "../../../../crates/render/src/camera/backward.rs"]
#[allow(dead_code)]
mod backward;
#[path = "../../../../crates/render/src/camera/chase.rs"]
#[allow(dead_code)]
mod chase;
#[path = "../../../../crates/render/src/camera/internal.rs"]
#[allow(dead_code)]
mod internal;

use camera::Tune;
use scene::Scene;

const REPORT: &str = "sdmc:/oag-n3ds/race.txt";
const SKY: u32 = 0x3048_70ff;
/// The most ticks a late frame catches up with.
const MOST_TICKS: u32 = 2;
/// Around a craft, for the view test.
const CRAFT_RADIUS: f32 = 8.0;
/// Frames the figures stay up before the race starts by itself.
const FIGURES_FRAMES: u32 = 1200;

struct World {
    circuit: Scene,
    points: Vec<pack::PathPoint>,
    /// One per team, and each grid slot's among them.
    hulls: Vec<Scene>,
    slots: Vec<usize>,
    shadows: shadow::Shadows,
}

struct Seen {
    circuit: Vec<usize>,
    craft: Vec<usize>,
}

struct Session {
    field: Field,
    params: ChaseParams,
    rear: handling::Camera,
    rig: oag_title::look_back::LookBackRig,
    camera: chase::Chase,
    buttons: Input,
    look_back: bool,
    /// Milliseconds the load and the speed plans took.
    took: (f64, f64),
}

impl Session {
    fn new(camera: &[u8]) -> Result<Self, String> {
        let stats = handling::from_blob(camera).map_err(|e| format!("handling.xml: {e}"))?;
        let title = oag_pulse::TITLE;
        // Relative (`main` stands in the RomFS): a colon reads as `image:entry` to the loader.
        let loading = now();
        let mut field = Field::load("disc")?;
        let loaded = ms((now() - loading) as f64);
        println!("loaded in {loaded:.0} ms; the opponents learn the track...");
        let learning = now();
        field.learn();
        let learned = ms((now() - learning) as f64);
        let params = view::params_of(stats.external_camera_close);
        let slot = field.race.core.player_slot();
        let ship = &field.race.core.sim.world.ships[slot].physics;
        let camera = chase::Chase::snapped(view::target_of(ship), &params);
        Ok(Self {
            took: (loaded, learned),
            field,
            params,
            rear: stats.backward_camera,
            rig: title.race.look_back_rig,
            camera,
            buttons: Input::default(),
            look_back: false,
        })
    }

    fn tick(&mut self, pad: Pad) {
        let snapshot = pad.snapshot(&mut self.buttons);
        let slot = self.field.race.core.player_slot();
        self.look_back = snapshot.buttons.is_held(Button::Triangle)
            && !self.field.race.core.sim.world.race[slot].finished;
        let before = self.field.race.core.sim.world.ships[slot]
            .physics
            .body
            .position;
        self.field.tick(snapshot);
        let ship = &self.field.race.core.sim.world.ships[slot].physics;
        let target = view::target_of(ship);
        // Farther than a craft flies in a tick: it was put back on the track.
        if ship.body.position.distance_squared(before) > 100.0 {
            self.camera = chase::Chase::snapped(target, &self.params);
        } else {
            self.camera.advance(target, &self.params, TICK_SECONDS);
        }
    }

    fn view(&self) -> (Mat4, f32, Vec3) {
        let slot = self.field.race.core.player_slot();
        view::of(
            &self.field.race.core.sim.world.ships[slot].physics,
            &self.camera,
            &self.params,
            self.rear,
            self.rig,
            self.look_back,
        )
    }
}

impl World {
    fn visible(&self, session: &Session, tune: Tune) -> Seen {
        // A tuned eye may stand further out than the shipped one.
        let wider = (tune.offset() - Tune::SHIPPED.offset()).max(0.0);
        let (view, fov, eye_at) = session.view();
        let world = &session.field.race.core.sim.world;
        let slot = session.field.race.core.player_slot();
        let visible_from = |p: Vec3| {
            self.points
                .iter()
                .min_by(|a, b| {
                    let d = |q: &pack::PathPoint| Vec3::from_array(q.position).distance_squared(p);
                    d(a).total_cmp(&d(b))
                })
                .map_or(u64::MAX, |point| point.visible)
        };
        let in_sight = visible_from(eye_at) | visible_from(world.ships[slot].physics.body.position);
        let circuit = (0..self.circuit.draws.len())
            .filter(|&i| {
                let draw = &self.circuit.draws[i];
                draw.sections & in_sight != 0
                    && camera::sees_at(&view, draw.centre, draw.radius + wider, fov)
            })
            .collect();
        let craft = (0..usize::from(world.ship_count))
            .filter(|&i| !(i == slot && session.look_back))
            .filter(|&i| {
                let at = world.ships[i].physics.body.position.to_array();
                camera::sees_at(&view, at, CRAFT_RADIUS + wider, fov)
            })
            .collect();
        Seen { circuit, craft }
    }

    /// Draw calls and triangles of one eye's picture.
    fn weigh(&self, seen: &Seen) -> (usize, usize) {
        let circuit = seen.circuit.iter().map(|&i| &self.circuit.draws[i]);
        let craft = seen
            .craft
            .iter()
            .flat_map(|&slot| &self.hulls[self.slots[slot]].draws);
        circuit
            .chain(craft)
            .fold((0, 0), |(calls, triangles), draw| {
                (calls + 1, triangles + draw.indices as usize / 3)
            })
    }

    /// Casts the shadows of the craft in sight; once a frame, before [`Self::draw`].
    fn cast_shadows(&mut self, session: &Session, seen: &Seen, shadowed: bool) {
        let world = &session.field.race.core.sim.world;
        let craft = if shadowed { &seen.craft[..] } else { &[] };
        self.shadows.cast(&session.field, craft, |slot| {
            view::model(&world.ships[slot].physics)
        });
    }

    fn draw(
        &mut self,
        screen: &mut gpu::Gpu,
        session: &Session,
        seen: &Seen,
        slider: f32,
        tune: Tune,
    ) {
        let (view, fov, _) = session.view();
        let world = &session.field.race.core.sim.world;
        let eyes: &[(usize, f32)] = if slider > 0.0 {
            &[(0, 1.0), (1, -1.0)]
        } else {
            &[(0, 0.0)]
        };
        let (solid, blended): (Vec<usize>, Vec<usize>) = seen
            .circuit
            .iter()
            .partition(|&&i| self.circuit.draws[i].writes_depth);
        for &(eye, side) in eyes {
            let rows = |m| camera::eye_rows_tuned(m, side, slider, fov, tune);
            screen.eye(eye, SKY, rows(view));
            self.circuit.draw(screen, &solid);
            self.shadows.draw(screen);
            self.circuit.draw(screen, &blended);
            for &slot in &seen.craft {
                let model = view * view::model(&world.ships[slot].physics);
                screen.matrix(rows(model));
                let hull = &mut self.hulls[self.slots[slot]];
                let all: Vec<usize> = (0..hull.draws.len()).collect();
                hull.draw(screen, &all);
            }
        }
    }
}

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

fn short_now() -> u32 {
    now() as u32
}

fn ms(counts: f64) -> f64 {
    counts * 1e3 / f64::from(ctru_sys::SYSCLOCK_ARM11)
}

/// Mean, 95th percentile and worst of `counts`, in ms.
fn spread(counts: &mut [u32]) -> [f64; 3] {
    counts.sort_unstable();
    let total: f64 = counts.iter().map(|&c| f64::from(c)).sum();
    let at = |i: usize| counts.get(i).map_or(0.0, |&c| ms(f64::from(c)));
    [
        ms(total / counts.len().max(1) as f64),
        at(counts.len() * 95 / 100),
        at(counts.len().saturating_sub(1)),
    ]
}

/// Flies the desktop's race: whether this machine got the same, and what a tick costs.
fn check(apt: &Apt, camera: &[u8], recording: &[u8]) -> Result<Vec<String>, String> {
    let body = recording
        .strip_prefix(b"OAGFIELD")
        .ok_or("field.bin does not read")?;
    let mut session = Session::new(camera)?;
    println!("flying the desktop's race...");
    let mut parts: [Vec<u32>; 4] = Default::default();
    let mut totals = Vec::new();
    let mut differs = None;
    machine::clear_fp_flags();
    let _ = oag_physics::tick_span::take();
    for (tick, record) in body.chunks_exact(16).enumerate() {
        let word =
            |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap_or_default());
        let pad = Pad {
            held: word(0),
            x: i16::from_le_bytes([record[4], record[5]]),
            y: i16::from_le_bytes([record[6], record[7]]),
        };
        let want = u64::from_le_bytes(record[8..16].try_into().unwrap_or_default());
        let before = now();
        session.tick(pad);
        let took = (now() - before) as u32;
        let split = oag_physics::tick_span::take();
        totals.push(took);
        let [_, physics, ai, collision] = split;
        let rest = took.saturating_sub(physics + ai + collision);
        for (part, value) in parts.iter_mut().zip([physics, ai, collision, rest]) {
            part.push(value);
        }
        if differs.is_none() && session.field.hash() != want {
            differs = Some(tick);
        }
        if tick % 300 == 299 {
            println!("  tick {}", tick + 1);
            if !apt.main_loop() {
                return Err("closed".to_owned());
            }
        }
    }
    let ticks = body.len() / 16;
    let mut lines = vec![match differs {
        None => format!("SAME AS DESKTOP: 8 craft, {ticks} ticks"),
        Some(tick) => format!("DIFFERS from the desktop at tick {tick}"),
    }];
    lines.push(format!(
        "load {:.0} ms, speed plans {:.0} ms",
        session.took.0, session.took.1
    ));
    lines.push("a tick, ms   mean    95%  worst".to_owned());
    let row = |name: &str, counts: &mut [u32]| {
        let [mean, p95, worst] = spread(counts);
        format!("{name:<11}{mean:6.2} {p95:6.2} {worst:6.2}")
    };
    for (name, part) in ["physics", "AI", "collision", "rest"]
        .iter()
        .zip(&mut parts)
    {
        lines.push(row(name, part));
    }
    lines.push(row("whole", &mut totals));
    lines.push(format!("FPSCR {:08x}", machine::fpscr()));
    Ok(lines)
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
///
/// Only the lines that changed since `shown` are printed: a whole screen of text costs
/// enough to make a frame late.
fn hud(
    session: &Session,
    frame: &str,
    weight: (usize, usize),
    tuned: Option<(Tune, f32)>,
    shown: &mut Vec<String>,
) {
    let slot = session.field.race.core.player_slot();
    let world = &session.field.race.core.sim.world;
    let ship = &world.ships[slot];
    let race = &world.race[slot];
    let tick = world.tick;
    let speed = ship.physics.body.linear_velocity.length() * oag_core::math::SPEED_TO_KMH;
    let shield = ship.physics.shield / ship.handling.dimensions.shield.max(1.0) * 100.0;
    let counting = oag_race::COUNTDOWN_TICKS.saturating_sub(tick);
    let status = if counting > 0 {
        format!("START IN {}", counting.div_ceil(60))
    } else if race.finished {
        "FINISHED".to_owned()
    } else {
        String::new()
    };
    let laps = race
        .laps_target
        .map_or_else(String::new, |n| format!("/{n}"));
    let best = race
        .best_lap_ticks
        .map_or_else(|| "-".to_owned(), |t| clock(u64::from(t)));
    let places = session.field.race.core.places();
    let mut lines = vec![
        status,
        format!("  POSITION {}/{}", places[slot], world.ship_count),
        format!("  SPEED    {speed:4.0} km/h"),
        format!("  LAP      {}{laps}", race.lap.max(1)),
        format!("  TIME     {}", clock(race.lap_ticks(tick))),
        format!("  BEST     {best}"),
        format!("  SHIELD   {shield:3.0} %"),
        String::new(),
    ];
    // The field in order, by team.
    for place in 1..=world.ship_count {
        let craft = (0..usize::from(world.ship_count)).find(|&i| places[i] == place);
        if let Some(craft) = craft {
            let team = session.field.teams.get(craft).map_or("?", String::as_str);
            let you = if craft == slot { "  < you" } else { "" };
            lines.push(format!("  {place} {team}{you}"));
        }
    }
    lines.push(String::new());
    lines.push(frame.to_owned());
    lines.push(format!("draws {} triangles {}", weight.0, weight.1));
    if let Some((tune, fov)) = tuned {
        lines.push(String::new());
        lines.push(format!("3D TEST  eye strength {:.2}", tune.strength));
        lines.push(format!(
            "screen plane {:.1} units (x{:.2})",
            tune.zero_plane(fov),
            tune.distance
        ));
        lines.push("d-pad: left/right eyes, up/down plane".to_owned());
        lines.push("ZL: shadows on/off".to_owned());
    }
    lines.resize(25, String::new());
    lines.push("B go  A absorb  Y fire  X look back".to_owned());
    lines.push("L/R brake  SELECT new  START quit".to_owned());
    shown.resize(lines.len(), "\0".to_owned());
    for (at, (line, old)) in lines.into_iter().zip(shown).enumerate() {
        if line != *old {
            print!("\x1b[{};1H{line:<39.39}", at + 1);
            *old = line;
        }
    }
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

fn flush_and_wait() {
    // SAFETY: the screens are open. The console's text is in cached memory.
    unsafe {
        ctru_sys::gfxFlushBuffers();
        ctru_sys::gspWaitForEvent(ctru_sys::GSPGPU_EVENT_VBlank0, true);
    }
}

fn run(apt: &Apt, hid: &mut Hid) -> Result<(), String> {
    let read =
        |name: &str| std::fs::read(format!("romfs:/{name}")).map_err(|e| format!("{name}: {e}"));
    println!("loading...");
    let camera = read("handling.xml")?;
    let mut report = match read("field.bin") {
        Ok(recording) => check(apt, &camera, &recording)?,
        Err(_) => Vec::new(),
    };
    let mut session = Session::new(&camera)?;
    let Some(mut screen) = gpu::Gpu::new(0x20_0000) else {
        return Err("citro3d did not start".to_owned());
    };
    let mut world = {
        let bytes = read("circuit.pack")?;
        let circuit = pack::read(&bytes).map_err(|e| e.to_string())?;
        let mut teams: Vec<&str> = Vec::new();
        let mut hulls = Vec::new();
        let mut slots = Vec::new();
        for team in &session.field.teams {
            let at = match teams.iter().position(|t| t == team) {
                Some(at) => at,
                None => {
                    let bytes = read(&format!("ship-{}.pack", team.to_lowercase()))?;
                    let ship = pack::read(&bytes).map_err(|e| e.to_string())?;
                    hulls.push(Scene::load(&ship)?);
                    teams.push(team);
                    teams.len() - 1
                }
            };
            slots.push(at);
        }
        World {
            points: circuit.path.clone(),
            circuit: Scene::load(&circuit)?,
            hulls,
            slots,
            shadows: shadow::Shadows::new().ok_or("out of memory for shadows")?,
        }
    };
    report.extend(machine::memory());
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    println!("\x1b[2J\x1b[H{}", report.join("\n"));
    println!("\nA starts the race; it also starts itself.");
    for _ in 0..FIGURES_FRAMES {
        hid.scan_input();
        if !apt.main_loop() || hid.keys_down().contains(KeyPad::START) {
            return Ok(());
        }
        if hid.keys_down().contains(KeyPad::A) {
            break;
        }
        flush_and_wait();
    }
    println!("\x1b[2J");

    if std::fs::metadata("romfs:/serial").is_err() && !screen.overlapped() {
        return Err("no memory for a second command buffer".to_owned());
    }
    let mut last = now();
    let mut owed = 0.0_f64;
    let tick_seconds = f64::from(TICK_SECONDS);
    let (mut frames, mut late, mut cpu_sum, mut gpu_sum, mut sim_sum) = (0_u32, 0, 0.0, 0.0, 0.0);
    let mut since = now();
    let mut line = String::new();
    let mut shown = Vec::new();
    // A test build: the d-pad changes the eye law, not the steering.
    let tuning = std::fs::metadata("romfs:/tune").is_ok();
    let mut tune = Tune::SHIPPED;
    let d_pad = KeyPad::DPAD_UP | KeyPad::DPAD_DOWN | KeyPad::DPAD_LEFT | KeyPad::DPAD_RIGHT;
    let mut cast_sum = 0.0;
    let mut shadowed = true;
    let ticks_a_second = f64::from(ctru_sys::SYSCLOCK_ARM11);
    while apt.main_loop() {
        // SAFETY: reads the slider's position, 0 to 1.
        let slider = unsafe { ctru_sys::osGet3DSliderState() };

        // Fixed ticks: a late frame runs two, never a longer one (`drive.rs`).
        let at = now();
        hid.scan_input();
        let down = hid.keys_down();
        if down.contains(KeyPad::START) {
            break;
        }
        let mut passed = (at - last) as f64 / ticks_a_second;
        last = at;
        if down.contains(KeyPad::SELECT) {
            println!("\x1b[2J\x1b[Hloading...");
            session = Session::new(&camera)?;
            println!("\x1b[2J");
            shown.clear();
            (last, owed, passed) = (now(), 0.0, tick_seconds);
        }
        if tuning {
            shadowed ^= down.contains(KeyPad::ZL);
            let step = f32::from(down.contains(KeyPad::DPAD_RIGHT))
                - f32::from(down.contains(KeyPad::DPAD_LEFT));
            tune.strength = (tune.strength + 0.1 * step).clamp(0.0, 2.0);
            if down.contains(KeyPad::DPAD_UP) {
                tune.distance = (tune.distance * 1.25).min(8.0);
            }
            if down.contains(KeyPad::DPAD_DOWN) {
                tune.distance = (tune.distance / 1.25).max(0.5);
            }
        }
        let (x, y) = hid.circlepad_position();
        let pad = Pad {
            held: held(if tuning {
                hid.keys_held().difference(d_pad)
            } else {
                hid.keys_held()
            }),
            x,
            y,
        };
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
        sim_sum += ms((now() - before) as f64);

        let seen = world.visible(&session, tune);
        let before = now();
        world.cast_shadows(&session, &seen, shadowed);
        cast_sum += ms((now() - before) as f64);
        if frames > 0 && frames % 60 == 0 {
            let each = ms((now() - since) as f64) / 60.0;
            since = now();
            line = format!(
                "{each:.1}ms CPU {:.1} GPU {:.1} sim {:.1} shad {:.1} late {late}",
                cpu_sum / 60.0,
                gpu_sum / 60.0,
                sim_sum / 60.0,
                cast_sum / 60.0
            );
            let (calls, triangles) = world.weigh(&seen);
            report.push(format!(
                "frame {frames} draws {calls} triangles {triangles}: {line}"
            ));
            (cpu_sum, gpu_sum, sim_sum, cast_sum, late) = (0.0, 0.0, 0.0, 0.0, 0);
            if frames % 600 == 0 {
                std::fs::write(REPORT, report.join("\n") + "\n").ok();
            }
        }
        if frames % 12 == 3 {
            let tuned = tuning.then(|| (tune, session.view().1));
            hud(&session, &line, world.weigh(&seen), tuned, &mut shown);
            // SAFETY: the screens are open. The console's text is in cached memory.
            unsafe { ctru_sys::gfxFlushBuffers() };
        }

        screen.begin_frame(true);
        world.draw(&mut screen, &session, &seen, slider, tune);
        let (processing, drawing, _) = screen.end_frame(true);
        cpu_sum += f64::from(processing);
        gpu_sum += f64::from(drawing);
        frames += 1;
    }
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    Ok(())
}

/// `dirs` asks for a home directory when `HOME` is unset, and newlib has neither call.
/// No user and no home: every directory the engine would look in is then none.
#[unsafe(no_mangle)]
extern "C" fn getuid() -> libc::uid_t {
    0
}

/// See [`getuid`].
#[unsafe(no_mangle)]
unsafe extern "C" fn getpwuid_r(
    _uid: libc::uid_t,
    _record: *mut libc::passwd,
    _buffer: *mut libc::c_char,
    _length: libc::size_t,
    result: *mut *mut libc::passwd,
) -> libc::c_int {
    // SAFETY: the caller's out-pointer.
    unsafe { *result = core::ptr::null_mut() };
    libc::ENOENT
}

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.bottom_screen.borrow_mut());
    machine::set_fast(true);
    oag_physics::tick_span::install(short_now);
    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    // SAFETY: mounts the `.3dsx`'s own file system; the name is static.
    unsafe {
        let _ = ctru_sys::romfsMountSelf(c"romfs".as_ptr());
    };
    std::env::set_current_dir("romfs:/").ok();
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

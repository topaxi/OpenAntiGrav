//! One craft in Time Trial on one Pulse circuit, on the PSP: the engine's physics and race
//! rules at 60 Hz, the desktop's chase camera, the GE drawing a pack.
//!
//! Beside `EBOOT.PBP`, all from the player's own disc: `circuit.pack`, `ship.pack`
//! (`n3ds-packer --psp`), `track.vex`, `handling.xml`, `global.xml`, `replay.bin`
//! (`n3ds-check`). At start it flies the PC's recording and says whether this machine got
//! the same, runs the physics rows and the `sqrt.s` sweep, and writes `result.txt`.

#![no_main]
#![feature(asm_experimental_arch)]

extern crate alloc;

use alloc::{format, string::String, vec::Vec};

use glam::Mat4;
use oag_console_pack as pack;
use psp::sys::{self, CtrlButtons, CtrlMode, SceCtrlData};

use crate::replay::{Pad, State};

#[path = "../../../n3ds/app/src/camera.rs"]
#[allow(dead_code)] // the eye law and the 3DS's screen
mod camera;
#[path = "../../circuit/src/compact.rs"]
#[allow(dead_code)]
mod compact;
#[path = "../../circuit/src/gu.rs"]
#[allow(dead_code)]
mod gu;
mod hud;
#[path = "../../circuit/src/math.rs"]
#[allow(dead_code, unused_imports)]
mod math;
#[path = "../../circuit/src/pack_file.rs"]
mod pack_file;
#[path = "../../physics/src/rows.rs"]
#[allow(dead_code)]
mod rows;
mod scene;
mod title;

// The desktop's chase camera, its rear view and the constant that takes from the cockpit.
#[path = "../../../../crates/render/src/camera/chase.rs"]
#[allow(dead_code)]
mod chase;
#[path = "../../../../crates/render/src/camera/backward.rs"]
#[allow(dead_code)]
mod backward;
#[path = "../../../../crates/render/src/camera/internal.rs"]
#[allow(dead_code)]
mod internal;
#[allow(dead_code)]
mod view {
    include!(concat!(env!("OUT_DIR"), "/view.rs"));
}

// The 3DS's race tick (`build.rs`).
include!(concat!(env!("OUT_DIR"), "/drive.rs"));

use math::F32Ext as _;

psp::module!("oag_pulse", 1, 3);

const NAME: &str = "OpenAntiGrav test 3: drive";
/// The near plane further out than the 3DS's, for a 16-bit depth buffer.
const NEAR: f32 = 4.0;
const FAR: f32 = 4000.0;
const ASPECT: f32 = gu::WIDTH as f32 / gu::HEIGHT as f32;
const SKY: u32 = 0xff70_4830;
/// The most ticks a late frame catches up with.
const MOST_TICKS: u32 = 2;
const WHITE: u16 = 0xffff;
const YELLOW: u16 = 0x07ff;

/// Lines on the screen and, at every [`Report::save`], in `result.txt`.
struct Report(Vec<String>);

impl Report {
    fn say(&mut self, line: String) {
        psp::dprintln!("{}", line);
        self.0.push(line);
    }

    fn save(&self) {
        let mut text = String::new();
        for line in &self.0 {
            text.push_str(line);
            text.push('\n');
        }
        // SAFETY: the path ends in a nul and the handle is closed.
        unsafe {
            let file = sys::sceIoOpen(
                c"result.txt".as_ptr().cast(),
                sys::IoOpenFlags::WR_ONLY | sys::IoOpenFlags::CREAT | sys::IoOpenFlags::TRUNC,
                0o777,
            );
            if file.0 >= 0 {
                sys::sceIoWrite(file, text.as_ptr().cast(), text.len());
                sys::sceIoClose(file);
            }
        }
    }

    fn stop(&mut self, why: &str) -> ! {
        self.say(why.into());
        self.say("HOME quits.".into());
        self.save();
        loop {
            vblank();
        }
    }
}

fn vblank() {
    // SAFETY: waits for the screen's blank.
    unsafe { sys::sceDisplayWaitVblankStart() };
}

fn now() -> u32 {
    // SAFETY: reads the system timer.
    unsafe { sys::sceKernelGetSystemTimeLow() }
}

fn nanos() -> u64 {
    u64::from(now()) * 1000
}

fn set_clock(mhz: i32) -> i32 {
    // SAFETY: the two settings the firmware offers games: 222 and 333 MHz.
    unsafe {
        sys::scePowerSetClockFrequency(mhz, mhz, mhz / 2);
        sys::scePowerGetCpuClockFrequency()
    }
}

fn free() -> (usize, usize) {
    // SAFETY: the two calls read the user partition's free memory.
    unsafe {
        (
            sys::sceKernelMaxFreeMemSize(),
            sys::sceKernelTotalFreeMemSize(),
        )
    }
}

/// Turns the float unit's exceptions off: with one on, a 0/0 stops the program on the
/// console and not in PPSSPP.
fn mask_float_traps() {
    // SAFETY: reads and writes this thread's floating point control register only.
    unsafe {
        core::arch::asm!(
            ".set push",
            ".set noat",
            "cfc1 {value}, $31",
            "nop",
            "and {value}, {value}, {keep}",
            "ctc1 {value}, $31",
            "nop",
            ".set pop",
            value = out(reg) _,
            keep = in(reg) !0x0000_0f80_u32,
        );
    }
}

fn pad() -> SceCtrlData {
    let mut data = SceCtrlData::default();
    // SAFETY: one record is asked for and one is given.
    unsafe { sys::sceCtrlPeekBufferPositive(&mut data, 1) };
    data
}

/// The PSP's buttons are the original's own; the stick on the 3DS pad's scale.
fn recorded(data: &SceCtrlData) -> Pad {
    let held = [
        (CtrlButtons::CROSS, Button::Cross),
        (CtrlButtons::CIRCLE, Button::Circle),
        (CtrlButtons::SQUARE, Button::Square),
        (CtrlButtons::TRIANGLE, Button::Triangle),
        (CtrlButtons::LTRIGGER, Button::L),
        (CtrlButtons::RTRIGGER, Button::R),
        (CtrlButtons::UP, Button::Up),
        (CtrlButtons::DOWN, Button::Down),
        (CtrlButtons::LEFT, Button::Left),
        (CtrlButtons::RIGHT, Button::Right),
    ]
    .iter()
    .filter(|(on, _)| data.buttons.contains(*on))
    .fold(0, |mask, (_, button)| mask | button.bit());
    let axis = |raw: u8| {
        let from_centre = (i32::from(raw) - 128) as f32 / 127.0;
        (from_centre.clamp(-1.0, 1.0) * replay::PAD_TRAVEL) as i16
    };
    Pad {
        held,
        x: axis(data.lx),
        y: -axis(data.ly),
    }
}

struct Files3 {
    track: pack_file::PackFile,
    handling: pack_file::PackFile,
    global: pack_file::PackFile,
}

impl Files3 {
    fn drive(&self) -> Result<Drive, String> {
        Drive::load(&Files {
            track: self.track.bytes(),
            handling: self.handling.bytes(),
            global: self.global.bytes(),
        })
    }
}

/// The craft, the camera behind it and the buttons' edges.
struct Session {
    drive: Drive,
    params: oag_race::chase_rig::ChaseParams,
    camera: chase::Chase,
    buttons: Input,
    /// Looking back is the view's own: the simulation never reads it.
    look_back: bool,
}

impl Session {
    fn new(drive: Drive) -> Self {
        let params = view::params_of(drive.camera);
        let camera = chase::Chase::snapped(view::target_of(&drive.world.ships[0].physics), &params);
        Self {
            drive,
            params,
            camera,
            buttons: Input::default(),
            look_back: false,
        }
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
}

/// A figure every tenth, so that a long load is not taken for a hang.
fn progress(done: usize, of: usize) {
    let tenth = (of / 10).max(1);
    if done % tenth == 0 && done / tenth < 10 {
        psp::dprint!("{}0% ", done / tenth);
    }
}

fn read(report: &mut Report, path: &core::ffi::CStr) -> pack_file::PackFile {
    match pack_file::PackFile::read(path) {
        Some(file) => file,
        None => report.stop(&format!("missing beside EBOOT.PBP: {path:?}")),
    }
}

/// Flies the PC's recording and says whether this machine got the same.
fn replayed(files: &Files3, recording: &[u8]) -> String {
    let Some(ticks) = replay::read(recording) else {
        return "replay.bin does not read".into();
    };
    let mut drive = match files.drive() {
        Ok(drive) => drive,
        Err(error) => return error,
    };
    let mut buttons = Input::default();
    let mut spent = 0_u64;
    for (tick, (pad, want)) in ticks.iter().enumerate() {
        let snapshot = pad.snapshot(&mut buttons);
        let before = now();
        drive.tick(&snapshot);
        spent += u64::from(now().wrapping_sub(before));
        if let Some(field) = State::of(&drive).difference(want) {
            return format!("replay DIFFERS from the PC at tick {tick}: {field}");
        }
    }
    let each = spent / ticks.len().max(1) as u64;
    format!(
        "replay SAME AS PC: {} ticks, {}.{:03} ms a tick",
        ticks.len(),
        each / 1000,
        each % 1000
    )
}

/// The three committed physics rows and the root sweep, on this machine.
fn checks(report: &mut Report) {
    for row in rows::rows() {
        report.say(format!(
            "row {:?} {} {}",
            row.script,
            row.ticks,
            if row.matches() { "MATCH" } else { "DIFFERS" }
        ));
        report.say(format!(" us/tick {}", rows::times(&row, nanos)));
    }
    let (tried, differ) = rows::square_roots(f32::MIN_POSITIVE.to_bits()..f32::INFINITY.to_bits());
    report.say(format!("sqrt.s against the exact root: {differ} of {tried} differ"));
}

/// Minutes, seconds and hundredths of `ticks`.
fn clock(ticks: u64) -> String {
    let hundredths = ticks * 100 / 60;
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

fn figures(buffer: usize, session: &Session, frame_us: u32) {
    let drive = &session.drive;
    let ship = &drive.world.ships[0];
    let race = &drive.world.race[0];
    let tick = drive.world.tick;
    let speed = ship.physics.body.linear_velocity.length() * oag_core::math::SPEED_TO_KMH;
    let shield = ship.physics.shield / ship.handling.dimensions.shield.max(1.0) * 100.0;
    let laps = race
        .laps_target
        .map_or_else(String::new, |n| format!("/{n}"));
    let lap = race.lap.clamp(1, race.laps_target.unwrap_or(u32::MAX));
    hud::text(buffer, 8, 8, WHITE, &format!("LAP {lap}{laps}"));
    hud::text(buffer, 8, 20, WHITE, &clock(race.lap_ticks(tick)));
    if let Some(best) = race.best_lap_ticks {
        hud::text(buffer, 8, 32, WHITE, &format!("BEST {}", clock(u64::from(best))));
    }
    hud::text(buffer, 384, 244, WHITE, &format!("{speed:4.0} km/h"));
    hud::text(buffer, 8, 244, WHITE, &format!("SHIELD {shield:3.0}%"));
    let counting = oag_race::COUNTDOWN_TICKS.saturating_sub(tick);
    if counting > 0 {
        hud::text(buffer, 236, 60, YELLOW, &format!("{}", counting.div_ceil(60)));
    } else if race.finished {
        hud::text(buffer, 208, 60, YELLOW, "FINISHED");
    }
    let (ms, tenth) = (frame_us / 1000, frame_us % 1000 / 100);
    hud::text(buffer, 376, 8, WHITE, &format!("{ms:2}.{tenth} ms"));
    hud::text(buffer, 168, 260, WHITE, NAME);
}

fn psp_main() {
    psp::enable_home_button();
    mask_float_traps();
    set_clock(333);
    // SAFETY: asks for the stick with the buttons.
    unsafe { sys::sceCtrlSetSamplingMode(CtrlMode::Analog) };
    let mut report = Report(Vec::new());
    report.say(NAME.into());
    let start = free();
    report.say(format!("free at start: largest {} total {} B", start.0, start.1));
    let began = now();
    report.say("loading...".into());
    let files = Files3 {
        track: read(&mut report, c"track.vex"),
        handling: read(&mut report, c"handling.xml"),
        global: read(&mut report, c"global.xml"),
    };
    let circuit_file = read(&mut report, c"circuit.pack");
    let ship_file = read(&mut report, c"ship.pack");
    let (circuit_pack, ship_pack) =
        match (pack::read(circuit_file.bytes()), pack::read(ship_file.bytes())) {
            (Ok(circuit), Ok(ship)) => (circuit, ship),
            _ => report.stop("a pack does not read"),
        };
    for pack in [&circuit_pack, &ship_pack] {
        if pack.psp.geometry.len() != pack.draws.len() {
            report.stop("a pack has no PSP section (n3ds-packer --psp)");
        }
    }
    // The level bias each texture carries: its own, a bias of zero, or none.
    let codes = || circuit_pack.psp.textures.iter().map(|t| t.lod_code);
    report.say(format!(
        "mip terms: {} own, {} zero, {} none",
        codes().filter(|c| *c > 0.0).count(),
        codes().filter(|c| *c < 0.0).count(),
        codes().filter(|c| *c == 0.0).count()
    ));
    let points = circuit_pack.path.clone();
    let mut video_at = gu::TEXTURES_AT;
    report.say("converting the circuit...".into());
    let circuit = scene::Scene::load(&circuit_pack, &mut video_at, progress);
    psp::dprintln!("");
    let ship = scene::Scene::load(&ship_pack, &mut video_at, |_, _| {});
    report.say("building the race...".into());
    let drive = match files.drive() {
        Ok(drive) => drive,
        Err(error) => report.stop(&error),
    };
    let loaded = free();
    report.say(format!(
        "loaded in {} ms; free: largest {} total {} B",
        now().wrapping_sub(began) / 1000,
        loaded.0,
        loaded.1
    ));
    report.say("flying the PC's recording...".into());
    let recording = read(&mut report, c"replay.bin");
    report.say(replayed(&files, recording.bytes()));
    report.save();
    checks(&mut report);
    report.say("X go  O brake  L/R airbrake  stick steer".into());
    report.say("TRIANGLE look back  SELECT restart  HOME quit".into());
    report.say("PHOTO NOW if you like, then CROSS races.".into());
    report.save();
    while !pad().buttons.contains(CtrlButtons::CROSS) {
        vblank();
    }

    let mut screen = gu::Gpu::new();
    screen.flush();
    let mut session = Session::new(drive);
    let mut before = pad().buttons;
    let mut owed = 0_u32;
    let mut last = now();
    let mut back = 0;
    let (mut frames, mut total, mut worst, mut laps) = (0_u32, 0_u64, 0_u32, 0);
    loop {
        let data = pad();
        if (data.buttons - before).contains(CtrlButtons::SELECT) {
            match files.drive() {
                Ok(drive) => session = Session::new(drive),
                Err(error) => report.say(error),
            }
            last = now();
        }
        before = data.buttons;
        // Fixed 60 Hz ticks, whatever the frame took.
        let at = now();
        owed = (owed + at.wrapping_sub(last)).min(MOST_TICKS * 16_667);
        last = at;
        while owed >= 16_000 {
            session.tick(recorded(&data));
            owed = owed.saturating_sub(16_667);
        }

        let ship_state = &session.drive.world.ships[0].physics;
        let (view, fov, eye) = view::of(
            ship_state,
            &session.camera,
            &session.params,
            session.drive.rear,
            session.drive.rear_rig,
            session.look_back,
        );
        let tan_y = (fov * 0.5).tan();
        let projection = glam::camera::rh::proj::opengl::perspective(fov, ASPECT, NEAR, FAR);
        let sees_from = |p: oag_core::math::Vec3| {
            points
                .iter()
                .min_by(|a, b| {
                    let d = |q: &pack::PathPoint| {
                        oag_core::math::Vec3::from_array(q.position).distance_squared(p)
                    };
                    d(a).total_cmp(&d(b))
                })
                .map_or(u64::MAX, |point| point.visible)
        };
        let in_sight = sees_from(eye) | sees_from(ship_state.body.position);
        screen.camera(projection.y_axis.y);
        screen.begin_frame(SKY, projection, view);
        circuit.draw(&mut screen, Mat4::IDENTITY, |draw| {
            draw.sections & in_sight != 0
                && camera::sees_in(&view, tan_y * ASPECT, tan_y, draw.centre, draw.radius)
        });
        if !session.look_back {
            ship.draw(&mut screen, view::model(ship_state), |_| true);
        }
        let times = screen.end_frame();
        let took = times.build + times.wait;
        figures(back, &session, took);
        screen.show(true);
        back = gu::BUFFER - back;

        frames += 1;
        total += u64::from(took);
        worst = worst.max(took);
        let race = &session.drive.world.race[0];
        if race.lap != laps {
            if laps > 0 {
                report.0.push(format!(
                    "lap {laps}: {} ticks, draw mean {} worst {} us, {frames} frames, respawns {}",
                    race.lap_splits.get(laps as usize - 1).copied().flatten().unwrap_or(0),
                    total / u64::from(frames.max(1)),
                    worst,
                    session.drive.respawns
                ));
                report.save();
            }
            laps = race.lap;
            (frames, total, worst) = (0, 0, 0);
        }
    }
}

//! A Single Race of eight on a Pulse circuit, on the PSP: the desktop's own race
//! (`oag_raceplay`, loaded and ticked as the 3DS port does it), the GE drawing packs.
//!
//! Beside `EBOOT.PBP`, all from the player's own disc: `disc/` (the race's byte ranges),
//! `field.bin` (`n3ds-check --bin field`), `circuit.pack`, `ship-<team>.pack` and
//! `weapon-<name>.pack` (`n3ds-packer --psp`, `--weapon` for the last). It flies the PC's recording and says whether
//! this machine got the same, then races: by itself unless CROSS takes the wheel. Figures
//! go to `result.txt` once, at the end.

#![no_main]
#![feature(asm_experimental_arch, restricted_std)]

extern crate alloc;

use std::format;
use std::string::String;
use std::vec::Vec;

use glam::Mat4;
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::screens::{self, Overlay};
use n3ds_drive::words;
use n3ds_drive::{Button, Input, TICK_SECONDS};
use oag_console_pack as pack;
use oag_mesh::craft_shadow::HullShape;
use oag_raceplay::SlotWorn;
use oag_raceplay::craft_edges::CraftModel;
use oag_raceplay::craft_glow::Overlay as Glow;
use oag_raceplay::craft_light;
use oag_raceplay::flow::{Flow, Step};
use oag_raceplay::front::options::Options;
use oag_raceplay::race_camera::Picture as Picture3d;
use oag_raceplay::weapon_fx::placed::Camera;
use oag_ui::frontend::Draw;
use power::Power;
use psp::sys::{self, CtrlButtons, CtrlMode, SceCtrlData};
use report::Report;
use settings::Settings;

// First, so that its macros reach the modules below.
#[macro_use]
mod screen;
mod bands;
#[path = "../../../n3ds/app/src/camera.rs"]
#[allow(dead_code)] // the eye law and the 3DS's screen
mod camera;
mod cards;
mod cockpit_static;
#[path = "../../circuit/src/compact.rs"]
#[allow(dead_code)]
mod compact;
mod countdown;
mod disc;
mod effects;
mod film;
mod flame;
mod front;
mod gantry;
#[path = "../../circuit/src/gu.rs"]
#[allow(dead_code)]
mod gu;
mod hud;
mod iso;
mod launcher;
mod lighting;
#[path = "../../circuit/src/math.rs"]
#[allow(dead_code, unused_imports)]
mod math;
#[path = "../../../n3ds/app/src/moving.rs"]
mod moving;
mod music;
mod musicprobe;
mod pace;
#[path = "../../circuit/src/pack_file.rs"]
mod pack_file;
mod pads;
mod pages;
mod painter;
mod panel;
mod parts;
mod pause;
mod platform;
mod play;
mod power;
mod records;
#[cfg(feature = "test-words")]
mod remote;
/// A player's build has no link to a PC: it is never started over USB and nothing adds
/// buttons.
#[cfg(not(feature = "test-words"))]
mod remote {
    pub fn over_usb() -> bool {
        false
    }
    pub fn start() {}
    pub fn add_to(_: &mut psp::sys::SceCtrlData) {}
}
mod report;
#[path = "../../physics/src/rows.rs"]
#[allow(dead_code)]
mod rows;
mod saver;
mod scene;
mod script;
mod settings;
mod sound;
mod texels;
mod video;
mod weapons;

psp::module!("oag_race", 1, 3);

/// What the PSP serves of the shared menu.
const MENU_SUPPORT: &str = include_str!("../menu-support.txt");
const NAME: &str = "OpenAntiGrav test 27";
/// The original's near plane (`docs/ghidra/functions/psp-pulse-usa/section-view-cull.md`): a farther
/// one cuts the exhaust's ribbon and the walls beside the camera.
const NEAR: f32 = oag_fx::psys::guard::NEAR_PLANE;
const ASPECT: f32 = gu::WIDTH as f32 / gu::HEIGHT as f32;
const SKY: u32 = 0xff70_4830;
const WHITE: u32 = 0xffff_ffff;
const YELLOW: u32 = 0xff00_ffff;
fn vblank() {
    // SAFETY: waits for the screen's blank.
    unsafe { sys::sceDisplayWaitVblankStart() };
}

fn now() -> u32 {
    // SAFETY: reads the system timer.
    unsafe { sys::sceKernelGetSystemTimeLow() }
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
    remote::add_to(&mut data);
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
        (from_centre.clamp(-1.0, 1.0) * n3ds_drive::replay::PAD_TRAVEL) as i16
    };
    Pad {
        held,
        x: axis(data.lx),
        y: -axis(data.ly),
        brake: false,
    }
}

/// A figure every tenth, so that a long load is not taken for a hang.
fn progress(done: usize, of: usize) {
    let tenth = (of / 10).max(1);
    if done % tenth == 0 && done / tenth < 10 {
        screen_print!("{}0% ", done / tenth);
    }
}

fn read(report: &mut Report, path: &core::ffi::CStr) -> pack_file::PackFile {
    match pack_file::PackFile::read(path) {
        Some(file) => file,
        None => report.stop(&format!("missing beside EBOOT.PBP: {path:?}")),
    }
}

const PHYSICS: usize = 0;
const AI: usize = 1;
const COLLISION: usize = 2;
const REST: usize = 3;
/// Around a nozzle, for the exhaust: wider than a ribbon is long.
const TRAIL_RADIUS: f32 = 40.0;

/// A picture's camera and the tangent of half its field of view.
struct Lens {
    picture: Picture3d,
    tan_y: f32,
}

impl Lens {
    #[inline(never)]
    fn of(session: &Session) -> Self {
        let picture = session.picture();
        let tan_y = (picture.fov * 0.5).tan();
        Self { picture, tan_y }
    }
}
/// Frames the start table stays up before the race flies itself.
const WAIT_FRAMES: u32 = 900;
/// The race is written out this long after the person's craft finished, or after `MOST_SECONDS`.
const AFTER_FINISH_TICKS: u32 = 600;
const MOST_SECONDS: usize = 600;
/// Where the race's state is written down: the same whatever the pictures did, unless a
/// person drives.
const HASHED_TICK: u64 = 1800;

/// The figures of one second of racing, kept in memory until the end. Microseconds.
#[derive(Clone, Copy, Default)]
struct Second {
    craft: u32,
    draws: u32,
    vertices: u32,
    /// Start to start, as the 3DS's `frame`: mean, 95%, worst.
    frame: [u32; 3],
    /// The ticks, the list's build and the wait for the GE: mean and worst.
    work: [u32; 2],
    build: u32,
    wait: u32,
    /// Frames that missed the screen's blank.
    late: u32,
    /// The lap when the second closed.
    lap: u32,
    /// A tick, mean: physics, AI, collision, rest.
    tick: [u32; 4],
    /// The particles: a tick's advance, a picture's build and submit, the most alive and the
    /// most quads in a picture.
    fx: [f32; 5],
}

impl Second {
    #[inline(never)]
    fn line(&self, at: usize) -> String {
        let ms = |us: u32| f64::from(us) / 1000.0;
        format!(
            "{at:4} {:2} {:4} {:6} {:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {:4} {:5.2} {:5.2} {:5.2} {:5.2} {:3} {:5.2} {:5.2} {:5.2} {:5.0} {:5.0}",
            self.craft,
            self.draws,
            self.vertices,
            ms(self.frame[0]),
            ms(self.frame[1]),
            ms(self.frame[2]),
            ms(self.work[0]),
            ms(self.work[1]),
            ms(self.build),
            ms(self.wait),
            self.late,
            ms(self.tick[PHYSICS]),
            ms(self.tick[AI]),
            ms(self.tick[COLLISION]),
            ms(self.tick[REST]),
            self.lap,
            self.fx[0],
            self.fx[1],
            self.fx[2],
            self.fx[3],
            self.fx[4],
        )
    }
}

/// The head of the table of [`Second::line`]s.
const TABLE_HEAD: &str = "ms; frame: start to start; work: ticks+build+wait; last four: one tick\n\
sec cr drws  verts frame   95% worst  work worst build  wait late  phys    AI  coll  rest  lap \
 part bild subm  live quads";

/// A frame longer than this missed a blank of a 59.94 Hz screen.
const LATE: u32 = 17_500;

/// What the running second has seen so far.
#[derive(Default)]
struct Running {
    frames: Vec<u32>,
    craft: u32,
    draws: u32,
    vertices: u32,
    work: u32,
    most_work: u32,
    build: u32,
    wait: u32,
    late: u32,
    tick: [u32; 4],
    ticks: u32,
    /// Those of them whose parts were timed.
    timed: u32,
    particles: u32,
    fx_build: u32,
    fx_submit: u32,
    fx_live: u32,
    fx_quads: u32,
}

impl Running {
    fn close(&mut self, lap: u32) -> Second {
        let n = self.frames.len().max(1) as u32;
        let timed = self.timed.max(1);
        self.frames.sort_unstable();
        let second = Second {
            craft: self.craft / n,
            draws: self.draws / n,
            vertices: self.vertices / n,
            frame: [
                self.frames.iter().sum::<u32>() / n,
                self.frames
                    .get(self.frames.len() * 95 / 100)
                    .copied()
                    .unwrap_or(0),
                self.frames.last().copied().unwrap_or(0),
            ],
            work: [self.work / n, self.most_work],
            build: self.build / n,
            wait: self.wait / n,
            late: self.late,
            lap,
            tick: self.tick.map(|t| t / timed),
            fx: [
                (self.particles / timed) as f32 / 1000.0,
                (self.fx_build / n) as f32 / 1000.0,
                (self.fx_submit / n) as f32 / 1000.0,
                self.fx_live as f32,
                self.fx_quads as f32,
            ],
        };
        let mut frames = core::mem::take(&mut self.frames);
        frames.clear();
        *self = Self {
            frames,
            ..Self::default()
        };
        second
    }
}

fn micros() -> u32 {
    now()
}

/// One tick in this many has its parts timed: its hundred and more clock calls would cost
/// every tick two tenths of a millisecond.
const TIMED: u64 = 8;

/// The parts of the ticks since the last call: physics, AI, collision, the rest.
fn split(took: u32) -> [u32; 4] {
    let [_, physics, ai, collision] = oag_physics::tick_span::take();
    let rest = took.saturating_sub(physics + ai + collision);
    [physics, ai, collision, rest]
}

struct Session {
    field: Field,
    buttons: Input,
    slot: usize,
    /// Whether the race hands weapons out, which is when its weapon pads are drawn.
    weapons: bool,
    /// Where each craft stands on the course before the first tick has said.
    located: [Option<usize>; oag_gameplay::MAX_SHIPS],
}

impl Session {
    /// A race of `choice`, from `loaded` where the caller has loaded it already.
    fn new(source: &str, choice: &Choice, loaded: Option<Field>) -> Result<Self, String> {
        let field = match loaded {
            Some(field) => field,
            None => Field::load(source, choice)?,
        };
        let slot = field.race.core.player_slot();
        let located = craft_light::located(&field.race.core);
        Ok(Self {
            field,
            located,
            buttons: Input::default(),
            slot,
            weapons: choice.weapons,
        })
    }

    /// Takes a view, as the desktop's `set_camera_view`.
    #[inline(never)]
    fn look_from(&mut self, view: oag_display::display::CameraView) {
        self.field.race.set_camera_view(view);
    }

    /// The camera this tick leaves on this screen.
    #[inline(never)]
    fn picture(&self) -> Picture3d {
        self.field.race.camera_picture(self.field.fov, ASPECT)
    }

    /// SELECT: the next of the three views.
    #[inline(never)]
    fn cycle_view(&mut self) {
        self.look_from(self.field.race.camera_view().next());
    }

    /// Which way the camera looks, and whether it hides the craft's own hull, for the picture
    /// and for the effects the next tick places.
    fn tell_effects(&mut self) {
        let picture = self.picture();
        self.field.tell_effects(&picture);
    }

    /// Where the race is heard from: the chase camera's view.
    #[inline(never)]
    fn listener(&self) -> oag_audio::Listener {
        oag_raceplay::sound::listener_of_view(self.picture().view)
    }

    #[inline(never)]
    fn tick(&mut self, pad: Pad) {
        let snapshot = pad.snapshot(&mut self.buttons);
        self.field.tick(snapshot);
        self.tell_effects();
    }
}

/// Has `picture` hold a sound player with this race's banks, or none where `silent` or where
/// the race is not from the ISO, which holds the banks.
#[inline(never)]
#[inline(never)]
fn start_sound(
    report: &mut Report,
    picture: &mut Picture,
    session: &mut Session,
    course: &Course,
    choice: &Choice,
    silent: bool,
) {
    if silent || !course.from_iso {
        picture.sound = None;
        return;
    }
    let player = match picture.sound.take() {
        Some(player) => Ok(player),
        None => sound::Player::new(has_word("keylog")),
    };
    let began = now();
    let loaded = player.and_then(|mut player| {
        let lines = player.begin(&course.source, choice, &mut session.field)?;
        for line in lines.iter().filter(|line| line.contains("not loaded")) {
            report.say(format!("sound: {line}"));
        }
        Ok(player)
    });
    report.say(format!(
        "sound: banks {} ms",
        now().wrapping_sub(began) / 1000
    ));
    match loaded {
        Ok(player) => picture.sound = Some(player),
        Err(why) => report.say(format!("sound: none ({why})")),
    }
}

/// The OPTIONS rows on the race about to start, and on the sound that plays it.
#[inline(never)]
/// The song line comes up for the soundtrack's song a race hears.
#[inline(never)]
#[inline(never)]
fn name_song(field: &mut Field) {
    if let Some((track, names)) = music::heard() {
        field.note_song(track, names);
    }
}

#[inline(never)]
fn apply_options(session: &mut Session, picture: &mut Picture, options: &Options) {
    session.field.apply_options(options);
    if let Some(sound) = &mut picture.sound {
        sound.set_mix(&options.audio);
    }
}

/// Flies the desktop's recorded race: whether this machine got the same, and a tick's cost.
#[inline(never)]
fn check(report: &mut Report, recording: &[u8], source: &str) {
    let Some(body) = recording.strip_prefix(b"OAGFIELD") else {
        report.stop("field.bin does not read");
    };
    let mut session = match Session::new(source, &choice(true), None) {
        Ok(session) => session,
        Err(error) => report.stop(&error),
    };
    let loaded = free();
    report.say(format!(
        "race of 8 loaded; free: largest {} total {} B",
        loaded.0, loaded.1
    ));
    report.say("flying the desktop's race...".into());
    let mut parts: [Vec<u32>; 5] = Default::default();
    let mut differs = None;
    oag_physics::tick_span::count(true);
    let _ = oag_physics::tick_span::take();
    let ticks = body.len() / 16;
    for (tick, record) in body.chunks_exact(16).enumerate() {
        let word =
            |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap_or_default());
        let pad = Pad {
            held: word(0),
            x: i16::from_le_bytes([record[4], record[5]]),
            y: i16::from_le_bytes([record[6], record[7]]),
            brake: false,
        };
        let want = u64::from_le_bytes(record[8..16].try_into().unwrap_or_default());
        let before = now();
        session.tick(pad);
        let took = now().wrapping_sub(before);
        for (part, value) in parts.iter_mut().zip(split(took).into_iter().chain([took])) {
            part.push(value);
        }
        if differs.is_none() && session.field.hash() != want {
            differs = Some(tick);
        }
        if tick % 300 == 299 {
            screen_print!("{} ", tick + 1);
        }
    }
    screen_println!("");
    report.say(match differs {
        None => format!(
            "SAME AS DESKTOP: 8 craft, {ticks} ticks, final hash {:016x}",
            session.field.hash()
        ),
        Some(tick) => format!("DIFFERS from the desktop at tick {tick}"),
    });
    report.say("a tick, ms   mean    95%  worst".into());
    for (name, part) in ["physics", "AI", "collision", "rest", "whole"]
        .iter()
        .zip(&mut parts)
    {
        let n = part.len().max(1);
        let mean = part.iter().map(|&v| u64::from(v)).sum::<u64>() / n as u64;
        part.sort_unstable();
        report.say(format!(
            "{name:<11}{:6.2} {:6.2} {:6.2}",
            mean as f64 / 1000.0,
            f64::from(part.get(n * 95 / 100).copied().unwrap_or(0)) / 1000.0,
            f64::from(part.last().copied().unwrap_or(0)) / 1000.0
        ));
    }
}

/// What the picture does not say: the frame's work and who is driving.
fn figures(font: &hud::Figures, frame_us: u32, manual: bool, off: &str, label: &str) {
    let tenths = frame_us / 100;
    let ms = format!("{:2}.{} ms", tenths / 10, tenths % 10);
    font.text(216, 16, WHITE, &ms);
    let pilot = if manual { "" } else { " AUTOPILOT" };
    let line = format!("{label}{pilot}{off}");
    font.text(240 - line.len() * 4, 4, YELLOW, &line);
}

/// Microseconds of each part of building one picture, in [`PARTS`]' order.
type Spent = [u32; PARTS.len()];
const PARTS: [&str; 9] = [
    "sight", "animate", "sky", "circuit", "shadows", "craft", "HUD", "text", "exhaust",
];

/// The time since `from`, which becomes now.
fn lap_of(from: &mut u32) -> u32 {
    let at = now();
    at.wrapping_sub(core::mem::replace(from, at))
}

struct Picture {
    /// The converted circuit; `None` once the race from the ISO has let the card's pictures
    /// go.
    circuit: Option<scene::Scene>,
    /// The card's files the scenes read their textures from, dropped with them.
    files: Vec<pack_file::PackFile>,
    weapon_files: Vec<Vec<u8>>,
    sight: n3ds_drive::sight::Sight,
    hulls: Vec<scene::Scene>,
    /// Each hull's coarse tier, from its `-far.pack`, and when it draws.
    far_hulls: Vec<Option<(scene::Scene, disc::Far)>>,
    /// The same hulls as the disc holds them, for the race from the ISO.
    disc_hulls: Vec<disc::Circuit>,
    /// Each hull's wreck beside it, `None` where the disc has none.
    disc_wrecks: Vec<Option<disc::Circuit>>,
    /// Each hull's boost plume, `None` where the title authors none.
    disc_plumes: Vec<Option<disc::Circuit>>,
    /// The teams the hulls are of, in their order.
    teams: Vec<String>,
    /// Each grid slot's hull.
    slots: Vec<usize>,
    disc: disc::Circuit,
    /// The start gantry of the circuit from the ISO, where it authors one.
    gantry: Option<gantry::Gantry>,
    /// Its advert cards.
    cards: cards::Cards,
    sky: Option<scene::Scene>,
    weapons: weapons::Models,
    shadow_shape: HullShape,
    /// The clock of the last picture that moved, until what was out of its sight has been
    /// placed there too.
    moved_at: Option<f32>,
    /// Each weapon pad's colour now.
    pad_colours: Vec<[u8; 3]>,
    /// The race loaded to learn the teams, for the first race to take rather than load again.
    loaded: Option<Field>,
    /// The race's sound, kept across a restart with its banks.
    sound: Option<sound::Player>,
}

impl Picture {
    /// The wreck read off the disc for `slot`'s craft, if it has one.
    fn wreck_of(&self, slot: usize) -> Option<&disc::Circuit> {
        let at = self.slots.get(slot).copied().unwrap_or(0);
        self.disc_wrecks.get(at).and_then(Option::as_ref)
    }

    #[inline(never)]
    #[inline(never)]
    fn load(report: &mut Report, teams: &[String]) -> Self {
        let mut video_at = gu::TEXTURES_AT;
        report.say("converting the circuit...".into());
        let file = read(report, c"circuit.pack");
        let Ok(source) = pack::read(file.bytes()) else {
            report.stop("circuit.pack does not read");
        };
        if source.psp.geometry.len() != source.draws.len() {
            report.stop("circuit.pack has no PSP section (n3ds-packer --psp)");
        }
        let codes = || source.psp.textures.iter().map(|t| t.lod_code);
        report.say(format!(
            "mip terms: {} own, {} zero, {} none",
            codes().filter(|c| *c > 0.0).count(),
            codes().filter(|c| *c < 0.0).count(),
            codes().filter(|c| *c == 0.0).count()
        ));
        let sight = n3ds_drive::sight::Sight::new(&source.path);
        let mut circuit = scene::Scene::load(&source, &mut video_at, progress);
        // Without these the clear colour stands for the sky and nothing moves.
        if let Ok(bytes) = std::fs::read("circuit.move") {
            match moving::Moving::read(&bytes, source.draws.len()) {
                Ok(moving) => circuit.set_moving(moving),
                Err(error) => report.stop(error),
            }
        }
        // Textures that did not fit in video memory are read from the file where it lies.
        let mut files = vec![file];
        let sky = std::fs::metadata("sky.pack").is_ok().then(|| {
            let file = read(report, c"sky.pack");
            let sky = match pack::read(file.bytes()) {
                Ok(sky) if sky.psp.geometry.len() == sky.draws.len() => {
                    let mut scene = scene::Scene::load(&sky, &mut video_at, |_, _| {});
                    scene.behind_everything();
                    scene
                }
                _ => report.stop("sky.pack does not read"),
            };
            files.push(file);
            sky
        });
        screen_println!("");
        let mut names: Vec<&String> = Vec::new();
        let mut hulls = Vec::new();
        let mut slots = Vec::new();
        for team in teams {
            let at = names.iter().position(|&n| n == team).unwrap_or_else(|| {
                let path = format!("ship-{}.pack\0", team.to_lowercase());
                let Ok(path) = core::ffi::CStr::from_bytes_with_nul(path.as_bytes()) else {
                    report.stop("a team's name has a nul");
                };
                let file = read(report, path);
                match pack::read(file.bytes()) {
                    Ok(ship) if ship.psp.geometry.len() == ship.draws.len() => {
                        hulls.push(scene::Scene::load(&ship, &mut video_at, |_, _| {}));
                    }
                    _ => report.stop(&format!("ship-{team}.pack does not read")),
                }
                files.push(file);
                names.push(team);
                names.len() - 1
            });
            slots.push(at);
        }
        // After every near hull, so those have video memory first.
        let far_hulls = names
            .iter()
            .map(|team| {
                let beside = |extension: &str| {
                    let path = format!("ship-{}-far.{extension}\0", team.to_lowercase());
                    let path = core::ffi::CStr::from_bytes_with_nul(path.as_bytes()).ok()?;
                    pack_file::PackFile::read(path)
                };
                if has_word("nofar") {
                    return None;
                }
                let far = disc::Far::read(beside("lod")?.bytes())?;
                let file = beside("pack")?;
                let ship = pack::read(file.bytes()).ok()?;
                let whole = ship.psp.geometry.len() == ship.draws.len();
                let hull = whole.then(|| scene::Scene::load(&ship, &mut video_at, |_, _| {}));
                files.push(file);
                Some((hull?, far))
            })
            .collect();
        let mut weapon_files = Vec::new();
        let weapons = weapons::Models::packed(&mut video_at, &mut weapon_files, |line| {
            report.say(line);
        });
        let teams: Vec<String> = names.iter().map(|&team| team.clone()).collect();
        // Only a `disc` run draws it in the first race, and a console has no room to hold it
        // beside the card's circuit for nothing.
        let (mut gantry, mut cards) = (None, cards::Cards::default());
        let disc = if quick().2 {
            let before = (now(), free());
            let loaded = gantry::circuit(&game_path(), n3ds_drive::field::TRACK, |line| {
                report.say(line);
            });
            let (disc, found, adverts) = match loaded {
                Ok(loaded) => loaded,
                Err(error) => report.stop(&error),
            };
            (gantry, cards) = (found, adverts);
            report.say(format!(
                "disc circuit: {} batches, {} vertices, {} ms, {} B",
                disc.batches(),
                disc.vertices,
                now().wrapping_sub(before.0) / 1000,
                before.1.1.saturating_sub(free().1)
            ));
            disc
        } else {
            disc::Circuit::empty()
        };
        Self {
            disc,
            gantry,
            cards,
            sky,
            weapons,
            shadow_shape: HullShape::default(),
            moved_at: None,
            pad_colours: Vec::new(),
            loaded: None,
            sound: None,
            disc_hulls: Vec::new(),
            disc_wrecks: Vec::new(),
            disc_plumes: Vec::new(),
            far_hulls,
            teams,
            circuit: Some(circuit),
            files,
            weapon_files,
            sight,
            hulls,
            slots,
        }
    }

    /// Copies the textures of a race from the ISO into video memory, the most drawn first: the
    /// exhausts' and effects', the hulls', then the circuit's as far as it holds them. The GE
    /// has to be idle.
    #[inline(never)]
    fn into_video(&mut self, flame: &mut flame::Flame) -> String {
        // `video=none`, `video=effects` or `video=hulls` in `quick.txt` stops there, to compare.
        let most = words::quick().value("video=").unwrap_or_default();
        let mut room = video::Room::new();
        room.close(most == "none");
        let mut said = vec![flame.into_video(&mut room).say("effects")];
        room.close(most == "effects");
        let mut put = video::Put::default();
        for hull in &mut self.disc_hulls {
            hull.into_video(&mut room, &mut put);
        }
        said.push(put.say("hulls"));
        room.close(most == "hulls");
        let mut put = video::Put::default();
        self.disc.into_video(&mut room, &mut put);
        said.push(put.say("circuit"));
        format!("video memory: {}, {} B left", said.join(", "), room.left())
    }

    /// Lets the card's pictures go: the race from the ISO draws none of them, and the
    /// console has no room for both. The GE has to be idle.
    #[inline(never)]
    fn release_card(&mut self) {
        self.circuit = None;
        self.gantry = None;
        self.cards = Default::default();
        self.sky = None;
        self.hulls = Vec::new();
        self.far_hulls = Vec::new();
        self.weapons = weapons::Models::Disc(Default::default());
        self.disc_hulls = Vec::new();
        self.disc_wrecks = Vec::new();
        self.disc_plumes = Vec::new();
        self.files = Vec::new();
        self.weapon_files = Vec::new();
    }

    /// Paints the billboard cards `seen` by the camera: the gantry's, and at most one
    /// advert's. Kept out of [`Self::draw`], whose place in the instruction cache is searched
    /// for by its size (`race/places.txt`).
    #[inline(never)]
    fn paint_cards(
        &mut self,
        screen: &mut gu::Gpu,
        race: &oag_raceplay::Race,
        (view, tan, in_sight): (&Mat4, (f32, f32), u64),
    ) {
        let carded = self.disc.cards_in_sight(view, tan, in_sight);
        // The gantry's card is the circuit's first, where it has one.
        if let Some(gantry) = &mut self.gantry {
            gantry.paint(screen, race, carded & 1 != 0);
        }
        let seconds = n3ds_drive::gantry::scenery_seconds(race.core.sim.world.tick);
        if let Some(bit) = self.cards.paint(screen, seconds, carded) {
            self.disc.card_painted(bit);
        }
    }

    /// Draws one frame; returns its weight and the craft in view.
    #[inline(never)]
    fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        (session, lens): (&Session, &Lens),
        from_disc: bool,
        parts: parts::Parts,
        spent: &mut Spent,
    ) -> (scene::Weight, u32) {
        let mut from = now();
        let world = &session.field.race.core.sim.world;
        let ship_state = &world.ships[session.slot].physics;
        let (Picture3d { view, fov, eye }, tan_y) = (lens.picture, lens.tan_y);
        let projection =
            glam::camera::rh::proj::opengl::perspective(fov, ASPECT, NEAR, camera::FAR);
        // From the ISO, the desktop's rule over the disc's sets; a converted folder has its
        // path's masks.
        let in_sight = if from_disc {
            let sim = &session.field.race.core.sim;
            let projected = projection * view;
            match session.field.race.off_craft_section(eye) {
                Some(section) => self.disc.in_sight_of(section, &projected),
                None => {
                    let sections = sim.visibility_sections(session.slot, eye);
                    self.disc.in_sight(sections, &projected)
                }
            }
        } else if session.field.race.off_craft_camera() {
            self.sight.from(eye)
        } else {
            self.sight.from(eye) | self.sight.from(ship_state.body.position)
        };
        let mut weight = scene::Weight::default();
        let mut craft = 0;
        screen.camera(projection.y_axis.y);
        screen.begin_frame_with(SKY, projection, view, |screen| {
            if from_disc {
                let seen = (&view, (tan_y * ASPECT, tan_y), in_sight);
                self.paint_cards(screen, &session.field.race, seen);
            }
        });
        spent[0] += lap_of(&mut from);
        // Held still, what moves stays where it last stood.
        if parts.motion {
            let seconds = world.tick as f32 * n3ds_drive::TICK_SECONDS as f32;
            if from_disc {
                self.disc.animate(seconds, in_sight);
            } else if let Some(circuit) = &mut self.circuit {
                circuit.animate(seconds, in_sight);
            }
            self.moved_at = Some(seconds);
        } else if let Some(seconds) = self.moved_at.take() {
            // Held still, whatever comes into sight later stands where this picture's would.
            if from_disc {
                self.disc.animate(seconds, disc::EVERYWHERE);
            } else if let Some(circuit) = &mut self.circuit {
                circuit.animate(seconds, u64::MAX);
            }
        }
        pads::colours(session, &mut self.pad_colours);
        if from_disc {
            self.disc.colour_pads(&self.pad_colours, in_sight);
        } else if let Some(circuit) = &mut self.circuit {
            circuit.colour_pads(&self.pad_colours);
        }
        spent[1] += lap_of(&mut from);
        if parts.sky {
            // About the eye: the view's turning, none of its place.
            let mut turned = view;
            turned.w_axis = glam::Vec4::W;
            screen.view(turned);
            if from_disc && self.disc.has_sky() {
                self.disc.draw_sky(screen, &mut weight);
            } else if let Some(sky) = &self.sky {
                sky.draw(screen, Mat4::IDENTITY, |_| true, &mut weight);
            }
            screen.view(view);
        }
        spent[2] += lap_of(&mut from);
        if from_disc {
            self.disc.draw(
                screen,
                &view,
                (tan_y * ASPECT, tan_y),
                in_sight,
                &mut weight,
            );
        } else if let Some(circuit) = &self.circuit {
            circuit.draw(
                screen,
                Mat4::IDENTITY,
                |draw| {
                    draw.sections & in_sight != 0
                        && camera::sees_in(&view, tan_y * ASPECT, tan_y, draw.centre, draw.radius)
                },
                &mut weight,
            );
        }
        spent[3] += lap_of(&mut from);
        // The craft whose shadow may be in sight cast theirs, and the person's own in the rear view too.
        // All stay flat on the plane under their craft, as laying one on the road costs too much
        // (`ports/psp/README.md`, "Flat shadows").
        let drawn: Vec<usize> = (0..usize::from(world.ship_count))
            .filter(|&slot| {
                if !parts.shadows {
                    return false;
                }
                let (at, radius) = session
                    .field
                    .shadow_room(slot, n3ds_drive::sight::CRAFT_RADIUS);
                slot == session.slot
                    || camera::sees_in(&view, tan_y * ASPECT, tan_y, at.to_array(), radius)
            })
            .collect();
        let pull = oag_mesh::craft_shadow::Pull::of_view(view);
        screen.begin_overlay();
        session.field.cast_flat_shadows(
            &drawn,
            |slot| hull_place(&world.ships[slot]),
            &mut self.shadow_shape,
            |shape, darkness| {
                let alpha = (darkness * 255.0 + 0.5) as u32;
                let points = shape.points().iter().map(|&at| pull.at(at).to_array());
                let corners = shape.triangles().as_flattened();
                weight.vertices += corners.len() as u32;
                screen.overlay(alpha << 24, points, corners);
            },
        );
        screen.end_shade();
        spent[4] += lap_of(&mut from);
        let clock = world.tick as f32 * n3ds_drive::TICK_SECONDS as f32;
        for slot in 0..usize::from(world.ship_count) {
            if !hull_in_sight((session, lens), slot) {
                continue;
            }
            let at = self.slots.get(slot).copied().unwrap_or(0);
            let place = hull_place(&world.ships[slot]);
            if from_disc && let Some(hull) = self.disc_hulls.get(at) {
                let wreck = self.wreck_of(slot);
                let model = session.field.race.craft_model(slot, wreck.is_some());
                let hull = match (model, wreck) {
                    (CraftModel::Gone, _) => continue,
                    (CraftModel::Wreck, Some(wreck)) => wreck,
                    _ => hull,
                };
                craft += 1;
                let far = hull.far.is_some_and(|f| f.beyond(view * place, fov));
                let race = &session.field.race;
                let levels = match race.craft_dressing(slot, wreck.is_some()).flaps {
                    true => race.flap_levels(slot),
                    false => [0.0; 2],
                };
                let swing = hull.swing(levels, race.flap_amount());
                let light = session.field.lights.as_ref().map(|rig| {
                    let at = place.w_axis.truncate();
                    let core = &session.field.race.core;
                    let before = session.located[slot];
                    let scale = craft_light::light_scale(core, slot, at, before);
                    rig.craft_light(scale.unwrap_or([255; 4]), at.to_array(), clock)
                });
                hull.draw_at(screen, place, &swing, far, light.as_ref(), &mut weight);
                if model == CraftModel::Hull {
                    let colour = shine_colour(session, slot, place, clock);
                    hull.draw_hull_shine_at(screen, place, &swing, far, colour);
                }
            } else if let Some(hull) = self.hulls.get(at) {
                craft += 1;
                let far = self.far_hulls.get(at).and_then(Option::as_ref);
                let hull = far
                    .filter(|(_, when)| when.beyond(view * place, fov))
                    .map_or(hull, |(coarse, _)| coarse);
                hull.draw(screen, place, |_| true, &mut weight);
            }
        }
        let standing = self
            .weapons
            .seen(&session.field.race, &view, (tan_y * ASPECT, tan_y));
        self.weapons.draw(screen, &standing, clock, &mut weight);
        spent[5] += lap_of(&mut from);
        (weight, craft)
    }
}

/// Where the game is read from: the folder `disc`, unless `source.txt` names an image.
fn game_path() -> String {
    std::fs::read_to_string("source.txt").map_or_else(|_| "disc".into(), |text| text.trim().into())
}

/// `quick.txt`, for an emulator too slow to show a race: a number, so many ticks a picture,
/// with no regard to the clock; a second number is the tick the picture stays at, and `disc`
/// starts with the disc's own circuit.
fn quick() -> (u32, u64, bool) {
    let words = words::quick();
    let mut numbers = words.iter();
    let ticks = numbers.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let hold = numbers.next().and_then(|n| n.parse().ok());
    let from_disc = words.has("disc");
    (ticks, hold.unwrap_or(u64::MAX), from_disc)
}

/// `3`, `2`, `1` over the last three seconds of the grid's hold, then `GO` for one. A
/// stand-in only where neither the start gantry nor the disc's HUD countdown loads: the
/// original shows these on the gantry.
fn countdown(tick: u64) -> Option<screens::Overlay> {
    let go = oag_raceplay::countdown::GO_TICK;
    let said = if tick >= go + 60 || tick < oag_raceplay::countdown::READY_TICK {
        return None;
    } else if tick >= go {
        "GO".to_owned()
    } else {
        (go - tick).div_ceil(60).to_string()
    };
    Some(screens::Overlay {
        rows: Vec::new(),
        large: vec![Draw::Text {
            x: 240.0,
            y: 34.0,
            text: said,
            color: [1.0; 4],
            scale: 2.0,
            align: oag_ui::frontend::Align::Centre,
            border: None,
            wrap_width: None,
        }],
    })
}

/// The race both of these fly: the desktop's Single Race, weapons on as the desktop has
/// them unless `quick.txt` says `noweapons`, which is for measuring what they cost.
fn choice(weapons: bool) -> n3ds_drive::field::Choice {
    n3ds_drive::field::Choice {
        ai_ours: false,
        weapons,
        ..Default::default()
    }
}

/// The words of `quick.txt` for measuring: `onelist` builds and draws in turn, `slow` holds
/// the processor up now and then.
fn switches() -> (bool, bool) {
    (has_word("onelist"), has_word("slow"))
}

/// A test run's `unlockall` locks nothing, as the desktop's `--unlock-all` does.
#[inline(never)]
fn test_unlock() {
    oag_raceplay::campaign::unlock::set_unlock_all(has_word("unlockall"));
}

fn has_word(word: &str) -> bool {
    words::quick().has(word)
}

fn busy(microseconds: u32) {
    let from = now();
    while now().wrapping_sub(from) < microseconds {}
}

fn world_tick(session: &Session) -> u64 {
    session.field.race.core.sim.world.tick
}

/// Races until the person's craft has finished or START, writes the figures and waits.
/// Returns `true` for the race to start again.
/// What lies over the HUD: the pause list, the result table or the countdown.
fn overlay(field: &Field, paused: Option<usize>, counted: bool) -> Option<Overlay> {
    let strings = &field.hud.strings;
    if let Some(picked) = paused {
        return Some(screens::pause(strings, picked));
    }
    if let Some(board) = field.race.core.results() {
        let mut table = screens::result(strings, board, &field.teams);
        // The shared table names the 3DS's button.
        for draw in &mut table.rows {
            if let Draw::Text { text, .. } = draw
                && let Some(rest) = text.strip_prefix("A  ")
            {
                *text = format!("X  {rest}");
            }
        }
        return Some(table);
    }
    // The circuit's gantry or the disc's HUD countdown counts.
    if counted {
        return None;
    }
    countdown(field.race.core.sim.world.tick)
}

/// Where `ship`'s hull is drawn. Out of line: [`race`] is close to a branch's reach.
#[inline(never)]
fn hull_place(ship: &oag_gameplay::Ship) -> oag_core::math::Mat4 {
    oag_raceplay::hull_pose::model_matrix_of(ship)
}

/// Whether the picture has the hull of `slot`: the person's own only where the view shows it.
/// What the craft of `slot`'s extra pass is drawn in, as the desktop's
/// `Race::ship_shine_colour` has it.
fn shine_colour(session: &Session, slot: usize, place: Mat4, clock: f32) -> [f32; 3] {
    let Some(rig) = session.field.lights.as_ref() else {
        return [1.0; 3];
    };
    let at = place.w_axis.truncate();
    let core = &session.field.race.core;
    let scale = craft_light::light_scale(core, slot, at, session.located[slot]);
    rig.points
        .shine_colour(at.to_array(), clock, scale.unwrap_or([255; 4]))
}

fn hull_in_sight(seen_from: (&Session, &Lens), slot: usize) -> bool {
    (slot != seen_from.0.slot || seen_from.0.field.race.draws_own_ship())
        && craft_in_sight(seen_from, slot, n3ds_drive::sight::CRAFT_RADIUS)
}

/// Whether what reaches `radius` from the craft of `slot` can be in the picture.
#[inline(never)]
fn craft_in_sight((session, lens): (&Session, &Lens), slot: usize, radius: f32) -> bool {
    let ship = &session.field.race.core.sim.world.ships[slot].physics;
    camera::sees_in(
        &lens.picture.view,
        lens.tan_y * ASPECT,
        lens.tan_y,
        ship.body.position.to_array(),
        radius,
    )
}

/// The exhausts and trails of every craft in sight. Out of line, as are the two below: a branch
/// of this processor reaches 128 kB, and [`race`] is close to that with its callees inlined.
#[inline(never)]
fn exhaust(
    screen: &mut gu::Gpu,
    flame: &mut flame::Flame,
    (session, lens): (&Session, &Lens),
    picture: &Picture,
    weight: &mut scene::Weight,
) {
    let (look_back, own) = (session.field.race.looking_back(), session.slot);
    let world = &session.field.race.core.sim.world;
    let (Picture3d { view, eye, .. }, tan_y) = (lens.picture, lens.tan_y);
    flame.draw(
        screen,
        &session.field.race,
        &Camera {
            view,
            eye,
            tan: [tan_y * ASPECT, tan_y],
        },
        |slot, at, reach| {
            !(look_back && slot == own)
                && camera::sees_in(
                    &view,
                    tan_y * ASPECT,
                    tan_y,
                    at.to_array(),
                    TRAIL_RADIUS + reach,
                )
        },
        |slot| picture.wreck_of(slot).is_some(),
        weight,
    );
}

/// The triangles of the circuit's shadows each picture drew, over all the race's pictures.
#[derive(Default)]
struct Shaded {
    sum: u64,
    most: u32,
    pictures: u64,
}

impl Shaded {
    fn picture(&mut self, dark: u32) {
        self.sum += u64::from(dark);
        self.most = self.most.max(dark);
        self.pictures += 1;
    }

    #[inline(never)]
    fn say(&self, report: &mut Report) {
        if self.most > 0 {
            report.say(format!(
                "circuit shadow triangles a picture: mean {} worst {}",
                self.sum / self.pictures.max(1),
                self.most
            ));
        }
    }
}

/// What a picture and a tick of lap 1 cost.
#[inline(never)]
#[inline(never)]
fn say_lap_one(report: &mut Report, spent: &Spent, pictures: u32, tick: [u64; 4]) {
    let each: Vec<String> = PARTS
        .iter()
        .zip(spent)
        .map(|(name, sum)| format!("{name} {}", sum / pictures.max(1)))
        .collect();
    report.say(format!("lap 1, us a picture: {}", each.join(" ")));
    report.say(format!(
        "lap 1, us a tick: physics {} AI {} collision {} rest {}",
        tick[PHYSICS], tick[AI], tick[COLLISION], tick[REST]
    ));
}

/// The race's frame times, over all its seconds.
#[inline(never)]
#[inline(never)]
fn say_whole(report: &mut Report, seconds: &[Second]) {
    let n = seconds.len().max(1) as u64;
    let mean = |of: fn(&Second) -> u32| {
        seconds.iter().map(|s| u64::from(of(s))).sum::<u64>() as f64 / n as f64 / 1000.0
    };
    let most =
        |of: fn(&Second) -> u32| f64::from(seconds.iter().map(of).max().unwrap_or(0)) / 1000.0;
    report.say(format!(
        "whole race {} s: frame mean {:.2} worst {:.2}, work mean {:.2} worst {:.2}, build {:.2}, wait {:.2} ms, late {}",
        seconds.len(),
        mean(|s| s.frame[0]),
        most(|s| s.frame[2]),
        mean(|s| s.work[0]),
        most(|s| s.work[1]),
        mean(|s| s.build),
        mean(|s| s.wait),
        seconds.iter().map(|s| s.late).sum::<u32>(),
    ));
}

#[inline(never)]
fn race(
    report: &mut Report,
    picture: &mut Picture,
    mut manual: bool,
    course: &Course,
    pausing: &mut pause::Pausing<'_>,
) -> bool {
    mark_free();
    // A test build takes L held as the race starts, for a comparison of one race with and
    // without its sound.
    let silent = has_word("nosound")
        || remote::over_usb()
        || (words::ON && pad().buttons.contains(CtrlButtons::LTRIGGER));
    let mut choice = course.choice.clone();
    choice.weapons &= !has_word("noweapons");
    let weapons = choice.weapons;
    let entered = now();
    let loaded = picture.loaded.take();
    let mut session = match Session::new(&course.source, &choice, loaded) {
        Ok(session) => session,
        Err(error) => report.stop(&error),
    };
    session.field.race.core.sim.set_autopilot(!manual);
    start_sound(report, picture, &mut session, course, &choice, silent);
    // A run with a `quick.txt` starts on the grid unless it holds the `flyby` word.
    if script::attended() || has_word("flyby") {
        session.field.play_flyby();
    }
    apply_options(&mut session, picture, &course.options);
    let view = pausing
        .camera_view()
        .unwrap_or(course.options.graphics.camera_view);
    session.look_from(view);
    pausing.race_view(view);
    report.say(format!("weapons: {}", if weapons { "on" } else { "off" }));
    pausing.flow.loaded();
    let session_ms = now().wrapping_sub(entered) / 1000;
    let mut painter = match painter::Painter::new(&mut session.field) {
        Ok(painter) => painter,
        Err(error) => report.stop(&error),
    };
    report.say(format!(
        "HUD pages {} B, layout {}",
        painter.bytes(),
        session.field.hud.layout.is_some()
    ));
    // Before the screen, so it outlives what the GE reads.
    let mut flame = flame::Flame::load(
        &mut session.field.race,
        &session.field.teams,
        (course.choice.mode, &session.field.slot_hulls),
        weapons,
        &course.source,
        report,
    );
    report.say(format!(
        "exhaust textures and spark: {:?}; free {} B",
        flame.loaded(),
        free().1
    ));
    let mut hit_static = cockpit_static::Static::default();
    let mut panel = None;
    let pictures_ms = now().wrapping_sub(entered) / 1000 - session_ms;
    report.say(format!(
        "load ms: session {session_ms}, HUD and exhaust {pictures_ms}"
    ));
    report.save();
    let (quick, hold, asked_disc) = quick();
    let from_disc = asked_disc || course.from_iso;
    let script = script::Script::read();
    session.field.give = script.give;
    if script.forced.cockpit {
        session.look_from(oag_display::display::CameraView::Internal);
    }
    for word in &script.arm {
        session.field.arm(word);
    }
    // Only a race the person starts and drives is theirs to keep.
    let counts = manual && quick == 0 && !script.drives();
    let mut keeper = records::Keeper::begin(report, &mut session.field, counts);
    // A race with no gantry counts down on the race display, loaded before it starts.
    let mut counted = (from_disc && picture.gantry.is_none())
        .then(|| countdown::load(&course.source, &session.field.hud, |line| report.say(line)))
        .flatten();
    if !(from_disc && (picture.gantry.is_some() || counted.is_some())) {
        report.say("countdown: the disc's own did not load, words stand in".into());
    }
    let mut stand_in = screens::StandIn::default();
    let mut screen = gu::Gpu::new();
    // Two lists, the GE a frame behind, unless `quick.txt` asks for the one-list path.
    let (onelist, slow) = switches();
    screen.deferred = !onelist;
    screen.vsync = true;
    // What the picture before cost, for the next one to show.
    let mut said = 0;
    let font = hud::Figures::new();
    let blanks = course.power.blanks();
    let mut hash = None;
    let late = LATE + (blanks - 1) * 16_683;
    let mut pace = pace::Pace::new(blanks);
    let mut on_screen = pace::Shown::new(blanks);
    report.say(format!(
        "{}: processor at {} MHz",
        course.power.name(),
        power::set_clock(course.power.mhz())
    ));
    let nofx = has_word("nofx");
    let unattended = !script::races().is_empty();
    screen.flush();
    // The converted folder's race places its own (`scene.rs`).
    if from_disc && picture.circuit.is_none() {
        report.say(picture.into_video(&mut flame));
    }
    if let Some(circuit) = &mut picture.circuit {
        circuit.record(&mut screen);
    }
    picture.disc.record(&mut screen);
    for hull in picture
        .disc_hulls
        .iter_mut()
        .chain(picture.disc_wrecks.iter_mut().flatten())
        .chain(picture.disc_plumes.iter_mut().flatten())
    {
        hull.record_placed(&mut screen);
    }
    let mut seconds: Vec<Second> = Vec::with_capacity(MOST_SECONDS);
    let mut running = Running::default();
    running.frames.reserve(128);
    let mut last = now();
    let mut second = now();
    let (mut laps, mut finished_for) = (1, 0);
    // The rows of `seconds` already in the report, and whether a picture has been shown.
    let (mut written, mut shown_first) = (0, false);
    // RACE AGAIN was pressed on the result table.
    let mut again = false;
    let mut lines: Vec<String> = Vec::new();
    let mut by_lap = parts::Laps::new();
    // Lap 1 alone, which draws everything: what its pictures and ticks cost, summed.
    let (mut spent, mut pictures) = (Spent::default(), 0_u32);
    let mut shaded = Shaded::default();
    let (mut ticking, mut timed_in) = ([0_u64; 4], 0_u32);
    // Ticks with the stick off centre, and with each airbrake, by hand.
    let mut felt = [0_u32; 3];
    let mut before_buttons = pad().buttons;
    let mut mix = course.options.audio.clone();
    loop {
        let data = pad();
        let down = data.buttons - before_buttons;
        if down.contains(CtrlButtons::SELECT) && session.field.race.core.results().is_none() {
            session.cycle_view();
        }
        let mut restart =
            script.restarts(session.field.race.core.sim.world.tick) && pausing.restart();
        keeper.frame(report, &mut session.field);
        let finished = session.field.race.core.results().is_some();
        let mut stopped = false;
        let mut confirmed = false;
        if finished {
            pausing.flow.finished();
        }
        if finished && pausing.finish(&session.field, &mut |line| report.say(line.into())) {
            report.say(format!(
                "results at tick {}",
                session.field.race.core.sim.world.tick
            ));
            report.save();
        }
        let press = pausing.press(
            down,
            &data,
            session.field.race.core.sim.world.mode().name(),
            session.field.race.camera_view(),
            &mut |error| report.say(format!("no pause screen: {error}")),
        );
        pausing.spectate(&mut session.field);
        restart |= press.restart;
        if let Some(sound) = &mut picture.sound {
            if let Some(volumes) = &press.mix {
                sound.set_mix(volumes);
            }
            sound.follow(pausing.paused());
        }
        if let Some(display) = &press.display {
            session.field.follow_display(display);
        }
        if let Some(options) = &press.closed {
            session.field.take_live_choices(options);
        }
        if let Some(volumes) = press.mix.clone() {
            mix = volumes;
            report.say(format!(
                "mix: music {} sfx {} speech {} order {}",
                mix.music_volume, mix.sfx_volume, mix.speech_volume, mix.music_order
            ));
        }
        music::follow(music::Race {
            tick: session.field.race.core.sim.world.tick,
            paused: pausing.paused(),
            waits_for_go: session
                .field
                .title
                .music
                .is_some_and(oag_title::Music::song_waits_for_go),
            percent: mix.music_volume,
            order: mix.music_order.parse().unwrap_or_default(),
            voice: session.field.flight_voice().and_then(|voice| {
                let wanted = voice.wanted;
                music::voice(voice.entry).map(|range| music::Voice { range, wanted })
            }),
        });
        name_song(&mut session.field);
        stopped |= press.stopped;
        confirmed |= press.confirmed;
        again |= press.again;
        // A write can take 200 ms: only where the race stands still.
        if pausing.paused() || finished {
            pausing.keep_camera_view(session.field.race.camera_view());
        }
        let steps = pausing.flow.take_log();
        for step in &steps {
            report.say(format!("flow {step:?}"));
        }
        if !steps.is_empty() {
            report.save_aside();
        }
        before_buttons = data.buttons;
        if restart {
            if let Some(sound) = &mut picture.sound {
                sound.silence();
                report.say(format!(
                    "restart at tick {}",
                    session.field.race.core.sim.world.tick
                ));
                report.lines.extend(sound.take_keys());
                report.save();
            }
            pausing.close();
            music::hold();
            screen.reset_buffers();
            keeper.drop_race();
            return true;
        }
        let at = now();
        let ticks = if pausing.paused() {
            pace.rest();
            0
        } else if quick > 0 {
            let left = hold.saturating_sub(session.field.race.core.sim.world.tick);
            quick.min(left as u32)
        } else {
            pace.steps(gu::blanks())
        };
        let whole = at.wrapping_sub(last);
        last = at;
        by_lap.frame(whole, whole > late);
        if manual {
            let stick = recorded(&data).x.unsigned_abs() > 20;
            let held = [
                stick,
                data.buttons.contains(CtrlButtons::LTRIGGER),
                data.buttons.contains(CtrlButtons::RTRIGGER),
            ];
            for (count, on) in felt.iter_mut().zip(held) {
                *count += u32::from(on) * ticks;
            }
        }
        let before = now();
        let (mut parts, mut parted) = ([0_u32; 4], 0);
        let mut particles = 0;
        for _ in 0..ticks {
            let timed = world_tick(&session).is_multiple_of(TIMED);
            let tick = world_tick(&session);
            if script.frozen(tick) {
                break;
            }
            script.forced.apply(&mut session.field, tick);
            if let Some(since) = script.heavy_since(world_tick(&session)) {
                session.field.heavy(since);
            }
            oag_physics::tick_span::count(timed);
            if timed {
                let _ = oag_physics::tick_span::take();
                let from = now();
                let pad = script.press(recorded(&data), world_tick(&session));
                session.tick(pad);
                parts = split(now().wrapping_sub(from));
                particles = oag_physics::tick_span::take_particles();
                parted = 1;
            } else {
                let pad = script.press(recorded(&data), world_tick(&session));
                session.tick(pad);
            }
            if let Some(sound) = &mut picture.sound {
                let listener = session.listener();
                sound.tick(&mut session.field, listener);
            }
            if world_tick(&session) == HASHED_TICK {
                hash = Some(session.field.hash());
            }
        }
        let ticked = now().wrapping_sub(before);
        for (sum, part) in running.tick.iter_mut().zip(parts) {
            *sum += part;
        }
        running.timed += parted;
        running.particles += particles;
        running.ticks += ticks;

        let lap = session.field.race.core.sim.world.race[session.slot].lap;
        let shown = parts::Parts::of(lap, manual || unattended);
        let mut here = Spent::default();
        panel::Panel::tidy(&mut panel, &session.field);
        let lens = Lens::of(&session);
        // The GE's end of the last picture is waited for in here, so it is work.
        let mut lifted = now();
        if from_disc {
            lift_road(picture, &mut session);
        }
        lifted = now().wrapping_sub(lifted);
        let (mut weight, craft) =
            picture.draw(&mut screen, (&session, &lens), from_disc, shown, &mut here);
        if from_disc {
            hull_overlays(&mut screen, &picture, (&session, &lens), &flame);
            plumes(picture, &mut screen, (&session, &lens), &mut weight);
        }
        let mut from = now();
        if !nofx {
            let seen_from = (&session, &lens);
            exhaust(&mut screen, &mut flame, seen_from, &picture, &mut weight);
            hit_static.draw(&session.field.race, &mut weight);
        }
        here[8] = lap_of(&mut from);
        let mut from = now();
        let overlay = if finished && pausing.has_results() {
            None
        } else {
            overlay(
                &session.field,
                pausing.text_row(),
                from_disc && (picture.gantry.is_some() || counted.is_some()),
            )
        };
        let board = session.field.race.core.results().is_some();
        if let Some(said) =
            stand_in.line(board && overlay.is_some() && pausing.text_row().is_none())
        {
            report.say(said.into());
        }
        // The countdown's models are under the display, its words in it.
        if !board
            && pausing.text_row().is_none()
            && let Some(counted) = &mut counted
        {
            counted.draw(&mut screen, &session.field.race);
        }
        weight.vertices += painter.draw(&session.field, !board, overlay);
        panel::Panel::draw(&mut panel, &session.field);
        pausing.draw();
        pausing.draw_cup(&mut screen);
        saver::paint(true, &[], &session.field.hud.strings);
        here[6] = lap_of(&mut from);
        // A stretch without the processor, to see that a late list still comes out whole.
        if slow && world_tick(&session) % 600 < quick.max(1) as u64 * 4 {
            busy(40_000);
        }
        // The measuring figures are for a run that measures, not a player's race.
        if !board && !course.label.is_empty() {
            figures(&font, said, manual, shown.off(), course.label);
        }
        here[7] = lap_of(&mut from);
        let times = if screen.deferred {
            screen.submit_paced(blanks)
        } else {
            screen.end_frame()
        };
        let took = times.build + times.wait;
        said = ticked + times.build;
        pace.took(ticks, ticked, times.build);
        if lap <= 1 && !pausing.paused() {
            for (sum, part) in spent.iter_mut().zip(here) {
                *sum += part;
            }
            for (sum, part) in ticking.iter_mut().zip(parts) {
                *sum += u64::from(part);
            }
            pictures += 1;
            timed_in += parted;
        }
        if !screen.deferred {
            screen.show(true);
        }
        if !shown_first {
            shown_first = true;
            report.say(format!(
                "first picture {} ms after the race was started",
                now().wrapping_sub(entered) / 1000
            ));
            report.say(TABLE_HEAD.into());
            report.save_aside();
        }

        let work = ticked + took + lifted;
        // The figures are the race's: a paused frame is not one of them.
        if pausing.paused() {
            running = Running::default();
        }
        running.frames.push(whole);
        running.work += work;
        running.most_work = running.most_work.max(work);
        running.late += u32::from(whole > late);
        running.craft += craft;
        shaded.picture(weight.dark);
        running.draws += weight.draws;
        running.vertices += weight.vertices;
        running.fx_build += weight.fx_build;
        running.fx_submit += weight.fx_submit;
        running.fx_live = running.fx_live.max(weight.fx_live);
        running.fx_quads = running.fx_quads.max(weight.fx_quads);
        running.build += times.build;
        running.wait += times.wait;
        if !pausing.paused() && !session.field.race.core.sim.world.race[session.slot].finished {
            by_lap.picture(lap, shown, ticked, &times, &weight);
            on_screen.picture(times.shown);
        }
        // A second of the clock, or of the race when the clock is not followed.
        let full = if quick > 0 {
            running.ticks >= 60
        } else {
            now().wrapping_sub(second) >= 1_000_000
        };
        if full && seconds.len() < MOST_SECONDS {
            second = now();
            seconds.push(running.close(lap));
        }

        let state = session.field.race.core.sim.world.race[session.slot];
        if state.lap != laps {
            let done = laps as usize - 1;
            lines.push(format!(
                "lap {laps}: {} ticks, at second {}",
                state.lap_splits.get(done).copied().flatten().unwrap_or(0),
                seconds.len()
            ));
            laps = state.lap;
            report.lines.extend(lines.drain(..));
            report.table(&seconds, &mut written);
            report.save_aside();
        }
        if state.finished {
            finished_for += ticks;
        }
        // A person who takes the wheel after the lights is not asked again.
        let takes_over = !pausing.paused() && !confirmed && !finished && quick == 0;
        if !manual && takes_over && data.buttons.contains(CtrlButtons::CROSS) {
            manual = true;
            session.field.race.core.sim.set_autopilot(false);
            lines.push(format!("CROSS: by hand from second {}", seconds.len()));
        }
        if unattended {
            // Nobody presses anything, and the console would go to sleep.
            // SAFETY: resets the idle timers.
            unsafe { sys::scePowerTick(sys::PowerTick::All) };
        }
        let waits = pausing.board() && !unattended;
        if (finished_for >= AFTER_FINISH_TICKS && !waits)
            || stopped
            || (seconds.len() == MOST_SECONDS && !waits)
        {
            break;
        }
    }
    // The GE is done with everything before anything it read is let go.
    screen.reset_buffers();
    keeper.end(report, &mut session.field);
    pausing.keep_camera_view(session.field.race.camera_view());
    let world = &session.field.race.core.sim.world;
    let place = session.field.race.core.places()[session.slot];
    for line in lines {
        report.say(line);
    }
    report.say(format!(
        "race ended at tick {}: finished {}, place {place}/{}",
        world.tick, world.race[session.slot].finished, world.ship_count
    ));
    if manual {
        report.say(format!(
            "by hand, ticks with: stick {} L {} R {}",
            felt[0], felt[1], felt[2]
        ));
    }
    if let Some(hash) = hash {
        report.say(format!("hash at tick {HASHED_TICK}: {hash:016x}"));
    }
    match &mut picture.sound {
        Some(sound) => {
            sound.silence();
            report.lines.extend(sound.take_keys());
            for line in sound.figures() {
                report.say(line);
            }
        }
        None => report.say("sound: off for this race".into()),
    }
    for line in on_screen.lines(pace.lost) {
        report.say(line);
    }
    say_lap_one(
        report,
        &spent,
        pictures,
        ticking.map(|sum| sum / u64::from(timed_in.max(1))),
    );
    shaded.say(report);
    for line in by_lap.lines() {
        report.say(line);
    }
    report.table(&seconds, &mut written);
    say_whole(report, &seconds);
    if again {
        // Or the new race starts under this one's results.
        pausing.close();
        music::hold();
        report.say("again".into());
        report.save();
        return true;
    }
    if let Some(gantry) = &picture.gantry {
        report.say(format!("start gantry painted {} times", gantry.paints));
    }
    report.say(format!("advert cards painted {} times", picture.cards.paints));
    report.say(format!(
        "lowest free in the race: {} B and {} B uncut",
        lowest_free(),
        oag_uncut()
    ));
    let (fullest, size, refused) = gu::list_use();
    report.say(format!(
        "GE list: fullest {fullest} of {size} B, {refused} draws refused"
    ));
    report.say("DONE.".into());
    report.save();
    false
}

/// What is raced, and what the top line calls it.
struct Course {
    /// What is raced; the converted folder's race is [`choice`]'s.
    choice: Choice,
    source: String,
    from_iso: bool,
    label: &'static str,
    power: Power,
    /// The OPTIONS rows, as the menu holds them.
    options: Options,
}

/// The absorb and LeachBeam glows over the disc hulls that wear one now. A pass of its own,
/// after [`Picture::draw`]: added over what is there, so its place among the craft does not
/// show.
#[inline(never)]
fn hull_overlays(
    screen: &mut gu::Gpu,
    picture: &Picture,
    seen_from: (&Session, &Lens),
    flame: &flame::Flame,
) {
    let race = &seen_from.0.field.race;
    for (slot, ship) in race.core.sim.world.ships.iter().enumerate() {
        // Asked first: hardly a craft wears one, and where a hull stands costs more to say.
        let glows = Glow::ALL.map(|which| race.hull_glow(slot, which));
        if glows.iter().all(Option::is_none) {
            continue;
        }
        let at = picture.slots.get(slot).copied().unwrap_or(0);
        let has_wreck = picture.wreck_of(slot).is_some();
        if let CraftModel::Hull = race.craft_model(slot, has_wreck)
            && let Some(hull) = picture.disc_hulls.get(at)
            && hull_in_sight(seen_from, slot)
        {
            hull.draw_overlays_at(screen, hull_place(ship), (race, slot), (glows, flame));
        }
    }
}

/// The boost plume over every craft that shows one, after the hulls so it is tested against
/// their depth. Which craft and at what time are the shared crate's.
#[inline(never)]
fn plumes(
    picture: &mut Picture,
    screen: &mut gu::Gpu,
    seen_from: (&Session, &Lens),
    weight: &mut scene::Weight,
) {
    let race = &seen_from.0.field.race;
    for (slot, ship) in race.core.sim.world.ships.iter().enumerate() {
        if !race.plume_shown(slot) {
            continue;
        }
        let at = picture.slots.get(slot).copied().unwrap_or(0);
        // As on the desktop, the person's own burns where their hull is not drawn too.
        if let Some(plume) = picture.disc_plumes.get_mut(at).and_then(Option::as_mut)
            && craft_in_sight(seen_from, slot, plume.reach())
        {
            plume.animate(race.plume_clock(slot), disc::EVERYWHERE);
            plume.draw_added_at(screen, hull_place(ship), weight);
        }
    }
}

/// Each craft's hull, the wreck it becomes and its boost plume.
type Hulls = (
    Vec<disc::Circuit>,
    Vec<Option<disc::Circuit>>,
    Vec<Option<disc::Circuit>>,
);

/// The hull of each of `crafts`, a team and what its slot wears, in their order.
fn hulls_of(
    source: &str,
    mode: oag_race::Mode,
    crafts: &[(String, SlotWorn)],
    mut say: impl FnMut(String),
) -> Result<Hulls, String> {
    let mut disc = oag_source::title::open_source(source, Vec::new(), Vec::new())
        .map_err(|e| format!("{e:#}"))?;
    // The person's own hull names every craft's plume, as the desktop's does.
    let own = crafts.first().and_then(|(_, worn)| worn.hull.clone());
    let mut plumes = Vec::with_capacity(crafts.len());
    let (hulls, wrecks) = crafts
        .iter()
        .map(|(team, worn)| {
            let model = disc
                .archives
                .read_name(&oag_raceplay::hull_entry(
                    disc.title,
                    mode,
                    team,
                    worn.hull.as_deref(),
                ))
                .map_err(|e| e.to_string())?;
            let mut hull = disc::Circuit::from_vex(&model, true)?;
            if hull.shine_is_weighted() {
                say(format!("{team}: the hull's gloss is weighted by its texture, not drawn"));
            }
            if let Some(skin) = &worn.skin {
                match disc
                    .archives
                    .read_name(skin)
                    .map_err(|e| e.to_string())
                    .and_then(|data| hull.paint(&model, &data))
                {
                    Ok(painted) => say(format!("{skin}: {painted} texture slot(s) repainted")),
                    Err(why) => say(format!("{skin}: {why}, the craft keeps its plain paint")),
                }
            }
            let wreck = n3ds_drive::field::wreck_entry(disc.title, mode, team);
            let wreck = match disc.archives.read_name(&wreck) {
                Ok(model) => disc::Circuit::from_vex(&model, true)
                    .inspect_err(|why| say(format!("{wreck}: {why}, the craft keeps its hull")))
                    .ok(),
                Err(_) => {
                    say(format!(
                        "{wreck}: not on the disc, the craft keeps its hull"
                    ));
                    None
                }
            };
            plumes.push(plume_of(&mut disc, mode, team, own.as_deref(), &mut say));
            Ok((hull, wreck))
        })
        .collect::<Result<Vec<_>, String>>()?
        .into_iter()
        .unzip();
    Ok((hulls, wrecks, plumes))
}

/// `team`'s boost plume off the disc, `None` where the title names none or it does not load.
fn plume_of(
    disc: &mut oag_source::title::Opened,
    mode: oag_race::Mode,
    team: &str,
    own: Option<&str>,
    say: &mut impl FnMut(String),
) -> Option<disc::Circuit> {
    let entries = oag_raceplay::boost_entries(disc.title, mode, team, own);
    let found = entries.iter().find_map(|entry| {
        disc.archives
            .read_name(entry)
            .ok()
            .map(|data| (entry, data))
    });
    let Some((entry, data)) = found else {
        if !entries.is_empty() {
            say(format!("{team}: no boost plume on the disc"));
        }
        return None;
    };
    disc::Circuit::from_vex(&data, false)
        .inspect_err(|why| say(format!("{entry}: {why}, no boost plume")))
        .ok()
}

/// The circuit's vertices to where the Quake's wave has them now.
#[inline(never)]
fn lift_road(picture: &mut Picture, session: &mut Session) {
    let field = &mut session.field;
    picture.disc.lift_road(field.road.lifts(&field.race));
}

/// The second race, from the card's own ISO and with the disc's circuit; its figures go to
/// `result-iso.txt`, so the first race's file is closed and safe whatever happens here.
#[inline(never)]
fn iso_race(recording: &[u8], picture: &mut Picture, power: Power) {
    let mut report = Report::new(c"result-iso.txt");
    report.say(NAME.into());
    report.say(format!("choice: {}", power.name()));
    report.say("race 2 of 2, from the ISO".into());
    report.say(format!(
        "looking for a Wipeout Pulse ISO in {}...",
        iso::FOLDER
    ));
    report.save();
    let found = match iso::recorded(&mut report) {
        Some(found) => found,
        None => {
            report.say("no Wipeout Pulse ISO this program reads: race 2 is skipped.".into());
            report.save();
            return;
        }
    };
    report.save();
    let before = free();
    // The first race's disc circuit is let go before the ISO's is read.
    picture.disc = disc::Circuit::empty();
    picture.release_card();
    let released = free();
    mark_free();
    loaded_step(&mut report, "first race's pictures released");
    let began = now();
    match Field::load(&found, &choice(true)) {
        Ok(field) => drop(field),
        Err(error) => report.stop(&error),
    }
    let loaded = now();
    loaded_step(&mut report, "race data loaded");
    let circuit = gantry::circuit(&found, n3ds_drive::field::TRACK, |line| report.say(line));
    (picture.disc, picture.gantry, picture.cards) = match circuit {
        Ok(loaded) => loaded,
        Err(error) => report.stop(&error),
    };
    let done = now();
    loaded_step(&mut report, "circuit loaded");
    picture.weapons = weapons::Models::disc(&found, &oag_pulse::TITLE, |line| report.say(line));
    loaded_step(&mut report, "weapon models loaded");
    let ordinary: Vec<_> = picture
        .teams
        .iter()
        .map(|t| (t.clone(), SlotWorn::default()))
        .collect();
    (picture.disc_hulls, picture.disc_wrecks, picture.disc_plumes) =
        match hulls_of(&found, oag_race::Mode::SingleRace, &ordinary, |line| {
            report.say(line)
        }) {
            Ok(hulls) => hulls,
            Err(error) => report.stop(&error),
        };
    report.say(format!(
        "{} craft hulls from the ISO in {} ms",
        picture.disc_hulls.len(),
        now().wrapping_sub(done) / 1000
    ));
    let hulls_done = now();
    let after = free();
    report.say(format!(
        "race loaded from the ISO in {} ms, circuit in {} ms",
        loaded.wrapping_sub(began) / 1000,
        done.wrapping_sub(loaded) / 1000
    ));
    report.say(format!(
        "free: {} B before, {} B without the first circuit, {} B with the ISO's ({} B for it)",
        before.1,
        released.1,
        after.1,
        released.1.saturating_sub(after.1)
    ));
    report.say("From the ISO: race data, HUD, shadows, circuit, sky, hulls.".into());
    report.say(format!("lowest free while loading: {} B", lowest_free()));
    report.save();
    check(&mut report, recording, &found);
    report.save();
    let course = Course {
        source: found,
        from_iso: true,
        label: "race 2 of 2, from the ISO",
        choice: choice(true),
        power,
        options: Settings::kept().options,
    };
    let flow = &mut Flow::at(Step::Race);
    let pausing = &mut pause::Pausing::text(flow);
    while race(&mut report, picture, false, &course, pausing) {}
}

/// Writes what went wrong where the person can read it, then ends the program. The build
/// aborts on a panic, and an abort on the PSP is a CPU trap, so the hook leaves first.
fn report_panics() {
    std::panic::set_hook(std::boxed::Box::new(|info| {
        let text = format!("PANIC: {info}\n");
        screen_println!("{}", text);
        // A thread of ours has no working directory, so the whole path.
        let path = format!("{}panic.txt\0", report::folder().unwrap_or(""));
        // SAFETY: the path ends in a nul and the handle is closed.
        unsafe {
            let file = sys::sceIoOpen(
                path.as_ptr(),
                sys::IoOpenFlags::WR_ONLY | sys::IoOpenFlags::CREAT | sys::IoOpenFlags::TRUNC,
                0o777,
            );
            if file.0 >= 0 {
                sys::sceIoWrite(file, text.as_ptr().cast(), text.len());
                sys::sceIoClose(file);
            }
        }
        power::exit_program();
    }));
}

/// The screen before the race: the choice of power, and who drives. CROSS starts by hand;
/// left alone, the autopilot starts with the choice as it stands.
fn choose(power: &mut Power) -> bool {
    screen_println!("UP or DOWN changes the power, CROSS starts:");
    let show = |power: Power| screen_println!("  > {}", power.name());
    show(*power);
    let wait = if quick().0 > 0 { 1 } else { WAIT_FRAMES };
    let mut before = pad().buttons;
    let mut left = wait;
    while left > 0 {
        let held = pad().buttons;
        let down = held - before;
        before = held;
        if down.contains(CtrlButtons::CROSS) {
            return true;
        }
        if down.intersects(CtrlButtons::UP | CtrlButtons::DOWN) {
            *power = power.other();
            show(*power);
            left = wait;
        }
        left -= 1;
        vblank();
    }
    false
}

/// How much less memory a real PSP has free at this program's start than PPSSPP gives it.
const CONSOLE_SHORTFALL: u32 = 5 << 20;

/// `console` in `quick.txt`: takes [`CONSOLE_SHORTFALL`] and never gives it back, so that a
/// run in PPSSPP has the console's memory.
fn hold_console_shortfall(report: &mut Report) {
    // SAFETY: a new block of the user partition, never read.
    let held = unsafe {
        sys::sceKernelAllocPartitionMemory(
            sys::SceSysMemPartitionId::SceKernelPrimaryUserPartition,
            c"short".as_ptr().cast(),
            sys::SceSysMemBlockTypes::Low,
            CONSOLE_SHORTFALL,
            core::ptr::null_mut(),
        )
    };
    report.say(format!(
        "console: {CONSOLE_SHORTFALL} B held from the start (block {})",
        held.0
    ));
}

unsafe extern "Rust" {
    /// Gives the kernel back the allocator's empty chunks (`alloc_impl.rs`).
    pub(crate) safe fn oag_trim_heap();
    /// What the allocator's newest chunk still has to cut (`alloc_impl.rs`).
    safe fn oag_uncut() -> usize;
    /// The allocator's low mark (`alloc_impl.rs`).
    safe static OAG_LOWEST_FREE: core::sync::atomic::AtomicUsize;
}

/// The allocator's last words (`alloc_impl.rs`). Allocates nothing.
#[unsafe(no_mangle)]
fn oag_say_out_of_memory(wanted: usize) {
    screen_println!("OUT OF MEMORY, {wanted} B wanted: see oom.txt. HOME quits.");
}

/// Starts the low mark again from what is free now.
fn mark_free() {
    OAG_LOWEST_FREE.store(free().1, core::sync::atomic::Ordering::Relaxed);
}

/// The least free since [`mark_free`].
fn lowest_free() -> usize {
    OAG_LOWEST_FREE.load(core::sync::atomic::Ordering::Relaxed)
}

/// A step of the second load, on the card before the next one starts.
fn loaded_step(report: &mut Report, step: &str) {
    let (largest, total) = free();
    report.say(format!("{step}; free: largest {largest} total {total} B"));
    report.save();
}

fn run() {
    let found = power::restore_on_leaving();
    mask_float_traps();
    report_panics();
    power::set_clock(Power::Performance.mhz());
    // SAFETY: asks for the stick with the buttons.
    unsafe { sys::sceCtrlSetSamplingMode(CtrlMode::Analog) };
    oag_physics::tick_span::install(micros);
    let mut report = Report::new(c"result.txt");
    report.say(NAME.into());
    // This line is written again once the choice is made.
    let mut power = Settings::kept().power();
    report.say(format!("choice: {}", power.name()));
    report.say(format!("clock found at start: {found} MHz"));
    if words::ON {
        report.say(words::MARK.into());
    }
    test_unlock();
    if has_word("console") {
        hold_console_shortfall(&mut report);
    }
    let start = free();
    report.say(format!(
        "free at start: largest {} total {} B",
        start.0, start.1
    ));
    report.say("loading...".into());
    musicprobe::run_if_asked();
    // The measuring words go straight to the recorded races; a player has the menu.
    if script::attended() || has_word("front") {
        play::menu(&mut report);
    }
    // The recorded races are a test build's: the menu comes back only where it has no game.
    if !words::ON {
        report.stop("Nothing to race.");
    }
    let recording = read(&mut report, c"field.bin");
    let began = now();
    check(&mut report, recording.bytes(), &game_path());
    report.say(format!(
        "checked in {} ms",
        now().wrapping_sub(began) / 1000
    ));
    report.save();
    let (mut tried, mut differ) = (0, 0);
    if script::attended() {
        (tried, differ) = rows::square_roots(f32::MIN_POSITIVE.to_bits()..f32::INFINITY.to_bits());
    }
    report.say(format!(
        "sqrt.s against the exact root: {differ} of {tried} differ"
    ));

    let before = (now(), free());
    let teams = match Field::load(&game_path(), &choice(true)) {
        Ok(field) => field.teams,
        Err(error) => report.stop(&error),
    };
    report.say(format!(
        "{} opened and a race loaded in {} ms; free {} B less",
        game_path(),
        now().wrapping_sub(before.0) / 1000,
        before.1.1.saturating_sub(free().1)
    ));
    report.save();
    let mut picture = Picture::load(&mut report, &teams);
    let loaded = free();
    report.say(format!(
        "pictures loaded; free: largest {} total {} B",
        loaded.0, loaded.1
    ));
    report.say(format!("teams {}", teams.join(" ")));
    report.say("X go  O brake  L/R airbrake  stick steer  TRIANGLE look back".into());
    report.say("CROSS drives by hand; otherwise the autopilot starts in 15 s.".into());
    report.say("START pauses (QUIT there writes the figures); SELECT changes the view.".into());
    report.save();
    let manual = choose(&mut power);
    let mut kept = Settings::kept();
    kept.set_power(power);
    kept.keep();
    report.lines[1] = format!("choice: {}", power.name());
    let course = Course {
        source: game_path(),
        from_iso: false,
        label: "race 1 of 2",
        choice: choice(true),
        power,
        options: Settings::kept().options,
    };
    // `iso` in `quick.txt` starts at the second race, for an emulator run within its time.
    let flow = &mut Flow::at(Step::Race);
    let pausing = &mut pause::Pausing::text(flow);
    while !has_word("iso") && race(&mut report, &mut picture, manual, &course, pausing) {
        report.say("SELECT: again".into());
    }
    // The race from the ISO lets the first one's pictures go, and the console has no room to
    // load them a second time: from here SELECT races the ISO again.
    loop {
        iso_race(recording.bytes(), &mut picture, power);
        screen_println!("DONE. SELECT races again, HOME quits.");
        let mut held = pad().buttons;
        loop {
            vblank();
            let next = pad().buttons;
            if (next - held).contains(CtrlButtons::SELECT) {
                break;
            }
            held = next;
        }
    }
}

fn psp_main() {}

#[unsafe(no_mangle)]
extern "C" fn main(length: isize, started_by: *const *const u8) -> isize {
    if let Ok(length) = usize::try_from(length)
        && !started_by.is_null()
    {
        // SAFETY: the firmware hands `length` bytes of the path the program was started by,
        // through both `module_start` and `std`, in the second argument's place.
        report::set_folder(unsafe { core::slice::from_raw_parts(started_by.cast(), length) });
    }
    remote::start();
    psp_main();
    run();
    0
}

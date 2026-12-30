//! A test build's trials for the block-shaped holes in the turning ship, run only with the
//! test file `holes`: the ways of drawing the ship over its page take turns, each named on the
//! lower screen. ZL takes a burst of pictures of every way, with the right eye's top
//! screen where both are shown. The file's words `pin=<A..D>` hold
//! one way and `pose=<seconds>` stops the turn, to compare pictures in an emulator.

use std::cell::RefCell;

use n3ds_drive::words::ROMFS;

use crate::gpu::{self, Linear, Vertex};
use crate::link::Link;

const NAMES: [&str; 6] = [
    "A as now",
    "B framebuffer flush and invalidate",
    "C depth cleared by a draw",
    "D depth test off (to diagnose, not a cure)",
    "E memory fills one at a time",
    "F a command list for each eye",
];
/// How long a way stays up before the next.
const SECONDS: u64 = 6;
/// Pictures of each way in a burst, and the frames from one to the next.
const SHOTS: u32 = 3;
const APART: u32 = 8;

struct Trials {
    way: usize,
    pin: Option<usize>,
    pose: Option<f32>,
    since: u64,
    /// Pictures the burst has still to take, the whole of it.
    left: u32,
    wait: u32,
    /// Whether a ship was drawn since the last [`frame`].
    drawn: bool,
    /// Each way's GPU milliseconds, summed, and the frames summed.
    gpu: [(f32, u32); NAMES.len()],
    /// Frames since the way changed or the lower screen was written.
    frames: u32,
    said: u32,
    /// A square over the whole screen, and its two triangles.
    square: Linear,
    indices: Linear,
}

thread_local! {
    static TRIALS: RefCell<Option<Option<Trials>>> = const { RefCell::new(None) };
}

fn with<T>(run: impl FnOnce(&mut Trials) -> T) -> Option<T> {
    TRIALS.with(|trials| {
        let mut trials = trials.borrow_mut();
        trials.get_or_insert_with(open).as_mut().map(run)
    })
}

fn open() -> Option<Trials> {
    let words = ROMFS.read("holes")?;
    let pin = words.split_whitespace().find_map(|word| {
        let letter = word.strip_prefix("pin=")?;
        NAMES.iter().position(|name| name.starts_with(letter))
    });
    let pose = words
        .split_whitespace()
        .find_map(|word| word.strip_prefix("pose=")?.parse().ok());
    let square: Vec<u8> = [[0.0, 0.0], [400.0, 0.0], [0.0, 240.0], [400.0, 240.0]]
        .into_iter()
        .flat_map(|[x, y]: [f32; 2]| {
            let vertex = Vertex {
                at: [x, y, 0.0],
                uv: [0.0; 2],
                paint: [0; 4],
            };
            let words = vertex.at.into_iter().chain(vertex.uv);
            words.flat_map(f32::to_le_bytes).chain(vertex.paint)
        })
        .collect();
    let indices: Vec<u8> = [0_u16, 1, 2, 2, 1, 3]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    Some(Trials {
        way: pin.unwrap_or(0),
        pin,
        pose,
        since: now(),
        left: 0,
        wait: 0,
        drawn: false,
        gpu: [(0.0, 0); NAMES.len()],
        frames: 0,
        said: 0,
        square: Linear::copy_of(&square)?,
        indices: Linear::copy_of(&indices)?,
    })
}

/// Before the ship's first draw in an eye.
pub fn before(screen: &mut gpu::Gpu) {
    with(|trials| {
        trials.drawn = true;
        match trials.way {
            1 => screen.drop_framebuffer_cache(),
            2 => screen.clear_depth(&trials.square, &trials.indices),
            3 => screen.flat(true),
            _ => {}
        }
    });
}

/// After the ship's last draw in an eye.
pub fn after(screen: &mut gpu::Gpu) {
    with(|trials| {
        if trials.way == 3 {
            screen.flat(false);
        }
    });
}

/// The seconds the ship has turned, where the test file stops it.
pub fn pose() -> Option<f32> {
    with(|trials| trials.pose).flatten()
}

/// What the frame's figures are of, to end their line with.
pub fn name() -> String {
    with(|trials| format!(" holes {}", NAMES[trials.way])).unwrap_or_default()
}

/// Once a picture, after it was handed to the GPU: takes the burst's pictures and chooses the
/// next picture's way. `burst` asks for one, `gpu_ms` is what the GPU took over the last
/// picture it finished, `left` says a page was taken or left, which starts the means over.
/// True where the way changed.
pub fn frame(screen: &mut gpu::Gpu, link: &mut Link, burst: bool, left: bool, gpu_ms: f32) -> bool {
    let shown = with(|trials| trials.drawn) == Some(true);
    let changed = step(screen, link, burst, left, gpu_ms);
    // The next picture's way inside the GPU's queue, on the page with the ship only.
    let way = with(|trials| trials.way).filter(|_| shown && !left);
    screen.trial(way == Some(4), way == Some(5));
    changed
}

fn step(screen: &mut gpu::Gpu, link: &mut Link, burst: bool, left: bool, gpu_ms: f32) -> bool {
    with(|trials| {
        if !std::mem::take(&mut trials.drawn) {
            trials.since = now();
            return false;
        }
        if left {
            (trials.gpu, trials.frames) = ([(0.0, 0); NAMES.len()], 0);
            say(trials);
        }
        // The first figures after a change are the way before's.
        trials.frames += 1;
        if trials.frames > 2 {
            let (sum, count) = &mut trials.gpu[trials.way];
            (*sum, *count) = (*sum + gpu_ms, *count + 1);
        }
        if trials.said == 0 || trials.frames.is_multiple_of(60) {
            say(trials);
        }
        if burst && trials.left == 0 {
            trials.left = SHOTS * NAMES.len() as u32;
            trials.wait = APART;
            link.line("holes: burst begins");
            return set(trials, trials.pin.unwrap_or(0));
        }
        if trials.left > 0 {
            trials.wait -= 1;
            if trials.wait > 0 {
                return false;
            }
            trials.wait = APART;
            trials.left -= 1;
            screen.settle();
            link.line(&format!("holes: picture of {}", NAMES[trials.way]));
            link.shot_of(if screen.both() {
                ctru_sys::GFX_RIGHT
            } else {
                ctru_sys::GFX_LEFT
            });
            if trials.left == 0 {
                link.line("holes: burst done");
                link.save();
                trials.since = now();
                return false;
            }
            let done = SHOTS * NAMES.len() as u32 - trials.left;
            let way = trials.pin.unwrap_or((done / SHOTS) as usize);
            return set(trials, way);
        }
        let past = (now() - trials.since) / u64::from(ctru_sys::SYSCLOCK_ARM11);
        if trials.pin.is_some() || past < SECONDS {
            return false;
        }
        set(trials, (trials.way + 1) % NAMES.len())
    })
    .unwrap_or(false)
}

fn set(trials: &mut Trials, way: usize) -> bool {
    trials.since = now();
    let changed = way != trials.way;
    trials.way = way;
    if changed {
        trials.frames = 0;
        say(trials);
    }
    changed
}

fn say(trials: &mut Trials) {
    trials.said += 1;
    println!(
        "\x1b[2J\x1b[H\n HOLES TEST\n\n now: {}\n",
        NAMES[trials.way]
    );
    println!(" GPU ms of the page, mean:");
    for (name, (sum, count)) in NAMES.iter().zip(trials.gpu) {
        let letter = &name[..1];
        match count {
            0 => println!("   {letter}  -"),
            _ => println!("   {letter}  {:.2}  ({count} frames)", sum / count as f32),
        }
    }
    println!("\n ZL: take the pictures");
}

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

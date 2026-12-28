//! The sound cost test: 8, 16 and 24 looping voices of the Pulse banks, mixed by the engine's
//! own mixer and then played on the DSP's own channels, with what each costs. The figures go
//! to the screen, `sdmc:/oag-n3ds/soundtest.txt` and the PC, and `DONE` is the last line. The
//! master volume is zero throughout, so nothing is heard.

use n3ds_sys as _;
use std::sync::Arc;

use ctru::prelude::*;
use n3ds_drive::sound::{RATE, pcm16};
use n3ds_drive::soundtest::{self, Level};
use oag_audio::{Bus, Mixer, Play, Sound, spatial};

mod home;
#[allow(dead_code)]
mod link;
#[allow(dead_code)]
mod machine;

const REPORT: &str = "sdmc:/oag-n3ds/soundtest.txt";
const VOICES: [usize; 3] = [8, 16, 24];
/// The ticks of one case: ten seconds.
const TICKS: u32 = 600;
/// A sixtieth of a second, in nanoseconds.
const TICK_NS: i64 = 16_666_667;

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

fn us(counts: u64) -> f64 {
    counts as f64 * 1e6 / f64::from(ctru_sys::SYSCLOCK_ARM11)
}

/// The sum and the worst of one cost over the ticks of a case.
#[derive(Default)]
struct Cost {
    total: f64,
    worst: f64,
    ticks: u32,
}

impl Cost {
    fn add(&mut self, us: f64) {
        self.total += us;
        self.worst = self.worst.max(us);
        self.ticks += 1;
    }

    fn line(&self) -> String {
        format!(
            "{:.3} ms a tick, worst {:.3}",
            self.total / f64::from(self.ticks.max(1)) / 1e3,
            self.worst / 1e3
        )
    }
}

/// The engine's mixer with `count` voices, on the calling thread.
struct Ours {
    voices: Vec<Arc<Sound>>,
    count: usize,
    core: i32,
}

/// What [`Ours`] measured: the voice updates and the mix.
struct Measured {
    updates: Cost,
    mix: Cost,
    core: i32,
}

impl Ours {
    fn run(&self) -> Measured {
        let mut mixer = Mixer::new(RATE);
        mixer.grow_pool(self.count);
        let ids: Vec<_> = (0..self.count)
            .map(|voice| {
                let sound = Arc::clone(&self.voices[voice % self.voices.len()]);
                let level = soundtest::level(voice, self.count, 0);
                mixer.play(Play {
                    gain: level.gain,
                    pitch: level.pitch,
                    pan: Some(level.pan),
                    ..Play::looping(sound, Bus::Sfx)
                })
            })
            .collect();
        let mut measured = Measured {
            updates: Cost::default(),
            mix: Cost::default(),
            core: self.core,
        };
        let mut rendered = Vec::with_capacity(1024);
        let mut out = Vec::with_capacity(1024);
        for tick in 0..TICKS {
            let began = now();
            for (voice, id) in ids.iter().enumerate() {
                let Some(id) = *id else { continue };
                let level = soundtest::level(voice, self.count, tick);
                mixer.set_pitch(id, level.pitch);
                mixer.set_gain(id, level.gain);
                mixer.set_pan(id, Some(level.pan));
            }
            let updated = now();
            rendered.clear();
            mixer.render_tick(60, &mut rendered);
            out.clear();
            out.extend(rendered.iter().map(|&sample| pcm16(sample)));
            measured.updates.add(us(updated - began));
            measured.mix.add(us(now() - updated));
            std::hint::black_box(&out);
        }
        measured
    }
}

unsafe extern "C" fn on_core(job: *mut core::ffi::c_void) {
    // SAFETY: `ours` passes a live pair and joins the thread before it reads it.
    let job = unsafe { &mut *job.cast::<(Ours, Option<Measured>)>() };
    job.1 = Some(job.0.run());
}

/// Runs the mixer on the second application core, as a race's sound does.
fn ours(voices: &[Arc<Sound>], count: usize) -> Measured {
    let mut job = (
        Ours {
            voices: voices.to_vec(),
            count,
            core: if machine::is_new() { 2 } else { 1 },
        },
        None,
    );
    if job.0.core == 1 {
        // SAFETY: asks for a share of the system core; refused on a console that cannot.
        let _ = unsafe { ctru_sys::APT_SetAppCpuTimeLimit(30) };
    }
    let core = job.0.core;
    // SAFETY: the entry gets a pointer that outlives the thread, which is joined below.
    let thread = unsafe {
        ctru_sys::threadCreate(
            Some(on_core),
            (&raw mut job).cast(),
            64 * 1024,
            0x18,
            core,
            false,
        )
    };
    if thread.is_null() {
        // No thread on that core: the figures are the first core's.
        job.0.core = 0;
        return job.0.run();
    }
    // SAFETY: the thread was created joinable and is joined once.
    unsafe {
        let _ = ctru_sys::threadJoin(thread, u64::MAX);
        ctru_sys::threadFree(thread);
    }
    job.1.unwrap_or_else(|| job.0.run())
}

/// One sound as the DSP reads it: PCM16 in linear memory.
struct Held {
    data: *mut i16,
    frames: u32,
}

impl Held {
    fn new(sound: &Sound) -> Option<Self> {
        let samples = sound.samples();
        // SAFETY: allocates that many samples; freed in `Drop`.
        let data = unsafe { ctru_sys::linearAlloc(samples.len() * 2) }.cast::<i16>();
        if data.is_null() {
            return None;
        }
        // SAFETY: the block holds `samples.len()` samples and overlaps nothing.
        unsafe {
            std::ptr::copy_nonoverlapping(samples.as_ptr(), data, samples.len());
            let _ = ctru_sys::DSP_FlushDataCache(data.cast(), (samples.len() * 2) as u32);
        }
        Some(Self {
            data,
            frames: sound.frames() as u32,
        })
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: from `linearAlloc`; the channels that read it are reset before this.
        unsafe { ctru_sys::linearFree(self.data.cast()) };
    }
}

fn set(channel: i32, sound: &Sound, level: Level) {
    let [left, right] = spatial::pan_gains(level.pan);
    let mut mix = [0.0_f32; 12];
    mix[0] = left * level.gain;
    mix[1] = right * level.gain;
    // SAFETY: the DSP is open; `mix` is the twelve values the call reads.
    unsafe {
        ctru_sys::ndspChnSetRate(channel, sound.sample_rate() as f32 * level.pitch);
        ctru_sys::ndspChnSetMix(channel, mix.as_mut_ptr());
    }
}

/// The time of a fixed loop on the calling core, the mean of 20. What `ndsp`'s own thread takes
/// of that core to feed the DSP shows as the loop taking longer.
fn busy_ms() -> f64 {
    (0..20).map(|_| machine::loop_ms()).sum::<f64>() / 20.0
}

/// What the loop's `ms` over its `idle` time is of a tick's sixtieth of a second.
fn stolen(ms: f64, idle: f64) -> f64 {
    (ms - idle) / ms * 1e3 / 60.0
}

/// `count` of the DSP's channels for [`TICKS`] ticks, and what this side spent on them.
fn channels(voices: &[Arc<Sound>], held: &[Held], count: usize, idle: f64) -> String {
    let count_i = count as i32;
    let mut buffers: Vec<ctru_sys::ndspWaveBuf> = (0..count)
        .map(|voice| {
            let held = &held[voice % held.len()];
            // SAFETY: a zeroed wave buffer is an empty one.
            let mut buffer: ctru_sys::ndspWaveBuf = unsafe { std::mem::zeroed() };
            buffer.__bindgen_anon_1.data_vaddr = held.data.cast_const().cast();
            buffer.nsamples = held.frames;
            buffer.looping = true;
            buffer
        })
        .collect();
    for (voice, buffer) in buffers.iter_mut().enumerate() {
        let channel = voice as i32;
        let sound = &voices[voice % voices.len()];
        // SAFETY: the channel exists, and its buffer stays where it is until the reset below.
        unsafe {
            ctru_sys::ndspChnReset(channel);
            ctru_sys::ndspChnSetFormat(channel, ctru_sys::NDSP_FORMAT_MONO_PCM16 as u16);
            ctru_sys::ndspChnSetInterp(channel, ctru_sys::NDSP_INTERP_LINEAR);
        }
        set(channel, sound, soundtest::level(voice, count, 0));
        // SAFETY: as above.
        unsafe { ctru_sys::ndspChnWaveBufAdd(channel, buffer) };
    }
    // SAFETY: reads the DSP's count of frames it did not finish in time.
    let dropped = unsafe { ctru_sys::ndspGetDroppedFrames() };
    let mut updates = Cost::default();
    let mut playing = 0;
    for tick in 0..TICKS {
        let began = now();
        for voice in 0..count {
            set(
                voice as i32,
                &voices[voice % voices.len()],
                soundtest::level(voice, count, tick),
            );
        }
        updates.add(us(now() - began));
        if tick == 60 {
            playing = (0..count_i)
                // SAFETY: reads one channel's state.
                .filter(|&channel| unsafe { ctru_sys::ndspChnIsPlaying(channel) })
                .count();
        }
        // SAFETY: a sleep on the calling thread.
        unsafe { ctru_sys::svcSleepThread(TICK_NS) };
    }
    let playing_ms = busy_ms();
    // SAFETY: as above.
    let dropped = unsafe { ctru_sys::ndspGetDroppedFrames() } - dropped;
    for channel in 0..count_i {
        // SAFETY: stops the channel; its buffer is not read after this returns.
        unsafe { ctru_sys::ndspChnReset(channel) };
    }
    format!(
        "DSP {count:2} channels: our calls {}; this core lost {:.3} ms a tick to feeding the DSP; \
         {playing} playing after 1 s, {dropped} DSP frames dropped",
        updates.line(),
        stolen(playing_ms, idle)
    )
}

fn run(say: &mut dyn FnMut(String)) -> Result<(), String> {
    let began = now();
    let voices = soundtest::loops("disc")?;
    say(format!(
        "{} looping waveforms of the banks, read in {:.0} ms; {TICKS} ticks a case",
        voices.len(),
        us(now() - began) / 1e3
    ));
    for count in VOICES {
        let measured = ours(&voices, count);
        say(format!(
            "ours {count:2} voices, core {}: mix {}; voice updates {}",
            measured.core,
            measured.mix.line(),
            measured.updates.line()
        ));
    }
    let idle = busy_ms();
    say(format!("fixed loop with no sound: {idle:.2} ms"));
    // SAFETY: opens the DSP; closed below.
    let result = unsafe { ctru_sys::ndspInit() };
    if result != 0 {
        say(format!(
            "DSP cannot be opened ({:#x}): no channel figures",
            result as u32
        ));
        return Ok(());
    }
    // SAFETY: the DSP is open; nothing is to be heard.
    unsafe {
        ctru_sys::ndspSetMasterVol(0.0);
        ctru_sys::ndspSetOutputMode(ctru_sys::NDSP_OUTPUT_STEREO);
    }
    let held: Option<Vec<Held>> = voices.iter().map(|sound| Held::new(sound)).collect();
    if let Some(held) = held {
        say(format!(
            "linear memory for the waveforms: {:.2} MB",
            held.iter()
                .map(|one| f64::from(one.frames) * 2.0)
                .sum::<f64>()
                / 1_048_576.0
        ));
        let open = busy_ms();
        say(format!(
            "DSP open, nothing playing: this core lost {:.3} ms a tick",
            stolen(open, idle)
        ));
        for count in VOICES {
            say(channels(&voices, &held, count, idle));
        }
    } else {
        say("no linear memory for the waveforms".to_owned());
    }
    // SAFETY: the channels are reset.
    unsafe { ctru_sys::ndspExit() };
    Ok(())
}

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.top_screen.borrow_mut());
    machine::set_fast(true);
    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    // SAFETY: mounts the `.3dsx`'s own file system; the name is static.
    unsafe {
        let _ = ctru_sys::romfsMountSelf(c"romfs".as_ptr());
    };
    let root = if std::fs::metadata("romfs:/version").is_ok() {
        "romfs:/"
    } else {
        "sdmc:/oag-n3ds/"
    };
    std::env::set_current_dir(root).ok();
    let mut link = link::Link::open();
    let mut report = String::new();
    let mut say = |line: String| {
        println!("{line}");
        link.line(&line);
        report.push_str(&line);
        report.push('\n');
        std::fs::write(REPORT, &report).ok();
        gfx.wait_for_vblank();
    };
    say(format!(
        "== soundtest {} == New 3DS: {}",
        option_env!("OAG_VERSION").unwrap_or("unknown"),
        machine::is_new()
    ));
    if let Err(why) = run(&mut say) {
        say(why);
    }
    say("DONE".to_owned());
    link.close();
    println!("START quits");
    while apt.main_loop() {
        hid.scan_input();
        if hid.keys_down().contains(KeyPad::START) {
            break;
        }
        gfx.wait_for_vblank();
    }
}

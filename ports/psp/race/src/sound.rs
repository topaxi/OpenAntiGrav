//! The race's effect sounds on the PSP's `sceSas`: `n3ds_drive::sound` decides what plays,
//! and a thread ahead of the race keys the voices with the banks' own PS-ADPCM and hands
//! the mix to `sceAudio` (`docs/formats/psp-audio.md`, "The PSP's sound chip").
//!
//! The thread allocates and frees nothing, because the port's allocator serves one thread.
//! It gets plain numbers through a ring, and the race thread owns every waveform it names.

use oag_raceplay::front::options::Volumes;
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

use n3ds_drive::sound::Sound;
use n3ds_drive::voices::Command;
use oag_audio::Listener;
use psp::sys;

use crate::{Choice, Field, mask_float_traps, now};

const VOICES: usize = 32;
/// Samples a `sceSas` call mixes; `sceAudio` wants a multiple of 64.
const GRAIN: usize = 768;
const RING: usize = 512;
/// Fully on, for `sceAudio`.
const OUTPUT_VOLUME: i32 = 0x8000;
/// The simple envelope's words: an immediate attack to full, held until the key is released.
const ADSR: (i32, i32) = (0x000f, 0x1fc0);

#[derive(Clone, Copy)]
enum Msg {
    Start {
        voice: u8,
        data: *const u8,
        len: u32,
        pitch: u16,
        level: [u16; 2],
        looping: bool,
        delay: u32,
    },
    Set {
        voice: u8,
        pitch: u16,
        level: [u16; 2],
    },
    Stop {
        voice: u8,
    },
    Hold {
        voice: u8,
        held: bool,
    },
    Silence,
}

struct Ring {
    slots: [UnsafeCell<Msg>; RING],
    /// Next to read, the sound thread's.
    head: AtomicUsize,
    /// Next to write, the race thread's.
    tail: AtomicUsize,
}

// SAFETY: one thread writes a slot before it publishes it through `tail`, and one reads it
// before it gives it back through `head`.
unsafe impl Sync for Ring {}

static RING_OF: Ring = Ring {
    slots: [const { UnsafeCell::new(Msg::Silence) }; RING],
    head: AtomicUsize::new(0),
    tail: AtomicUsize::new(0),
};

/// What the thread measured since the race began.
struct Figures {
    grains: AtomicU32,
    sas_us: AtomicU32,
    sas_worst_us: AtomicU32,
    voices: AtomicU32,
    voices_worst: AtomicU32,
    late: AtomicU32,
    errors: AtomicU32,
    last_error: AtomicU32,
    /// Silences carried out, for the race thread to wait on.
    silenced: AtomicU32,
    /// The loudest sample handed out in each [`SPAN`] of grains.
    loudest: [AtomicU32; SPANS],
}

/// Grains to a figure of loudness, about 4.5 s, and the figures kept.
const SPAN: u32 = 256;
const SPANS: usize = 40;

/// The loudest of a few of `samples`, read past the cache, as the output reads them.
fn loudest(samples: *const i16) -> u32 {
    let raw = (samples as usize | 0x4000_0000) as *const i16;
    (0..GRAIN * 2)
        .step_by(17)
        // SAFETY: the grain just mixed, at its uncached address.
        .map(|at| u32::from(unsafe { raw.add(at).read_volatile() }.unsigned_abs()))
        .max()
        .unwrap_or(0)
}

static FIGURES: Figures = Figures {
    grains: AtomicU32::new(0),
    sas_us: AtomicU32::new(0),
    sas_worst_us: AtomicU32::new(0),
    voices: AtomicU32::new(0),
    voices_worst: AtomicU32::new(0),
    late: AtomicU32::new(0),
    errors: AtomicU32::new(0),
    last_error: AtomicU32::new(0),
    silenced: AtomicU32::new(0),
    loudest: [const { AtomicU32::new(0) }; SPANS],
};

static STARTED: AtomicBool = AtomicBool::new(false);

#[repr(align(64))]
struct Aligned<const N: usize>([u8; N]);

static mut CORE: Aligned<{ 256 * 64 }> = Aligned([0; 256 * 64]);
static mut OUT: [Aligned<{ GRAIN * 4 }>; 2] = [Aligned([0; GRAIN * 4]), Aligned([0; GRAIN * 4])];

fn push(message: Msg) -> bool {
    let tail = RING_OF.tail.load(Ordering::Relaxed);
    if tail.wrapping_sub(RING_OF.head.load(Ordering::Acquire)) >= RING {
        return false;
    }
    // SAFETY: the slot is the writer's until `tail` moves past it.
    unsafe { *RING_OF.slots[tail % RING].get() = message };
    RING_OF.tail.store(tail.wrapping_add(1), Ordering::Release);
    true
}

fn pop() -> Option<Msg> {
    let head = RING_OF.head.load(Ordering::Relaxed);
    if head == RING_OF.tail.load(Ordering::Acquire) {
        return None;
    }
    // SAFETY: the slot is the reader's until `head` moves past it.
    let message = unsafe { *RING_OF.slots[head % RING].get() };
    RING_OF.head.store(head.wrapping_add(1), Ordering::Release);
    Some(message)
}

/// The voices as the thread holds them.
struct Keys {
    core: *mut c_void,
    /// Bits of the voices keyed on and not released.
    on: u32,
    /// Samples until a voice is keyed on, where it waits.
    waiting: [Option<u32>; VOICES],
    held: u32,
}

impl Keys {
    fn counted(&self, code: i32) {
        if code < 0 {
            FIGURES.errors.fetch_add(1, Ordering::Relaxed);
            FIGURES.last_error.store(code as u32, Ordering::Relaxed);
        }
    }

    fn release(&mut self, voice: usize) {
        self.waiting[voice] = None;
        if self.on & (1 << voice) != 0 {
            // A one-shot that has run out refuses the release, which changes nothing.
            // SAFETY: the core outlives the thread.
            unsafe { sys::__sceSasSetKeyOff(self.core, voice as i32) };
            self.on &= !(1 << voice);
        }
    }

    fn key_on(&mut self, voice: usize) {
        self.waiting[voice] = None;
        // SAFETY: the core outlives the thread.
        let code = unsafe { sys::__sceSasSetKeyOn(self.core, voice as i32) };
        self.counted(code);
        self.on |= 1 << voice;
    }

    fn apply(&mut self, message: Msg) {
        let core = self.core;
        match message {
            Msg::Start {
                voice,
                data,
                len,
                pitch,
                level,
                looping,
                delay,
            } => {
                let voice = usize::from(voice);
                self.release(voice);
                self.held &= !(1 << voice);
                let index = voice as i32;
                // SAFETY: the race thread keeps the waveform until the voice is silenced,
                // and wrote it out of the cache before it named it.
                unsafe {
                    self.counted(sys::__sceSasSetVoice(
                        core,
                        index,
                        data,
                        len as i32,
                        i32::from(looping),
                    ));
                    self.counted(sys::__sceSasSetSimpleADSR(core, index, ADSR.0, ADSR.1));
                    self.set(voice, pitch, level);
                }
                if delay < GRAIN as u32 {
                    self.key_on(voice);
                } else {
                    self.waiting[voice] = Some(delay);
                }
            }
            Msg::Set {
                voice,
                pitch,
                level,
            } => self.set(usize::from(voice), pitch, level),
            Msg::Stop { voice } => self.release(usize::from(voice)),
            Msg::Hold { voice, held } => {
                let bit = 1 << voice;
                self.held = if held {
                    self.held | bit
                } else {
                    self.held & !bit
                };
            }
            Msg::Silence => {
                for voice in 0..VOICES {
                    self.release(voice);
                }
                self.held = 0;
                FIGURES.silenced.fetch_add(1, Ordering::Release);
            }
        }
    }

    fn set(&mut self, voice: usize, pitch: u16, level: [u16; 2]) {
        let index = voice as i32;
        let [left, right] = level.map(i32::from);
        // SAFETY: the core outlives the thread.
        unsafe {
            self.counted(sys::__sceSasSetPitch(self.core, index, i32::from(pitch)));
            self.counted(sys::__sceSasSetVolume(self.core, index, left, right, 0, 0));
        }
    }

    fn count_down(&mut self) {
        for voice in 0..VOICES {
            let Some(left) = self.waiting[voice] else {
                continue;
            };
            if self.held & (1 << voice) != 0 {
                continue;
            }
            if left < GRAIN as u32 {
                self.key_on(voice);
            } else {
                self.waiting[voice] = Some(left - GRAIN as u32);
            }
        }
    }
}

unsafe extern "C" fn play(_: usize, argument: *mut c_void) -> i32 {
    mask_float_traps();
    // SAFETY: the starter passes the channel by value.
    let channel = unsafe { *argument.cast::<i32>() };
    // The two buffers are this thread's alone.
    let core = (&raw mut CORE).cast::<c_void>();
    let out = (&raw mut OUT).cast::<Aligned<{ GRAIN * 4 }>>();
    let mut keys = Keys {
        core,
        on: 0,
        waiting: [None; VOICES],
        held: 0,
    };
    let mut buffer = 0;
    let mut first = true;
    loop {
        while let Some(message) = pop() {
            keys.apply(message);
        }
        keys.count_down();
        // SAFETY: the core and the buffer are this thread's.
        let samples = unsafe { out.add(buffer) }.cast::<i16>();
        let began = now();
        // SAFETY: as above; the buffer holds a grain of stereo samples.
        let code = unsafe { sys::__sceSasCore(keys.core, samples) };
        let took = now().wrapping_sub(began);
        keys.counted(code);
        // SAFETY: as above.
        let ended = unsafe { sys::__sceSasGetEndFlag(keys.core) } as u32;
        let alive = (keys.on & !ended).count_ones();
        let grain = FIGURES.grains.fetch_add(1, Ordering::Relaxed);
        if let Some(span) = FIGURES.loudest.get((grain / SPAN) as usize) {
            span.fetch_max(loudest(samples), Ordering::Relaxed);
        }
        FIGURES.sas_us.fetch_add(took, Ordering::Relaxed);
        FIGURES.sas_worst_us.fetch_max(took, Ordering::Relaxed);
        FIGURES.voices.fetch_add(alive, Ordering::Relaxed);
        FIGURES.voices_worst.fetch_max(alive, Ordering::Relaxed);
        // SAFETY: the channel was reserved before the thread started.
        if !first && unsafe { sys::sceAudioGetChannelRestLen(channel) } == 0 {
            FIGURES.late.fetch_add(1, Ordering::Relaxed);
        }
        first = false;
        // SAFETY: the buffer is not written again until the next but one call has returned.
        unsafe {
            sys::sceAudioOutputPannedBlocking(
                channel,
                OUTPUT_VOLUME,
                OUTPUT_VOLUME,
                samples.cast(),
            );
        }
        buffer ^= 1;
    }
}

/// Loads the chip, takes a channel and starts the thread, once a program.
fn start_thread() -> Result<(), String> {
    if STARTED.load(Ordering::Relaxed) {
        return Ok(());
    }
    // SAFETY: loads the firmware's mixer and sets it up with a core of its own.
    unsafe {
        let loaded = sys::sceUtilityLoadModule(sys::Module::AvSascore);
        if loaded < 0 {
            return Err(format!("sceSas module {loaded:#x}"));
        }
        let code = sys::__sceSasInit(
            (&raw mut CORE).cast(),
            GRAIN as i32,
            VOICES as i32,
            0,
            44_100,
        );
        if code < 0 {
            return Err(format!("sceSas init {code:#x}"));
        }
        let channel = sys::sceAudioChReserve(
            sys::AUDIO_NEXT_CHANNEL,
            GRAIN as i32,
            sys::AudioFormat::Stereo,
        );
        if channel < 0 {
            return Err(format!("no audio channel {channel:#x}"));
        }
        let thread = sys::sceKernelCreateThread(
            c"oag_sound".as_ptr().cast(),
            play,
            // Ahead of the race: a grain is mixed when the output asks for it.
            16,
            0x4000,
            sys::ThreadAttributes::empty(),
            core::ptr::null_mut(),
        );
        if thread.0 < 0 {
            return Err(format!("no sound thread {:#x}", thread.0));
        }
        let mut argument = channel;
        sys::sceKernelStartThread(thread, size_of::<i32>(), (&raw mut argument).cast());
    }
    STARTED.store(true, Ordering::Relaxed);
    Ok(())
}

/// The race thread's side of one race's sound.
pub(crate) struct Player {
    sound: Sound,
    commands: Vec<Command>,
    /// Every waveform named to the thread, kept until it has been silenced.
    kept: Vec<Arc<oag_audio::Sound>>,
    paused: bool,
    /// Starts whose waveform was not the bank's compressed bytes, and messages the ring
    /// had no room for.
    skipped: u32,
    dropped: u32,
    ticks: u32,
    /// The race thread's share: all of a tick's sound, and the mixer's part of it.
    tick_us: u64,
    tick_worst_us: u32,
    /// The worst tick: its number in the race, its cue logic, the telling of the chip and
    /// its mixer.
    worst: (u32, u32, u32, u32),
    mixer_us: u64,
    mixer_worst_us: u32,
    /// Cues the loader could not read.
    missing: usize,
    /// Every key-on, for the comparison with a PC's.
    keys: Option<Vec<String>>,
}

impl Player {
    /// # Errors
    ///
    /// The firmware's mixer, a channel or the thread is not to be had.
    #[inline(never)]
    pub(crate) fn new(log_keys: bool) -> Result<Self, String> {
        start_thread()?;
        let mut sound = Sound::compressed();
        if log_keys {
            sound.log_keys();
        }
        Ok(Self {
            sound,
            commands: Vec::with_capacity(64),
            kept: Vec::with_capacity(64),
            paused: false,
            skipped: 0,
            dropped: 0,
            ticks: 0,
            tick_us: 0,
            tick_worst_us: 0,
            worst: (0, 0, 0, 0),
            mixer_us: 0,
            mixer_worst_us: 0,
            missing: 0,
            keys: log_keys.then(Vec::new),
        })
    }

    /// Loads the banks of `field`'s race and clears the figures. The loader's lines, on the
    /// first load of a race.
    ///
    /// # Errors
    ///
    /// The source does not open or lacks the circuit.
    #[inline(never)]
    pub(crate) fn set_mix(&mut self, volumes: &Volumes) {
        self.sound.set_mix(volumes);
    }

    pub(crate) fn begin(
        &mut self,
        source: &str,
        choice: &Choice,
        field: &mut Field,
    ) -> Result<Vec<String>, String> {
        self.silence();
        let report = self.sound.load(source, choice, field)?;
        self.paused = false;
        self.skipped = 0;
        self.dropped = 0;
        self.ticks = 0;
        self.tick_us = 0;
        self.tick_worst_us = 0;
        self.worst = (0, 0, 0, 0);
        self.mixer_us = 0;
        self.mixer_worst_us = 0;
        for counter in [
            &FIGURES.grains,
            &FIGURES.sas_us,
            &FIGURES.sas_worst_us,
            &FIGURES.voices,
            &FIGURES.voices_worst,
            &FIGURES.late,
            &FIGURES.errors,
        ] {
            counter.store(0, Ordering::Relaxed);
        }
        for span in &FIGURES.loudest {
            span.store(0, Ordering::Relaxed);
        }
        if let Some(report) = &report {
            self.missing = report.iter().filter(|l| l.contains("not loaded")).count();
        }
        Ok(report.unwrap_or_default())
    }

    #[inline(never)]
    fn send(&mut self) {
        self.commands.clear();
        self.sound.commands(&mut self.commands);
        for command in self.commands.drain(..) {
            let message = match command {
                Command::Start {
                    voice,
                    sound,
                    pitch,
                    level,
                    looping,
                    delay,
                } => {
                    let Some(adpcm) = sound.compressed() else {
                        self.skipped += 1;
                        continue;
                    };
                    let (data, len) = (adpcm.bytes().as_ptr(), adpcm.bytes().len() as u32);
                    if !self.kept.iter().any(|kept| Arc::ptr_eq(kept, &sound)) {
                        // SAFETY: writes the waveform out of the cache for the chip to read.
                        unsafe { sys::sceKernelDcacheWritebackRange(data.cast(), len) };
                        self.kept.push(sound);
                    }
                    Msg::Start {
                        voice: voice as u8,
                        data,
                        len,
                        pitch,
                        level,
                        looping,
                        delay,
                    }
                }
                Command::Set {
                    voice,
                    pitch,
                    level,
                } => Msg::Set {
                    voice: voice as u8,
                    pitch,
                    level,
                },
                Command::Stop { voice } => Msg::Stop { voice: voice as u8 },
                Command::Hold { voice, held } => Msg::Hold {
                    voice: voice as u8,
                    held,
                },
            };
            self.dropped += u32::from(!push(message));
        }
        if let Some(keys) = &mut self.keys {
            keys.extend(self.sound.take_log());
        }
    }

    /// Follows the tick `field` just ran.
    #[inline(never)]
    pub(crate) fn tick(&mut self, field: &mut Field, listener: Listener) {
        let began = now();
        self.sound.tick(field, listener);
        let logic = now().wrapping_sub(began);
        self.send();
        let skipped = now();
        let told = skipped.wrapping_sub(began) - logic;
        self.sound.advance();
        let mixer = now().wrapping_sub(skipped);
        let took = now().wrapping_sub(began);
        if took > self.tick_worst_us {
            self.tick_worst_us = took;
            self.worst = (self.ticks, logic, told, mixer);
        }
        self.ticks += 1;
        self.tick_us += u64::from(took);
        self.mixer_us += u64::from(mixer);
        self.mixer_worst_us = self.mixer_worst_us.max(mixer);
    }

    /// Parks the voices behind the pause screen and lets them go on after it.
    #[inline(never)]
    pub(crate) fn follow(&mut self, paused: bool) {
        if paused != self.paused {
            self.paused = paused;
            if paused {
                self.sound.park();
            } else {
                self.sound.resume();
            }
            self.send();
        }
    }

    /// Ends every voice and waits until the thread has, so no waveform is read any more.
    #[inline(never)]
    pub(crate) fn silence(&mut self) {
        self.sound.stop();
        self.send();
        let done = FIGURES.silenced.load(Ordering::Acquire);
        if push(Msg::Silence) {
            while FIGURES.silenced.load(Ordering::Acquire) == done {
                // SAFETY: gives the sound thread its turn.
                unsafe { sys::sceKernelDelayThread(1_000) };
            }
            // The release the chip still mixes ends within a grain.
            // SAFETY: as above.
            unsafe { sys::sceKernelDelayThread(40_000) };
        }
        self.kept.clear();
    }

    /// The lines of the key log gathered since the last call.
    pub(crate) fn take_keys(&mut self) -> Vec<String> {
        self.keys.as_mut().map(core::mem::take).unwrap_or_default()
    }

    /// The race's figures, for the result file.
    #[inline(never)]
    pub(crate) fn figures(&self) -> Vec<String> {
        let read = |counter: &AtomicU32| counter.load(Ordering::Relaxed);
        let grains = read(&FIGURES.grains).max(1);
        let ticks = self.ticks.max(1);
        vec![
            format!(
                "sound: voices alive mean {:.1} worst {} of {VOICES}",
                f64::from(read(&FIGURES.voices)) / f64::from(grains),
                read(&FIGURES.voices_worst)
            ),
            format!(
                "sound: sceSas us a grain of {GRAIN} mean {} worst {}; late grains {} of {grains}",
                read(&FIGURES.sas_us) / grains,
                read(&FIGURES.sas_worst_us),
                read(&FIGURES.late)
            ),
            format!(
                "sound: waveforms ADPCM {} B, not loaded {} cues, starts skipped {}, ring full {}; chip errors {} (last {:#x})",
                self.sound.footprint(),
                self.missing,
                self.skipped,
                self.dropped,
                read(&FIGURES.errors),
                read(&FIGURES.last_error)
            ),
            format!(
                "sound: loudest of 32768 every {SPAN} grains {:?}",
                FIGURES.loudest[..(grains.div_ceil(SPAN) as usize).min(SPANS)]
                    .iter()
                    .map(read)
                    .collect::<Vec<_>>()
            ),
            format!(
                "sound: main thread us a tick mean {} worst {}, of which mixer mean {} worst {}",
                self.tick_us / u64::from(ticks),
                self.tick_worst_us,
                self.mixer_us / u64::from(ticks),
                self.mixer_worst_us
            ),
            format!(
                "sound: worst tick was tick {} of the race: cue logic {} us, chip commands {} us, mixer {} us",
                self.worst.0, self.worst.1, self.worst.2, self.worst.3
            ),
        ]
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.silence();
    }
}

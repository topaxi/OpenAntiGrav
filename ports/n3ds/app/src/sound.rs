//! The race's sound effects: `n3ds_drive::sound` says what plays, a thread renders the
//! engine's mixer into a looped set of `ndsp` buffers. A console without the DSP firmware
//! file has no `ndsp`, and races silent.

use oag_raceplay::front::options::Volumes;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use n3ds_drive::music::Want;
use n3ds_drive::sound::{RATE, Sound, Tape, pcm16};
use oag_audio::MixerHandle;

use crate::music::Music;
use crate::session::Session;
use crate::{Pad, machine};

/// Frames a buffer, and how many are queued: 62 ms in all, as the desktop keeps 60 ms
/// rendered ahead.
const FRAMES: usize = 512;
const BUFFERS: usize = 4;
const CHANNEL: i32 = 0;
/// The thread's stack; `Mixer::render` works on the heap.
const STACK: usize = 0x1_0000;

/// What the thread measured, read by the program.
#[derive(Default)]
struct Figures {
    stop: AtomicBool,
    rendered: AtomicU32,
    /// Microseconds spent rendering all of those, and the worst one.
    total_us: AtomicU32,
    worst_us: AtomicU32,
    underruns: AtomicU32,
}

/// What the thread owns.
struct Feed {
    mixer: MixerHandle,
    figures: Arc<Figures>,
    buffers: Box<[ctru_sys::ndspWaveBuf; BUFFERS]>,
    out: Vec<f32>,
}

struct Stream {
    thread: ctru_sys::Thread,
    figures: Arc<Figures>,
    feed: *mut Feed,
    core: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Voices {
    Running,
    Held,
    Stopped,
}

pub struct Audio {
    /// The player, where there is a sound to make: a device, or a test's tape.
    sound: Option<Sound>,
    stream: Option<Stream>,
    /// The soundtrack off the card, where the folder holds it and there is a device.
    music: Option<Music>,
    /// What [`Music::start`] said.
    music_line: Option<String>,
    /// The soundtrack\'s song names, by its track.
    song_names: Vec<Option<oag_sound::SongName>>,
    /// Whether the mixer's stream is held.
    music_held: bool,
    voices: Voices,
    /// Whether the music wanted is a race's.
    music_racing: bool,
    line: String,
    /// What [`Self::tick`] cost the race's own thread.
    ticks: u32,
    tick_total_us: u64,
    tick_worst_us: u32,
    /// Off for the race under way: no voices, and the race's thread does no sound work.
    off: bool,
    /// The thread's counters as the race began: buffers, microseconds, underruns.
    since: [u32; 3],
}

impl Audio {
    /// Opens the DSP and starts the thread. With `tape` (a test's) no DSP is opened and
    /// nothing is heard: the ticks are rendered by [`Self::mix_test`].
    pub fn open(root: &str, tape: bool) -> Self {
        let mut audio = Self {
            sound: None,
            stream: None,
            music: None,
            music_line: None,
            song_names: Vec::new(),
            music_held: false,
            voices: Voices::Stopped,
            music_racing: false,
            line: String::new(),
            ticks: 0,
            tick_total_us: 0,
            tick_worst_us: 0,
            off: false,
            since: [0; 3],
        };
        if tape {
            audio.sound = Some(Sound::new(RATE));
            audio.line = "sound: rendered to a file".to_owned();
            return audio;
        }
        // SAFETY: left again in `drop`, or below where nothing comes of it.
        let result = unsafe { ctru_sys::ndspInit() };
        if result < 0 {
            audio.line = format!("sound: cannot be opened ({:#010x})", result as u32);
            return audio;
        }
        let sound = Sound::new(RATE);
        match Stream::start(sound.mixer()) {
            Some(stream) => {
                audio.line = format!("sound: can be opened, mixing on core {}", stream.core);
                match Music::start(root) {
                    Ok(music) => {
                        sound
                            .mixer()
                            .with_mixer(|mixer| mixer.set_music_stream(Some(music.stream())));
                        let mut said = music.line().to_owned();
                        match n3ds_drive::music::read_names(std::path::Path::new(root)) {
                            Ok(names) => audio.song_names = names,
                            Err(why) => said = format!("{said}; {why}"),
                        }
                        audio.music_line = Some(said);
                        audio.music = Some(music);
                    }
                    Err(why) => audio.music_line = Some(why),
                }
                audio.sound = Some(sound);
                audio.stream = Some(stream);
            }
            None => {
                // SAFETY: pairs the `ndspInit` above.
                unsafe { ctru_sys::ndspExit() };
                audio.line = "sound: no thread or memory for it".to_owned();
            }
        }
        audio
    }

    /// What [`Self::open`] found, for the console's screen.
    pub fn line(&self) -> &str {
        &self.line
    }

    /// What the folder holds of the soundtrack, or why nothing of it plays.
    pub fn music_line(&self) -> Option<String> {
        self.music_line.clone()
    }

    fn hold_music(&mut self, held: bool) {
        if held == self.music_held {
            return;
        }
        if let Some(sound) = &self.sound {
            sound
                .mixer()
                .with_mixer(|mixer| mixer.hold_music_stream(held));
        }
        self.music_held = held;
    }

    /// Loads the banks of the race `session` holds, saying what it took.
    pub fn load(&mut self, session: &mut Session) -> Vec<String> {
        let Some(sound) = &mut self.sound else {
            return Vec::new();
        };
        self.voices = Voices::Stopped;
        let (began, used) = (crate::now(), machine::used_heap());
        let loaded = sound.load("disc", &session.choice, &mut session.field);
        let took = crate::ms((crate::now() - began) as f64);
        let grown = machine::used_heap().saturating_sub(used) as f64 / 1_048_576.0;
        match loaded {
            Ok(None) => vec!["sound banks: kept from the race before".to_owned()],
            Ok(Some(report)) => {
                let missing = report
                    .iter()
                    .filter(|line| line.contains("not loaded"))
                    .count();
                vec![format!(
                    "sound banks: {took:.0} ms, heap {grown:+.1} MB, {missing} cues not loaded"
                )]
            }
            Err(why) => vec![format!("sound banks not loaded: {why}")],
        }
    }

    /// The AUDIO page's rows, onto the buses and the playlist.
    pub fn set_mix(&mut self, volumes: &Volumes) {
        if let Some(music) = &self.music {
            music.set_order(volumes.music_order.parse().unwrap_or_default());
        }
        if let Some(sound) = &mut self.sound {
            sound.set_mix(volumes);
        }
    }

    /// Stops the race's voices, before another race is set up. A race's song stands still
    /// through that load, the front end's plays on.
    pub fn stop(&mut self) {
        if self.music_racing {
            self.hold_music(true);
        }
        if let Some(music) = &self.music {
            music.speak(None);
        }
        if let Some(sound) = &mut self.sound {
            sound.stop();
        }
        self.voices = Voices::Stopped;
    }

    /// A race begins: its figures start from here, and `off` silences it.
    pub fn begin(&mut self, off: bool, session: &mut Session) {
        self.off = off;
        self.stop();
        // A silent race's cues are drained by the field itself.
        session.field.heard = !off && self.sound.is_some();
        self.ticks = 0;
        self.tick_total_us = 0;
        self.tick_worst_us = 0;
        if let Some(stream) = &self.stream {
            let figures = &stream.figures;
            self.since = [&figures.rendered, &figures.total_us, &figures.underruns]
                .map(|counter| counter.load(Ordering::Relaxed));
            figures.worst_us.store(0, Ordering::Relaxed);
        }
    }

    /// Follows the tick `session` just ran.
    pub fn tick(&mut self, session: &mut Session) {
        if self.off {
            return;
        }
        if let Some(sound) = &mut self.sound {
            let began = crate::now();
            let listener = listener(session);
            sound.tick(&mut session.field, listener);
            self.voices = Voices::Running;
            let us = (crate::ms((crate::now() - began) as f64) * 1e3) as u32;
            self.ticks += 1;
            self.tick_total_us += u64::from(us);
            self.tick_worst_us = self.tick_worst_us.max(us);
        }
    }

    /// Has `session` name the soundtrack's song once it is heard.
    pub fn name_song(&self, session: &mut Session) {
        let song = self.music.as_ref().and_then(Music::race_song);
        if let Some(track) = song.filter(|_| self.music_racing && !self.music_held) {
            session.field.note_song(track, &self.song_names);
        }
    }

    /// Holds the voices of a paused race and stops them behind the menu.
    pub fn follow(&mut self, paused: bool, menu: bool, race: Option<&Session>) {
        self.follow_music(paused, menu, race);
        let Some(sound) = &mut self.sound else {
            return;
        };
        let wanted = match (menu, paused) {
            (true, _) => Voices::Stopped,
            (false, true) => Voices::Held,
            (false, false) => Voices::Running,
        };
        match (self.voices, wanted) {
            (Voices::Running, Voices::Held) => sound.hold(),
            (Voices::Held, Voices::Running) => sound.resume(),
            (Voices::Running | Voices::Held, Voices::Stopped) => sound.stop(),
            _ => return,
        }
        self.voices = wanted;
    }

    /// The menu's song behind the menu; the soundtrack's in a race, held through a pause and
    /// until GO where the title's original waits for it. Ahead of it, the flight's voice-over,
    /// which a pause alone holds once it is to be heard.
    fn follow_music(&mut self, paused: bool, menu: bool, race: Option<&Session>) {
        let Some(music) = &self.music else {
            return;
        };
        let want = match (self.off, menu) {
            (true, _) => Want::Off,
            (false, true) => Want::Menu,
            (false, false) => Want::Race,
        };
        music.want(want);
        let voice = race
            .filter(|_| want == Want::Race)
            .and_then(|session| session.field.flight_voice());
        music.speak(
            voice
                .map(|voice| n3ds_drive::music::voice(voice.entry))
                .as_deref(),
        );
        let singing = voice.is_some_and(|voice| voice.wanted) && music.speaking();
        self.music_racing = want == Want::Race;
        let early = race.is_some_and(|session| {
            let tick = session.field.race.core.sim.world.tick;
            let waits = session
                .field
                .title
                .music
                .is_some_and(oag_title::Music::song_waits_for_go);
            waits && tick < oag_raceplay::countdown::GO_TICK
        });
        let held = n3ds_drive::music::held(paused, early, voice.is_some(), singing);
        self.hold_music(want == Want::Race && held);
    }

    /// The sound of the race under way, in one line.
    pub fn figures(&self) -> Option<String> {
        if self.off {
            return Some("sound: OFF for this race (ZL held as it began)".to_owned());
        }
        let stream = self.stream.as_ref()?;
        let figures = &stream.figures;
        let now = [&figures.rendered, &figures.total_us, &figures.underruns]
            .map(|counter| counter.load(Ordering::Relaxed));
        let [rendered, total_us, underruns] =
            core::array::from_fn(|i| now[i].wrapping_sub(self.since[i]));
        let buffers = rendered.max(1);
        // A buffer is `FRAMES / RATE` seconds; a tick is a sixtieth of one.
        let per_tick = RATE as f64 / 60.0 / FRAMES as f64;
        Some(format!(
            "sound: core {}, {buffers} buffers of {FRAMES} frames at {RATE} Hz, {:.0} us a tick, \
             worst buffer {} us, {} underruns; the race's thread {:.0} us a tick, worst {} us{}",
            stream.core,
            f64::from(total_us) / f64::from(buffers) * per_tick,
            figures.worst_us.load(Ordering::Relaxed),
            underruns,
            self.tick_total_us as f64 / f64::from(self.ticks.max(1)),
            self.tick_worst_us,
            self.music
                .as_ref()
                .map(|music| {
                    let gain = self.sound.as_ref().map_or(0.0, |sound| {
                        sound
                            .mixer()
                            .with_mixer(|mixer| mixer.bus_gain(oag_audio::Bus::Music))
                    });
                    format!("; {}, music gain {gain:.4}", music.figures())
                })
                .unwrap_or_default(),
        ))
    }

    /// A test's `mix` file: `ticks` ticks of the autopilot flying, each rendered to the
    /// tape, which is then written to `sdmc:/oag-n3ds/mix.wav`.
    pub fn mix_test(&mut self, session: &mut Session, ticks: u32) -> Result<String, String> {
        let Some(mixer) = self.sound.as_ref().map(Sound::mixer) else {
            return Err("no player for the tape".to_owned());
        };
        let mut tape = Tape::default();
        session.field.race.core.sim.set_autopilot(true);
        let began = crate::now();
        for _ in 0..ticks {
            session.tick(Pad {
                held: n3ds_drive::Button::Cross.bit(),
                x: 0,
                y: 0,
                brake: false,
            });
            self.tick(session);
            tape.take_tick(&mixer);
        }
        let took = crate::ms((crate::now() - began) as f64);
        std::fs::write("sdmc:/oag-n3ds/mix.wav", tape.wav(RATE)).map_err(|e| e.to_string())?;
        Ok(format!(
            "mix: {ticks} ticks in {took:.0} ms, state hash {:016x}",
            session.field.hash()
        ))
    }
}

/// The listener is the chase camera the picture is drawn from.
fn listener(session: &Session) -> oag_audio::Listener {
    oag_raceplay::sound::listener_of_view(session.picture().view)
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.sound.as_mut().map(Sound::stop);
        // The reader goes before the mixer it feeds.
        self.music = None;
        if let Some(stream) = self.stream.take() {
            stream.figures.stop.store(true, Ordering::Release);
            // SAFETY: the thread was created joinable and is joined once; after it returned
            // nothing else touches `feed` or the channel's buffers.
            unsafe {
                let _ = ctru_sys::threadJoin(stream.thread, u64::MAX);
                ctru_sys::threadFree(stream.thread);
                ctru_sys::ndspChnWaveBufClear(CHANNEL);
                ctru_sys::ndspExit();
                let feed = Box::from_raw(stream.feed);
                for buffer in feed.buffers.iter() {
                    ctru_sys::linearFree(buffer.__bindgen_anon_1.data_vaddr.cast_mut());
                }
            }
        }
    }
}

impl Stream {
    /// Sets the channel up and starts the thread: on the New 3DS's third core where the
    /// system gives it, else on the system core with its share of time raised, else beside
    /// the race above its priority.
    fn start(mixer: MixerHandle) -> Option<Self> {
        let figures = Arc::new(Figures::default());
        let mut buffers: Box<[ctru_sys::ndspWaveBuf; BUFFERS]> =
            Box::new(unsafe { core::mem::zeroed() });
        for buffer in buffers.iter_mut() {
            // SAFETY: a stereo 16-bit frame is four bytes; freed in `Audio::drop`.
            let data = unsafe { ctru_sys::linearAlloc(FRAMES * 4) };
            if data.is_null() {
                return None;
            }
            buffer.__bindgen_anon_1.data_vaddr = data.cast_const();
            buffer.nsamples = FRAMES as u32;
            buffer.status = ctru_sys::NDSP_WBUF_DONE as u8;
        }
        // SAFETY: `ndsp` is open and the channel is this program's alone.
        unsafe {
            ctru_sys::ndspSetOutputMode(ctru_sys::NDSP_OUTPUT_STEREO);
            ctru_sys::ndspChnReset(CHANNEL);
            ctru_sys::ndspChnSetInterp(CHANNEL, ctru_sys::NDSP_INTERP_LINEAR);
            ctru_sys::ndspChnSetRate(CHANNEL, RATE as f32);
            ctru_sys::ndspChnSetFormat(CHANNEL, ctru_sys::NDSP_FORMAT_STEREO_PCM16 as u16);
            let mut mix = [0.0_f32; 12];
            (mix[0], mix[1]) = (1.0, 1.0);
            ctru_sys::ndspChnSetMix(CHANNEL, mix.as_mut_ptr());
        }
        let feed = Box::into_raw(Box::new(Feed {
            mixer,
            figures: Arc::clone(&figures),
            buffers,
            out: vec![0.0; FRAMES * 2],
        }));
        let spawn = |core: i32, priority: i32| {
            // SAFETY: `feed` outlives the thread, which `Audio::drop` joins.
            let thread = unsafe {
                ctru_sys::threadCreate(Some(run), feed.cast(), STACK, priority, core, false)
            };
            (!thread.is_null()).then_some((thread, core))
        };
        let mut spawned = machine::is_new().then(|| spawn(2, 0x18)).flatten();
        if spawned.is_none() {
            // SAFETY: a documented libctru call.
            let _ = unsafe { ctru_sys::APT_SetAppCpuTimeLimit(30) };
            spawned = spawn(1, 0x18);
        }
        if spawned.is_none() {
            let mut main = 0x30;
            // SAFETY: the current thread's handle and a live `i32`.
            let _ = unsafe { ctru_sys::svcGetThreadPriority(&raw mut main, 0xFFFF_8000) };
            spawned = spawn(0, main - 1);
        }
        let (thread, core) = spawned?;
        Some(Self {
            thread,
            figures,
            feed,
            core,
        })
    }
}

/// Fills every buffer the DSP is done with, then sleeps a fraction of one.
unsafe extern "C" fn run(feed: *mut core::ffi::c_void) {
    // SAFETY: the pointer is the `Feed` made for this thread alone.
    let feed = unsafe { &mut *feed.cast::<Feed>() };
    let mut started = false;
    while !feed.figures.stop.load(Ordering::Acquire) {
        let done = |buffer: &ctru_sys::ndspWaveBuf| {
            // SAFETY: the DSP thread writes the status; read it afresh.
            let status = unsafe { core::ptr::read_volatile(&raw const buffer.status) };
            u32::from(status) == u32::from(ctru_sys::NDSP_WBUF_DONE)
        };
        if started && feed.buffers.iter().all(done) {
            feed.figures.underruns.fetch_add(1, Ordering::Relaxed);
        }
        for index in 0..BUFFERS {
            if !done(&feed.buffers[index]) {
                continue;
            }
            // SAFETY: reads the system tick counter.
            let began = unsafe { ctru_sys::svcGetSystemTick() };
            feed.mixer.render(&mut feed.out);
            // SAFETY: the buffer holds `FRAMES` stereo frames, and the DSP is done with it.
            unsafe {
                let buffer = &mut feed.buffers[index];
                let data = buffer.__bindgen_anon_1.data_vaddr.cast_mut().cast::<i16>();
                let samples = core::slice::from_raw_parts_mut(data, FRAMES * 2);
                for (to, &from) in samples.iter_mut().zip(&feed.out) {
                    *to = pcm16(from);
                }
                let _ = ctru_sys::DSP_FlushDataCache(data.cast(), (FRAMES * 4) as u32);
                ctru_sys::ndspChnWaveBufAdd(CHANNEL, buffer);
            }
            // SAFETY: as above.
            let ticks = unsafe { ctru_sys::svcGetSystemTick() } - began;
            let us = (ticks as f64 / f64::from(ctru_sys::SYSCLOCK_ARM11) * 1e6) as u32;
            feed.figures.total_us.fetch_add(us, Ordering::Relaxed);
            feed.figures.worst_us.fetch_max(us, Ordering::Relaxed);
            feed.figures.rendered.fetch_add(1, Ordering::Relaxed);
        }
        started = true;
        // SAFETY: sleeping is always allowed.
        unsafe { ctru_sys::svcSleepThread(3_000_000) };
    }
}

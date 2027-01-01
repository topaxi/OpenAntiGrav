//! The soundtrack off the card: `n3ds_drive::music` on a thread of its own, above the race's,
//! so that a read neither waits for the race nor holds up the mix.

use n3ds_drive::music::{Jukebox, Want};
use oag_audio::MusicStream;
use oag_sound::MusicOrder;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The thread's stack: the jukebox's chunk is on it.
const STACK: usize = 0x1_0000;
/// The wait between two looks at the stream.
const WAIT_NS: i64 = 20_000_000;

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    want: AtomicU8,
    random: AtomicBool,
    errors: AtomicU32,
    /// The soundtrack's song a race is on, counted from 1.
    track: AtomicU32,
    /// The song in the stream, counted from 1; 0 where it holds no race's song.
    race_song: AtomicU32,
    /// The voice-over wanted, and a count of the changes to it, from 1.
    voice: Mutex<(u32, Option<String>)>,
    /// The count of the voice-over the stream holds, 0 where it holds none.
    speaking: AtomicU32,
}

struct Reader {
    jukebox: Jukebox,
    shared: Arc<Shared>,
}

pub struct Music {
    stream: MusicStream,
    shared: Arc<Shared>,
    thread: ctru_sys::Thread,
    line: String,
}

const WANTS: [Want; 3] = [Want::Off, Want::Menu, Want::Race];

impl Music {
    /// The songs of the folder at `root`, or why there are none.
    pub fn start(root: &str) -> Result<Self, String> {
        let stream = MusicStream::default();
        let mut jukebox = Jukebox::new(PathBuf::from(root), stream.clone());
        // SAFETY: reading the clock.
        jukebox.reseed(unsafe { ctru_sys::svcGetSystemTick() });
        if !jukebox.has_menu() && jukebox.tracks() == 0 {
            return Err(format!(
                "music: none in {root}; convert the disc again for it"
            ));
        }
        let line = format!(
            "music: menu song {}, {} songs",
            if jukebox.has_menu() {
                "found"
            } else {
                "missing"
            },
            jukebox.tracks()
        );
        let shared = Arc::new(Shared {
            // 0 is "no voice-over in the stream".
            voice: Mutex::new((1, None)),
            ..Shared::default()
        });
        let reader = Box::into_raw(Box::new(Reader {
            jukebox,
            shared: Arc::clone(&shared),
        }));
        let mut main = 0x30;
        // SAFETY: the current thread's handle and a live `i32`; `reader` is this thread's alone
        // and outlives it, being freed by it.
        let thread = unsafe {
            let _ = ctru_sys::svcGetThreadPriority(&raw mut main, 0xFFFF_8000);
            ctru_sys::threadCreate(Some(run), reader.cast(), STACK, main - 1, -2, false)
        };
        if thread.is_null() {
            // SAFETY: no thread took it.
            drop(unsafe { Box::from_raw(reader) });
            return Err("music: no thread for it".to_owned());
        }
        Ok(Self {
            stream,
            shared,
            thread,
            line,
        })
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    pub fn stream(&self) -> MusicStream {
        self.stream.clone()
    }

    pub fn want(&self, want: Want) {
        let index = WANTS.iter().position(|&each| each == want).unwrap_or(0);
        self.shared.want.store(index as u8, Ordering::Release);
    }

    /// The voice-over to come ahead of a race's song ([`n3ds_drive::music::voice`]), or none.
    pub fn speak(&self, name: Option<&str>) {
        let mut voice = self.voice();
        if voice.1.as_deref() != name {
            *voice = (voice.0 + 1, name.map(str::to_owned));
        }
    }

    /// Whether the stream holds the voice-over last asked for.
    pub fn speaking(&self) -> bool {
        self.shared.speaking.load(Ordering::Acquire) == self.voice().0
    }

    fn voice(&self) -> std::sync::MutexGuard<'_, (u32, Option<String>)> {
        self.shared
            .voice
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The soundtrack's song in the stream ([`Jukebox::race_song`]).
    pub fn race_song(&self) -> Option<usize> {
        (self.shared.race_song.load(Ordering::Acquire) as usize).checked_sub(1)
    }

    pub fn set_order(&self, order: MusicOrder) {
        self.shared
            .random
            .store(order == MusicOrder::Random, Ordering::Release);
    }

    /// The stream's figures, in one line.
    pub fn figures(&self) -> String {
        format!(
            "{}, {} frames starved, {} read errors, {} order, race song {}",
            self.line,
            self.stream.starved(),
            self.shared.errors.load(Ordering::Relaxed),
            if self.shared.random.load(Ordering::Relaxed) {
                "random"
            } else {
                "sequential"
            },
            self.shared.track.load(Ordering::Relaxed)
        )
    }
}

impl Drop for Music {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        // SAFETY: the thread was created joinable and is joined once.
        unsafe {
            let _ = ctru_sys::threadJoin(self.thread, u64::MAX);
            ctru_sys::threadFree(self.thread);
        }
    }
}

unsafe extern "C" fn run(reader: *mut core::ffi::c_void) {
    // SAFETY: the pointer is the `Reader` made for this thread alone.
    let mut reader = unsafe { Box::from_raw(reader.cast::<Reader>()) };
    let mut spoken = 0;
    while !reader.shared.stop.load(Ordering::Acquire) {
        let want = usize::from(reader.shared.want.load(Ordering::Acquire));
        let order = if reader.shared.random.load(Ordering::Acquire) {
            MusicOrder::Random
        } else {
            MusicOrder::Sequential
        };
        reader.jukebox.set_order(order);
        reader
            .jukebox
            .want(WANTS.get(want).copied().unwrap_or(Want::Off));
        let (count, name) = {
            let voice = reader
                .shared
                .voice
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            (voice.0, (voice.0 != spoken).then(|| voice.1.clone()))
        };
        if let Some(name) = name {
            // The same clip asked for anew starts from its beginning.
            reader.jukebox.speak(None);
            reader.jukebox.speak(name.as_deref());
            spoken = count;
        }
        reader.jukebox.pump();
        let speaking = if reader.jukebox.speaking() { count } else { 0 };
        reader.shared.speaking.store(speaking, Ordering::Release);
        let errors = u32::try_from(reader.jukebox.errors).unwrap_or(u32::MAX);
        reader.shared.errors.store(errors, Ordering::Relaxed);
        let track = u32::try_from(reader.jukebox.track() + 1).unwrap_or(0);
        reader.shared.track.store(track, Ordering::Relaxed);
        let song = reader.jukebox.race_song().map_or(0, |track| track + 1);
        let song = u32::try_from(song).unwrap_or(0);
        reader.shared.race_song.store(song, Ordering::Release);
        // SAFETY: sleeping is always allowed.
        unsafe { ctru_sys::svcSleepThread(WAIT_NS) };
    }
}

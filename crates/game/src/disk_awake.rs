//! Keeping the system drive out of its deep sleep while a race runs.
//!
//! An NVMe drive may drop to a low-power state after two seconds without a read or a write (the
//! Linux kernel's default), and a request that finds it there waited 34 ms for it to wake
//! (`docs/architecture/disk-wake.md`, with the measurements). A race reads nothing from the
//! drive, so the first page of the program, of a library or of the swap file that the frame
//! thread needs and the kernel no longer holds costs a frame of 35 ms: a hitch at a song change,
//! a thread start, or any code that runs once in minutes. [`DiskAwake`] has a worker of its own
//! (`oag_thread::Worker`, started with the first race frame) read 4 KiB straight off the drive
//! once a [`PERIOD`] while a race runs, so the drive never idles for two seconds. The shared
//! background worker would do, but a decode of the next song on it can run past those two
//! seconds. The read is of the program's own file, which sits on the drive that holds the swap
//! file too, and nothing is ever written.
//!
//! Output-side only: the simulation never sees it. `OAG_NO_DISK_AWAKE=1` leaves it off.

use std::time::Duration;

/// How often the drive is read: half of the two seconds Linux waits by default before it lets
/// the drive sleep deeper (`docs/architecture/disk-wake.md`, "What the drive does").
pub const PERIOD: Duration = Duration::from_secs(1);

/// The environment switch that leaves the read off.
pub const OFF_SWITCH: &str = "OAG_NO_DISK_AWAKE";

/// Whether the drive is being read for the race now, and the period it is read at.
pub struct DiskAwake {
    on: bool,
    enabled: bool,
    period: Duration,
    /// Makes the closure the worker calls each period.
    beat: fn() -> Box<dyn FnMut() + Send>,
}

impl std::fmt::Debug for DiskAwake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiskAwake")
            .field("on", &self.on)
            .field("enabled", &self.enabled)
            .field("period", &self.period)
            .finish()
    }
}

impl Default for DiskAwake {
    fn default() -> Self {
        Self {
            on: false,
            enabled: cfg!(target_os = "linux") && std::env::var_os(OFF_SWITCH).is_none(),
            period: PERIOD,
            beat: || Box::new(Pinger::default().into_beat()),
        }
    }
}

impl DiskAwake {
    /// One frame: starts the reads when a race is running and stops them when it is not, on the
    /// edge only. `race_running` is the rule idle inhibition has (`crate::idle`): a race that is
    /// neither paused nor finished.
    pub fn update(&mut self, race_running: bool) {
        if !self.enabled || race_running == self.on {
            return;
        }
        self.on = race_running;
        self.set_beat(race_running);
    }

    /// Whether the reads are going now.
    #[must_use]
    pub fn reading(&self) -> bool {
        self.on
    }

    fn set_beat(&self, on: bool) {
        let beat = on.then(|| (self.period, (self.beat)()));
        worker().set_beat(beat);
    }
}

impl Drop for DiskAwake {
    fn drop(&mut self) {
        if self.on {
            self.set_beat(false);
        }
    }
}

/// The worker that reads, started by the first race frame and kept for the process.
fn worker() -> &'static oag_thread::Worker {
    static READER: std::sync::OnceLock<oag_thread::Worker> = std::sync::OnceLock::new();
    READER.get_or_init(|| oag_thread::Worker::start("oag-disk-awake"))
}

/// The program's file, opened for direct reads on the worker's first beat.
#[derive(Default)]
struct Pinger {
    state: State,
    next: u64,
}

#[derive(Default)]
enum State {
    #[default]
    Unopened,
    Open(std::fs::File, u64),
    /// No read can be made; said once.
    Off,
}

impl Pinger {
    fn into_beat(mut self) -> impl FnMut() + Send + 'static {
        move || self.beat()
    }

    fn beat(&mut self) {
        if matches!(self.state, State::Unopened) {
            self.state = match open() {
                Ok((file, blocks)) => State::Open(file, blocks),
                Err(why) => {
                    log::debug!("disk awake: off, {why}");
                    State::Off
                }
            };
        }
        let State::Open(file, blocks) = &self.state else {
            return;
        };
        let offset = (self.next % blocks) * BLOCK as u64;
        self.next = self.next.wrapping_add(1);
        if let Err(why) = read_block(file, offset) {
            log::debug!("disk awake: off, {why}");
            self.state = State::Off;
        }
    }
}

/// The size of a read, and the alignment a direct read asks of its buffer and offset.
const BLOCK: usize = 4096;

/// How many blocks of the file the reads cycle through. The measurements are of reads at fresh
/// offsets, which a drive's own read cache cannot have answered. Chosen, not measured.
#[cfg(target_os = "linux")]
const SPREAD_BLOCKS: u64 = 64;

#[cfg(target_os = "linux")]
#[repr(align(4096))]
struct Block([u8; BLOCK]);

/// The running program's file, opened for direct reads, and how many blocks of it the reads
/// cycle through.
#[cfg(target_os = "linux")]
fn open() -> std::io::Result<(std::fs::File, u64)> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = std::env::current_exe()?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECT)
        .open(&path)?;
    let blocks = (file.metadata()?.len() / BLOCK as u64).clamp(1, SPREAD_BLOCKS);
    read_block(&file, 0).map_err(|why| {
        std::io::Error::new(
            why.kind(),
            format!("{} cannot be read directly: {why}", path.display()),
        )
    })?;
    Ok((file, blocks))
}

#[cfg(not(target_os = "linux"))]
fn open() -> std::io::Result<(std::fs::File, u64)> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Reads one block at `offset`, past the page cache.
#[cfg(target_os = "linux")]
fn read_block(file: &std::fs::File, offset: u64) -> std::io::Result<usize> {
    use std::os::unix::fs::FileExt;
    let mut block = Block([0; BLOCK]);
    file.read_at(&mut block.0, offset)
}

#[cfg(not(target_os = "linux"))]
fn read_block(_file: &std::fs::File, _offset: u64) -> std::io::Result<usize> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests;

//! A circuit's bytes, read while the player is still choosing a ship, or reading a tournament
//! leg's end screens.
//!
//! The circuit is fixed when Track Select confirms; the load starts when LAUNCH RACE does, with
//! the whole of Ship Select between. [`Prefetch::start`] reads what the circuit alone fixes on a
//! thread and a disc image of its own, leaving each entry in a [`ReadAhead`] store; the load the
//! launch starts is handed the prefetch ([`crate::LoadWorker::spawn_ahead`]) and its first
//! reads of those names are answered from the store instead of the disc.
//!
//! **What cannot go stale.** A taken entry is the entry the load would have read, because the
//! store answers a name only for the archive that read it (`oag_assets::read_ahead`). What the
//! prefetch is *for* is checked as well: a launch whose source, craft source, DLC folders,
//! circuit or mode differ from the ones the prefetch read for does not use it
//! ([`taking`]). Nothing the simulation reads depends on whether the prefetch finished: the
//! bytes are the same whenever they are read, and every seeded step (the roster, the sim seed)
//! stays in the load, after the press.
//!
//! **What it reads**: the circuit's own file, the model container beside it where the track
//! file points outside itself, the collision container a 2048 circuit authors beside it, the
//! baked probes and HD's sky, through the functions the load reads them with. It does not read
//! the craft, the team's files, handling or weapons (a few KiB;
//! `docs/architecture/load-time.md`, "The circuit's reads before LAUNCH").

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;

use oag_assets::read_ahead::ReadAhead;
use oag_race::Mode;

use super::Options;

/// What a prefetch was read for. Bytes are read by name out of an archive, so this is not what
/// makes an entry valid; it is what decides the prefetch is still about this race.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    source: String,
    craft_source: Option<String>,
    dlc: Vec<PathBuf>,
    track: Option<String>,
}

impl Key {
    fn of(options: &Options) -> Self {
        Self {
            source: options.source.clone(),
            craft_source: options.craft_source.clone(),
            dlc: options.dlc.clone(),
            track: options.track.clone(),
        }
    }
}

/// A circuit's reads under way or done, to be handed to the load of the race that follows, or
/// dropped (which stops it) when the player backs out or picks again.
pub struct Prefetch {
    key: Key,
    ahead: Arc<ReadAhead>,
    read: Arc<std::sync::atomic::AtomicBool>,
}

impl std::fmt::Debug for Prefetch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prefetch")
            .field("track", &self.key.track)
            .field("held", &self.ahead.stats())
            .finish()
    }
}

impl Drop for Prefetch {
    fn drop(&mut self) {
        self.ahead.stop();
    }
}

impl Prefetch {
    /// Starts reading what `options`' circuit fixes, or `None` where there is nothing to read
    /// ahead: no circuit named, a track file of ours, a Zone circuit (its file is another
    /// name), a server's extraction, or no threads (the web).
    #[must_use]
    pub fn start(options: &Options) -> Option<Self> {
        if options.track.is_none()
            || options.foreign_track.is_some()
            || options.server_source
            || options.mode == Mode::Zone
        {
            return None;
        }
        #[cfg(target_arch = "wasm32")]
        return None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (key, ahead) = (Key::of(options), ReadAhead::new());
            let (options, store) = (options.clone(), Arc::clone(&ahead));
            let read = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let finished = Arc::clone(&read);
            let task = oag_thread::Task::spawn("race-prefetch", move || {
                read_circuit(&options, &store);
                finished.store(true, std::sync::atomic::Ordering::Release);
            });
            // Nothing waits on it and nothing is lost if it stops short: the load reads what it
            // does not hold.
            drop(task);
            Some(Self { key, ahead, read })
        }
    }

    /// Whether the reader is still at it.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        !self.read.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Hands the prefetch to the load on this thread until the returned scope drops: the reader
    /// is told to read no more (it never competes with the load for the disc or the cores),
    /// what it holds stays for the load to take, and [`taking`] finds it.
    pub(crate) fn attach(&self) -> Attached {
        self.ahead.stop();
        ATTACHED.with(|attached| {
            *attached.borrow_mut() = Some((self.key.clone(), Arc::clone(&self.ahead)));
        });
        Attached(Arc::clone(&self.ahead))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_circuit(options: &Options, ahead: &Arc<ReadAhead>) {
    let _trace = oag_assets::load_trace::join_concurrent();
    oag_assets::load_trace::phase("read ahead: the circuit");
    let began = web_time::Instant::now();
    let Some(archives) = super::second_handle::open_plain(options) else {
        return;
    };
    let mut archives = archives.filling_read_ahead(Arc::clone(ahead));
    let Some(track) = options.track.as_deref() else {
        return;
    };
    let mut report = Vec::new();
    let Ok(blob) = archives.read_name(track) else {
        return;
    };
    let geometry = if oag_vex::vex::geometry_is_external(&blob) && !options.ribbon {
        super::geometry::sibling_model(&mut archives, track, false, &mut report).0
    } else {
        None
    };
    if !ahead.is_stopped() {
        let _ = super::surfaces::of_track(&mut archives, track, &blob, &mut report);
    }
    if !ahead.is_stopped() {
        let _ =
            super::environment::read_probes(&mut archives, track, geometry.as_deref(), &mut report);
    }
    if !ahead.is_stopped()
        && let Some(sky) = super::environment::sky_gtf_name(track)
    {
        let _ = archives.read_name(&sky);
    }
    let held = ahead.stats();
    log::debug!(
        "race read-ahead: {} entries, {} KiB read for {track} in {:.0} ms{}",
        held.held,
        held.held_bytes / 1024,
        began.elapsed().as_secs_f64() * 1000.0,
        if ahead.is_stopped() {
            " (the launch came first)"
        } else {
            ""
        }
    );
}

thread_local! {
    static ATTACHED: RefCell<Option<(Key, Arc<ReadAhead>)>> = const { RefCell::new(None) };
}

/// The scope [`Prefetch::attach`] opened on a load's thread.
#[derive(Debug)]
pub(crate) struct Attached(Arc<ReadAhead>);

impl Drop for Attached {
    fn drop(&mut self) {
        ATTACHED.with(|attached| *attached.borrow_mut() = None);
        let stats = self.0.stats();
        log::debug!(
            "race read-ahead: the load took {} entries ({} KiB) and left {} ({} KiB)",
            stats.taken,
            stats.taken_bytes / 1024,
            stats.held,
            stats.held_bytes / 1024,
        );
    }
}

/// `archives`, taking from the prefetch handed to this load when it was read for this race.
pub(super) fn taking(archives: oag_assets::Archives, options: &Options) -> oag_assets::Archives {
    ATTACHED.with(|attached| match attached.borrow().as_ref() {
        Some((key, ahead)) if *key == Key::of(options) => {
            archives.taking_read_ahead(Arc::clone(ahead))
        }
        Some(_) => {
            log::debug!("race read-ahead: read for another race, not used");
            archives
        }
        None => archives,
    })
}

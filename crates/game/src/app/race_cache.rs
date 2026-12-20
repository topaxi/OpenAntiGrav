//! What a race keeps for the next one, and how much of it: the race scene's pipelines and shader
//! modules, and the archive entries its load decoded (`docs/architecture/memory.md`, "Kept across
//! races").
//!
//! **The budget is a function of the memory the machine reports**, never of what kind of machine
//! it is: before each race load, of the memory available and the memory installed ([`budget`]),
//! under one ceiling ([`CEILING`]) for both stores together. The pipelines come first, each
//! counted at its measured resident cost ([`PIPELINE_BYTES`]); the archive entries get the rest.
//! Where the memory cannot be read the budget is 0, and so it is on the web, where wasm memory
//! once grown is never handed back to the system. At a budget of 0 the pipelines are trimmed to
//! the set the last race used, so they never hold more than a race already held.
//!
//! The budget is applied before a load starts; the entries change only in the menus between races
//! ([`between_races`]) and the pipelines only while a scene builds, except on the system's memory
//! warning ([`memory_warning`]).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use log::debug;
use oag_mesh_render::mesh_render::KeptBuildCache;

/// What one kept race pipeline holds resident: 1,200 pipelines of `mesh.wesl` added 87 MB to
/// the resident set on RADV (`docs/architecture/memory.md`, "Kept across races"). An HD race
/// keeps about 90, two circuits about 110.
pub(crate) const PIPELINE_BYTES: u64 = 71 * 1024;

/// The most both stores hold together, whatever the machine reports.
pub(crate) const CEILING: u64 = 512 * MIB;

/// The race scene's pipelines, kept for the life of the device that built them.
pub(crate) type RacePipelines = Arc<Mutex<KeptBuildCache>>;

/// How many pipelines [`RacePipelines`] held after the last build, for the overlay (which must
/// not wait on the lock a scene build holds).
static PIPELINES_HELD: AtomicUsize = AtomicUsize::new(0);

/// The budget [`before_load`] last derived, both stores together, for the overlay.
static BUDGET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

/// The system's memory, as the kernel reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MemInfo {
    /// Installed memory the system manages (`MemTotal`).
    pub(crate) total: u64,
    /// What it could hand out without swapping (`MemAvailable`).
    pub(crate) available: u64,
}

/// The system's memory, where this build can read it: `/proc/meminfo` on Linux, SteamOS and
/// Android. `None` elsewhere, which keeps no archive entries. In a debug build
/// `OAG_TEST_MEMINFO_MIB` gives a test the reading instead, as `total,available` in MiB, so what
/// it asserts of the store does not depend on what else the machine is running.
pub(crate) fn meminfo() -> Option<MemInfo> {
    #[cfg(debug_assertions)]
    if let Some(given) = std::env::var("OAG_TEST_MEMINFO_MIB")
        .ok()
        .and_then(|text| parse_given(&text))
    {
        return Some(given);
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        None
    }
}

/// `total,available` in MiB.
#[cfg(any(debug_assertions, test))]
fn parse_given(text: &str) -> Option<MemInfo> {
    let (total, available) = text.split_once(',')?;
    Some(MemInfo {
        total: total.trim().parse::<u64>().ok()?.checked_mul(MIB)?,
        available: available.trim().parse::<u64>().ok()?.checked_mul(MIB)?,
    })
}

/// `MemTotal` and `MemAvailable` out of `/proc/meminfo`'s text (kB values).
#[cfg_attr(
    not(any(target_os = "linux", target_os = "android")),
    allow(
        dead_code,
        reason = "read on Linux and Android only; tested everywhere"
    )
)]
pub(crate) fn parse_meminfo(text: &str) -> Option<MemInfo> {
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
            .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
            .map(|kib| kib * 1024)
    };
    Some(MemInfo {
        total: field("MemTotal")?,
        available: field("MemAvailable")?,
    })
}

/// What both stores may hold for the next load: a quarter of the memory available beyond a
/// reserve of half the installed memory (at least 3 GiB), within [`CEILING`]. `held` is what the
/// stores hold now, counted as available since it is theirs to give back. Worked examples are in
/// `docs/architecture/memory.md`, "Kept across races".
///
/// The memory is the system's: on an adapter that shares it, the GPU's own allocations are
/// already out of what is available. wgpu reports no adapter memory size, and these stores hold
/// no GPU memory, so no adapter figure enters.
pub(crate) fn budget(info: Option<MemInfo>, held: u64) -> u64 {
    let Some(MemInfo { total, available }) = info else {
        return 0;
    };
    let reserve = (total / 2).max(3 * GIB);
    let spare = (available + held).saturating_sub(reserve) / 4;
    // Whole mebibytes, so the overlay's budget does not move with every page the system frees.
    (spare.min(CEILING) / MIB) * MIB
}

/// How `bytes` is split: the most pipelines kept (`None`: the last race's set, whatever its
/// size, at a budget of 0), and what is left for the archive entries once `pipelines` are held.
pub(crate) fn split(bytes: u64, pipelines: usize) -> (Option<usize>, u64) {
    if bytes == 0 {
        return (None, 0);
    }
    let most = usize::try_from(bytes / PIPELINE_BYTES).unwrap_or(usize::MAX);
    let held = pipelines.min(most) as u64 * PIPELINE_BYTES;
    (Some(most), bytes - held)
}

/// Applies this load's budget to both stores before a race load starts: the pipelines first,
/// then the archive entries in what is left.
pub(crate) fn before_load(pipelines: Option<&RacePipelines>) {
    LOADS.fetch_add(1, Ordering::Relaxed);
    let info = meminfo();
    let pipes = PIPELINES_HELD.load(Ordering::Relaxed);
    let held = oag_assets::kept_reads::stats().held_bytes as u64 + pipes as u64 * PIPELINE_BYTES;
    let bytes = budget(info, held);
    let (most, _) = split(bytes, pipes);
    trim_pipelines(pipelines, most);
    let (_, entries) = split(bytes, PIPELINES_HELD.load(Ordering::Relaxed));
    oag_assets::kept_reads::set_budget(usize::try_from(entries).unwrap_or(usize::MAX));
    BUDGET.store(bytes, Ordering::Relaxed);
    let stats = oag_assets::kept_reads::stats();
    debug!(
        "race cache: {} MiB budget ({}), {} entries {} KiB held, {} pipelines held",
        bytes / MIB,
        info.map_or_else(
            || "no memory reading".to_string(),
            |info| format!(
                "{} MiB available of {} MiB",
                info.available / MIB,
                info.total / MIB
            )
        ),
        stats.entries,
        stats.held_bytes / 1024,
        PIPELINES_HELD.load(Ordering::Relaxed),
    );
}

/// Trims the kept pipelines to `most`, or to the last race's set with `None`, unless a scene
/// build holds them (the frame thread never waits on one; the next load trims).
fn trim_pipelines(pipelines: Option<&RacePipelines>, most: Option<usize>) {
    let Some(pipelines) = pipelines else {
        return;
    };
    let mut kept = match pipelines.try_lock() {
        Ok(kept) => kept,
        Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return,
    };
    kept.trim(most.unwrap_or(usize::MAX), most.is_none());
    PIPELINES_HELD.store(kept.pipelines(), Ordering::Relaxed);
}

/// The system asked for memory back (Android's `onLowMemory`, iOS's memory warning: winit's
/// `memory_warning`): the archive entry store is emptied and its budget set to 0 until the next
/// load derives one, and the pipelines are trimmed to the last race's set. Nothing a running
/// race reads is in either store, so this is safe at any frame.
pub(crate) fn memory_warning(pipelines: Option<&RacePipelines>) {
    let held = oag_assets::kept_reads::stats().held_bytes;
    oag_assets::kept_reads::set_budget(0);
    BUDGET.store(0, Ordering::Relaxed);
    trim_pipelines(pipelines, None);
    debug!(
        "race cache: memory warning, {} KiB of entries dropped, {} pipelines held",
        held / 1024,
        PIPELINES_HELD.load(Ordering::Relaxed)
    );
}

/// Whether a fill worker is reading entries into the store now.
#[cfg(not(target_arch = "wasm32"))]
static FILLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the fill worker is still at it, for a `--drive` script to wait on.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn is_filling() -> bool {
    FILLING.load(Ordering::Relaxed)
}

/// How many race loads have started, so a fill stops when the next one does.
static LOADS: AtomicUsize = AtomicUsize::new(0);

/// Reads the archive entries the last race loads named into the store, on a worker, as a race is
/// left for the menus (finished, or quit from its pause menu: `Session::leave_race`) or a
/// finished tournament leg's end screens come up (`Session::build_endrace`), so the
/// entries never change while a race loads, runs or pauses, and the decode a load repeats there
/// is off every race's frames (`docs/architecture/memory.md`, "Kept across races"). A load that
/// starts while it runs stops it, and what it had not read is named again for the next.
/// Never on the web, whose budget is 0.
pub(crate) fn between_races() {
    #[cfg(not(target_arch = "wasm32"))]
    fill_on(|job| {
        std::thread::Builder::new()
            .name("race-cache fill".into())
            .spawn(job)
            .map(drop)
    });
}

/// [`between_races`] with the thread start given. The load count is read here, before the
/// worker exists: a worker that first runs after the next load began must still stop for it.
#[cfg(not(target_arch = "wasm32"))]
fn fill_on(spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>) {
    if FILLING.load(Ordering::Relaxed) || oag_assets::kept_reads::wanted() == 0 {
        return;
    }
    FILLING.store(true, Ordering::Relaxed);
    let load = LOADS.load(Ordering::Relaxed);
    let spawned = spawn(Box::new(move || {
        let started = std::time::Instant::now();
        let kept = oag_assets::kept_reads::fill(|| LOADS.load(Ordering::Relaxed) != load);
        debug!(
            "race cache: {kept} entries read into the store in {} ms, {} KiB held",
            started.elapsed().as_millis(),
            oag_assets::kept_reads::stats().held_bytes / 1024
        );
        FILLING.store(false, Ordering::Relaxed);
    }));
    if let Err(error) = spawned {
        FILLING.store(false, Ordering::Relaxed);
        debug!("race cache: no fill worker ({error}); the entries are read again next race");
    }
}

/// Runs a race scene's `build` with `pipelines` open on the thread, so its pipelines come from
/// and go back to the kept set.
pub(crate) fn build_with<R>(pipelines: Option<&RacePipelines>, build: impl FnOnce() -> R) -> R {
    let Some(pipelines) = pipelines else {
        return build();
    };
    let mut kept = pipelines.lock().unwrap_or_else(PoisonError::into_inner);
    let built = kept.build(build);
    PIPELINES_HELD.store(kept.pipelines(), Ordering::Relaxed);
    built
}

/// Runs `build`, more pipelines for the race scene last built (its foliage, compiled on a worker
/// when the player switches to depth sort), with the kept pipelines open: what the scene
/// compiled before is reused, and what `build` compiles is kept as part of that race's set.
pub(crate) fn build_more_with<R>(pipelines: &RacePipelines, build: impl FnOnce() -> R) -> R {
    let mut kept = pipelines.lock().unwrap_or_else(PoisonError::into_inner);
    let built = kept.build_more(build);
    PIPELINES_HELD.store(kept.pipelines(), Ordering::Relaxed);
    built
}

/// What the caches hold now, for the dev overlay.
pub(crate) fn caches() -> oag_present::perf::Caches {
    let kept = oag_assets::kept_reads::stats();
    let pipelines = PIPELINES_HELD.load(Ordering::Relaxed);
    oag_present::perf::Caches {
        kept: kept.held_bytes as u64 + pipelines as u64 * PIPELINE_BYTES,
        budget: BUDGET.load(Ordering::Relaxed),
        pipelines,
        memo: oag_assets::read_memo::held_bytes() as u64,
        ahead: oag_assets::read_ahead::held_bytes() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(total_gib: f64, available_gib: f64) -> Option<MemInfo> {
        let bytes = |gib: f64| (gib * GIB as f64) as u64;
        Some(MemInfo {
            total: bytes(total_gib),
            available: bytes(available_gib),
        })
    }

    #[test]
    fn the_budget_follows_the_memory_the_machine_reports() {
        // 62 GiB installed, 51 GiB available: (51 - 31) / 4, at the ceiling.
        assert_eq!(budget(info(62.0, 51.0), 0), CEILING);
        // 14.5 GiB, 10 available: (10 - 7.25) / 4 is over the ceiling too.
        assert_eq!(budget(info(14.5, 10.0), 0), CEILING);
        // 14.5 GiB, 8 available: (8 - 7.25) / 4 = 192 MiB.
        assert_eq!(budget(info(14.5, 8.0), 0), 192 * MIB);
        // 7.6 GiB, 4.5 available: (4.5 - 3.8) / 4 = 179.2 MiB, whole mebibytes.
        assert_eq!(budget(info(7.6, 4.5), 0), 179 * MIB);
        // Under the reserve: nothing.
        assert_eq!(budget(info(7.6, 2.9), 0), 0);
        assert_eq!(budget(info(7.2, 3.4), 0), 0);
        assert_eq!(budget(None, 0), 0, "no reading keeps nothing");
        // 32 GiB with 17 available: (17 - 16) / 4.
        assert_eq!(budget(info(32.0, 17.0), 0), 256 * MIB);
    }

    #[test]
    fn the_pipelines_come_first_and_the_entries_get_the_rest() {
        assert_eq!(
            split(0, 90),
            (None, 0),
            "0 keeps the last race's set, no entries"
        );
        let (most, entries) = split(256 * MIB, 90);
        assert_eq!(most, Some((256 * MIB / PIPELINE_BYTES) as usize));
        assert_eq!(entries, 256 * MIB - 90 * PIPELINE_BYTES);
        let (most, entries) = split(PIPELINE_BYTES * 10, 90);
        assert_eq!(
            (most, entries),
            (Some(10), 0),
            "a small budget holds fewer pipelines"
        );
    }

    #[test]
    fn what_the_store_holds_counts_as_available() {
        let held = 200 * MIB;
        assert_eq!(
            budget(info(32.0, 17.0), held),
            budget(info(32.0, 17.0 + 200.0 / 1024.0), 0)
        );
    }

    #[test]
    fn a_memory_warning_empties_the_entry_store() {
        oag_assets::kept_reads::set_budget(1 << 20);
        oag_assets::kept_reads::put("a.wad", "x", b"bytes".to_vec());
        assert_eq!(oag_assets::kept_reads::stats().held_bytes, 5);
        memory_warning(None);
        let stats = oag_assets::kept_reads::stats();
        assert_eq!((stats.held_bytes, stats.budget), (0, 0));
    }

    /// The next race's load starts before the fill's worker first runs.
    #[test]
    fn a_fill_stops_for_a_load_that_started_before_its_worker_ran() {
        oag_assets::kept_reads::set_budget(1 << 20);
        oag_assets::kept_reads::want("missing.wad", "x", 4);
        let mut job = None;
        fill_on(|given| {
            job = Some(given);
            Ok(())
        });
        LOADS.fetch_add(1, Ordering::Relaxed);
        job.expect("a worker for what was named")();
        assert_eq!(
            oag_assets::kept_reads::wanted(),
            1,
            "the fill stopped and named the entry again"
        );
    }

    #[test]
    fn a_given_reading_is_in_mebibytes() {
        assert_eq!(parse_given("63488,20000"), info(62.0, 20000.0 / 1024.0));
        assert_eq!(parse_given("63488"), None);
    }

    #[test]
    fn meminfo_text_is_read_in_kibibytes() {
        let text = "MemTotal:       65012124 kB\nMemFree:  1 kB\nMemAvailable:   53608672 kB\n";
        assert_eq!(
            parse_meminfo(text),
            Some(MemInfo {
                total: 65_012_124 * 1024,
                available: 53_608_672 * 1024,
            })
        );
        assert_eq!(parse_meminfo("MemTotal: 5 kB\n"), None);
    }
}

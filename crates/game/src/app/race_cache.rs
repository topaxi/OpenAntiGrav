//! What a race keeps for the next one, and how much of it: the race scene's pipelines and shader
//! modules, and the archive entries its load decoded (`docs/architecture/memory.md`, "Kept across
//! races").
//!
//! **The budget follows the machine, not the platform.** Before each race load it is derived
//! from the memory the system has available and its installed memory ([`budget`]), so a desktop
//! keeps a few hundred megabytes, a Steam Deck less, and a phone or a laptop short of memory
//! nothing; a system whose memory cannot be read (the web, where wasm memory is never handed
//! back, and a platform with no reader here) keeps no archive entries. The pipelines are kept on
//! every device that builds a race scene off the frame thread; at a byte budget of 0 they are
//! trimmed to the set the last race used, so they never hold more than a race already held.
//!
//! Nothing here is dropped mid-race: the budget is applied before a load starts, and the stores
//! change only while a load reads or a scene builds.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use log::debug;
use oag_mesh::mesh_render::KeptBuildCache;

/// The most race pipelines kept, least recently used dropped first. An HD race builds about 90
/// distinct pipelines and two circuits about 110 (`docs/architecture/load-time.md`, "Twelfth
/// round").
pub(crate) const PIPELINE_CAP: usize = 512;

/// The race scene's pipelines, kept for the life of the device that built them.
pub(crate) type RacePipelines = Arc<Mutex<KeptBuildCache>>;

/// How many pipelines [`RacePipelines`] held after the last build, for the overlay (which must
/// not wait on the lock a scene build holds).
static PIPELINES_HELD: AtomicUsize = AtomicUsize::new(0);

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
/// Android. `None` elsewhere, which keeps no archive entries.
pub(crate) fn meminfo() -> Option<MemInfo> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        None
    }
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

/// The most the archive entry store may hold on a system with `total` installed memory.
fn cap(total: u64) -> u64 {
    match total {
        t if t >= 24 * GIB => 512 * MIB,
        t if t >= 12 * GIB => 256 * MIB,
        t if t >= 6 * GIB => 128 * MIB,
        _ => 0,
    }
}

/// The archive entry store's budget: a quarter of what is available beyond a reserve of half
/// the installed memory (at least 3 GiB), within [`cap`]. `held` is what the store holds now,
/// counted as available since it is the store's to give back. A 64 GiB desktop with 51 GiB free
/// gets 512 MiB, a 16 GiB Steam Deck 256 MiB, an 8 GiB laptop at most 128 MiB and nothing under
/// 3 GiB free, a phone whose free memory stays under half its installed memory nothing.
pub(crate) fn budget(info: Option<MemInfo>, held: u64) -> u64 {
    let Some(MemInfo { total, available }) = info else {
        return 0;
    };
    let reserve = (total / 2).max(3 * GIB);
    let spare = (available + held).saturating_sub(reserve) / 4;
    // Whole mebibytes, so the overlay's budget does not move with every page the system frees.
    (spare.min(cap(total)) / MIB) * MIB
}

/// Applies this load's budget to both stores before a race load starts: the archive entries
/// are trimmed to it, and the pipelines to [`PIPELINE_CAP`], or to the last race's set when the
/// budget is 0.
pub(crate) fn before_load(pipelines: Option<&RacePipelines>) {
    let info = meminfo();
    let held = oag_assets::kept_reads::stats().held_bytes as u64;
    let bytes = budget(info, held);
    oag_assets::kept_reads::set_budget(usize::try_from(bytes).unwrap_or(usize::MAX));
    trim_pipelines(pipelines, bytes == 0);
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

/// Trims the kept pipelines to [`PIPELINE_CAP`], or to the last race's set, unless a scene build
/// holds them (the frame thread never waits on one; the next load trims).
fn trim_pipelines(pipelines: Option<&RacePipelines>, latest_only: bool) {
    let Some(pipelines) = pipelines else {
        return;
    };
    let mut kept = match pipelines.try_lock() {
        Ok(kept) => kept,
        Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return,
    };
    kept.trim(PIPELINE_CAP, latest_only);
    PIPELINES_HELD.store(kept.pipelines(), Ordering::Relaxed);
}

/// The system asked for memory back (Android's `onLowMemory`, iOS's memory warning: winit's
/// `memory_warning`): the archive entry store is emptied and its budget set to 0 until the next
/// load derives one, and the pipelines are trimmed to the last race's set. Nothing a running
/// race reads is in either store, so this is safe at any frame.
pub(crate) fn memory_warning(pipelines: Option<&RacePipelines>) {
    let held = oag_assets::kept_reads::stats().held_bytes;
    oag_assets::kept_reads::set_budget(0);
    trim_pipelines(pipelines, true);
    debug!(
        "race cache: memory warning, {} KiB of entries dropped, {} pipelines held",
        held / 1024,
        PIPELINES_HELD.load(Ordering::Relaxed)
    );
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

/// What the caches hold now, for the dev overlay.
pub(crate) fn caches() -> oag_present::perf::Caches {
    let kept = oag_assets::kept_reads::stats();
    oag_present::perf::Caches {
        kept: kept.held_bytes as u64,
        budget: kept.budget as u64,
        pipelines: PIPELINES_HELD.load(Ordering::Relaxed),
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
    fn the_budget_follows_the_machines_memory() {
        // This desktop: 62 GiB installed, 51 GiB available.
        assert_eq!(budget(info(62.0, 51.0), 0), 512 * MIB);
        // A Steam Deck: 14.5 GiB the system manages, 10 GiB available in the menus.
        assert_eq!(budget(info(14.5, 10.0), 0), 256 * MIB);
        // An 8 GiB laptop: 7.6 GiB managed.
        assert_eq!(budget(info(7.6, 4.5), 0), 128 * MIB);
        assert_eq!(
            budget(info(7.6, 2.9), 0),
            0,
            "nothing under 3 GiB available"
        );
        // A Galaxy S21: 7.2 GiB managed, under half of it free while the game runs.
        assert_eq!(budget(info(7.2, 3.4), 0), 0);
        assert_eq!(budget(None, 0), 0, "no reading keeps nothing");
        // A 32 GiB desktop with 20 GiB free: (20 - 16) / 4 = 1 GiB, capped.
        assert_eq!(budget(info(32.0, 20.0), 0), 512 * MIB);
        // Under pressure the same desktop shrinks: (17 - 16) / 4.
        assert_eq!(budget(info(32.0, 17.0), 0), 256 * MIB);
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
        oag_assets::kept_reads::put("a.wad", "x", b"bytes");
        assert_eq!(oag_assets::kept_reads::stats().held_bytes, 5);
        memory_warning(None);
        let stats = oag_assets::kept_reads::stats();
        assert_eq!((stats.held_bytes, stats.budget), (0, 0));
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

//! The driver's compiled pipelines, kept for a device and persisted between launches
//! (`docs/architecture/load-time.md`, "The persisted pipeline cache").
//!
//! [`install`] gives a device a `wgpu::PipelineCache`, loaded from a file when one is there and
//! usable. Every pipeline created afterwards passes [`handle`] as its `cache`, and [`save`] writes
//! what the driver has gathered. A device without `Features::PIPELINE_CACHE` (every backend but
//! Vulkan, and some drivers) has no cache: [`install`] returns `None` and [`handle`] stays `None`.
//!
//! **No file work on the thread that draws.** [`install`] reads the file and makes the cache on a
//! thread of its own, which the first [`handle`] waits for; dropping [`Installed`] saves on another.
//! Both are [`gpu_workers`], so the process waits for them (bounded) before it exits.
//!
//! **The file is only ever our own bytes back.** `create_pipeline_cache` is `unsafe` because a
//! driver trusts what it is handed, and wgpu's header names the adapter and driver version but
//! checks no payload. So the file wraps wgpu's data in a header of ours: a key over the adapter,
//! the driver and the build's shaders, the length, and a hash of the payload. A file that fails
//! any of the three is discarded and an empty cache is made in its place.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use oag_thread::gpu_workers;

/// The first bytes of a cache file; the digit is the wrapper's version.
const MAGIC: [u8; 8] = *b"OAGPLC01";

/// Magic, key, payload length, payload hash.
const HEADER: usize = 32;

/// A file larger than this is not read: a driver's data is a few megabytes.
const LARGEST: u64 = 64 << 20;

/// The caches of the devices that have one.
static INSTALLED: Mutex<Vec<(wgpu::Device, Arc<Entry>)>> = Mutex::new(Vec::new());

struct Entry {
    path: PathBuf,
    key: u64,
    /// Set once by the loading thread; `None` where it could make no cache.
    ready: OnceLock<Option<Ready>>,
}

struct Ready {
    cache: wgpu::PipelineCache,
    loaded: Loaded,
    /// The hash of what the file holds, so an unchanged cache is not rewritten.
    on_disk: AtomicU64,
}

impl Entry {
    /// The cache, once the loading thread has made it.
    fn ready(&self) -> Option<&Ready> {
        if let Some(ready) = self.ready.get() {
            return ready.as_ref();
        }
        let start = Instant::now();
        let ready = self.ready.wait().as_ref();
        log::debug!("pipeline cache: waited {:?} for the load", start.elapsed());
        ready
    }
}

/// Publishes "no cache" if the loading thread ends without publishing one, so nothing waits on
/// it for ever.
struct Publish(Arc<Entry>);

impl Drop for Publish {
    fn drop(&mut self) {
        let _ = self.0.ready.set(None);
    }
}

/// What [`install`] found at the cache's path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loaded {
    /// No file: the cache starts empty.
    Nothing,
    /// The file's data is in the cache.
    Bytes(usize),
    /// The file was not used, and the cache starts empty.
    Rejected(Reject),
}

/// Why a cache file is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    /// Not a cache file of this version, or too large to be one.
    NotOurs,
    /// Written for another adapter, driver or set of shaders.
    Stale,
    /// Shorter or longer than it says, or the payload does not match its hash.
    Corrupt,
    /// wgpu refused the data.
    Refused,
}

/// A device's installed cache. Dropping it forgets the cache and saves it on another thread.
#[must_use = "the cache is forgotten when this is dropped"]
#[derive(Debug)]
pub struct Installed {
    entry: Arc<Entry>,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Installed {
    /// What the file held, or `None` if no cache could be made. Waits for the load.
    #[must_use]
    pub fn loaded(&self) -> Option<Loaded> {
        self.entry.ready().map(|ready| ready.loaded)
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        installed().retain(|(_, entry)| !Arc::ptr_eq(entry, &self.entry));
        let entry = Arc::clone(&self.entry);
        #[cfg(test)]
        let delay = SAVE_DELAY.get();
        spawn("pipeline-cache-save", move || {
            #[cfg(test)]
            std::thread::sleep(delay);
            write(&entry);
        });
    }
}

/// Runs `job` on a thread the process waits for before it exits.
fn spawn(name: &'static str, job: impl FnOnce() + Send + 'static) {
    let guard = gpu_workers::Guard::enter(name);
    let started = std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            guard.hold_to_thread_end();
            job();
        });
    if let Err(error) = started {
        log::warn!("{name}: could not start a thread: {error}; no pipeline cache from it");
    }
}

// How long a test holds the loading and the saving threads back, to show who waits for whom.
#[cfg(test)]
thread_local! {
    static LOAD_DELAY: std::cell::Cell<std::time::Duration> =
        const { std::cell::Cell::new(std::time::Duration::ZERO) };
    static SAVE_DELAY: std::cell::Cell<std::time::Duration> =
        const { std::cell::Cell::new(std::time::Duration::ZERO) };
}

fn installed() -> MutexGuard<'static, Vec<(wgpu::Device, Arc<Entry>)>> {
    INSTALLED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives `device` a pipeline cache persisted under `directory`, or `None` where the device has
/// none to give. `shaders` is a digest of the build's shader sources. Returns at once: the file
/// is read on another thread.
pub fn install(
    device: &wgpu::Device,
    adapter: &wgpu::AdapterInfo,
    shaders: u64,
    directory: &Path,
) -> Option<Installed> {
    if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
        log::debug!(
            "pipeline cache: none on this device ({:?})",
            adapter.backend
        );
        return None;
    }
    let name = wgpu::util::pipeline_cache_key(adapter)?;
    let entry = Arc::new(Entry {
        path: directory.join(format!("{name}.bin")),
        key: key_of(adapter, shaders),
        ready: OnceLock::new(),
    });
    let mut all = installed();
    all.retain(|(other, _)| other != device);
    all.push((device.clone(), Arc::clone(&entry)));
    drop(all);
    let publish = Publish(Arc::clone(&entry));
    let owned = device.clone();
    #[cfg(test)]
    let delay = LOAD_DELAY.get();
    spawn("pipeline-cache-load", move || {
        #[cfg(test)]
        std::thread::sleep(delay);
        let _ = publish.0.ready.set(load(&owned, &publish.0));
    });
    Some(Installed { entry })
}

/// Reads the file, if there is a usable one, and makes the device's cache.
fn load(device: &wgpu::Device, entry: &Entry) -> Option<Ready> {
    let start = Instant::now();
    let path = &entry.path;
    let file = read(path);
    let (data, mut loaded) = match &file {
        None => (None, Loaded::Nothing),
        Some(file) => match unwrap(file, entry.key) {
            Ok(data) => (Some(data), Loaded::Bytes(data.len())),
            Err(reject) => (None, Loaded::Rejected(reject)),
        },
    };
    let mut on_disk = data.map_or(0, hash_of);
    let cache = match create(device, data) {
        Some(cache) => cache,
        None if data.is_some() => {
            loaded = Loaded::Rejected(Reject::Refused);
            on_disk = 0;
            create(device, None)?
        }
        None => return None,
    };
    if let Loaded::Rejected(reject) = loaded {
        log::debug!(
            "pipeline cache: {} not used ({reject:?}), removed",
            path.display()
        );
        let _ = std::fs::remove_file(path);
    }
    log::debug!(
        "pipeline cache: {loaded:?} from {} in {:?}",
        path.display(),
        start.elapsed()
    );
    Some(Ready {
        cache,
        loaded,
        on_disk: AtomicU64::new(on_disk),
    })
}

/// The cache every pipeline of `device` is created with, if it has one. The first call after
/// [`install`] waits for the load.
#[must_use]
pub fn handle(device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
    entry(device)?.ready().map(|ready| ready.cache.clone())
}

/// How `device`'s cache began, asked without waiting for the load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warmth {
    /// With a file's pipelines, written for this adapter, driver and build.
    Warm,
    /// Empty: no file, a file not used, no cache on this device, or none installed.
    Cold,
    /// The load has not ended yet.
    Loading,
}

/// How `device`'s cache began. Never waits for the load: [`Warmth::Loading`] until it ends.
#[must_use]
pub fn warmth(device: &wgpu::Device) -> Warmth {
    let Some(entry) = entry(device) else {
        return Warmth::Cold;
    };
    match entry.ready.get() {
        None => Warmth::Loading,
        Some(Some(Ready {
            loaded: Loaded::Bytes(bytes),
            ..
        })) if *bytes > 0 => Warmth::Warm,
        Some(_) => Warmth::Cold,
    }
}

fn entry(device: &wgpu::Device) -> Option<Arc<Entry>> {
    installed()
        .iter()
        .find(|(other, _)| other == device)
        .map(|(_, entry)| Arc::clone(entry))
}

/// Writes `device`'s cache to its file if it changed. Blocks on the file system, so call it off
/// the frame thread.
pub fn save(device: &wgpu::Device) {
    if let Some(entry) = entry(device) {
        write(&entry);
    }
}

fn write(entry: &Entry) {
    let Some(ready) = entry.ready() else {
        return;
    };
    let start = Instant::now();
    let Some(data) = ready.cache.get_data() else {
        return;
    };
    let hash = hash_of(&data);
    if ready.on_disk.load(Ordering::Relaxed) == hash {
        return;
    }
    let written = entry.path.parent().map_or(Ok(()), |directory| {
        std::fs::create_dir_all(directory)?;
        oag_io::write_shared(&entry.path, directory, wrap(&data, entry.key))
    });
    match written {
        Ok(()) => {
            ready.on_disk.store(hash, Ordering::Relaxed);
            log::debug!(
                "pipeline cache: {} bytes saved in {:?}",
                data.len(),
                start.elapsed()
            );
        }
        Err(error) => log::warn!(
            "pipeline cache: could not write {}: {error}; the next launch compiles again",
            entry.path.display()
        ),
    }
}

#[allow(unsafe_code)]
fn create(device: &wgpu::Device, data: Option<&[u8]>) -> Option<wgpu::PipelineCache> {
    // A refusal is an error scope's to catch: uncaught, it is fatal.
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    // SAFETY: `data`, when given, is the payload `unwrap` accepted, so it is byte for byte what
    // `PipelineCache::get_data` returned (length and hash) for this adapter, driver and shader
    // set (key), which `save` alone writes, atomically.
    let cache = unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("oag pipeline cache"),
            data,
            fallback: true,
        })
    };
    match pollster::block_on(scope.pop()) {
        None => Some(cache),
        Some(error) => {
            log::debug!("pipeline cache: wgpu refused it: {error}");
            None
        }
    }
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let length = std::fs::metadata(path).ok()?.len();
    if length > LARGEST {
        return Some(Vec::new());
    }
    std::fs::read(path).ok()
}

fn key_of(adapter: &wgpu::AdapterInfo, shaders: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    (
        adapter.vendor,
        adapter.device,
        &adapter.name,
        &adapter.driver,
        &adapter.driver_info,
        shaders,
    )
        .hash(&mut hasher);
    hasher.finish()
}

fn hash_of(data: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

fn wrap(data: &[u8], key: u64) -> Vec<u8> {
    let mut file = Vec::with_capacity(HEADER + data.len());
    file.extend_from_slice(&MAGIC);
    file.extend_from_slice(&key.to_le_bytes());
    file.extend_from_slice(&(data.len() as u64).to_le_bytes());
    file.extend_from_slice(&hash_of(data).to_le_bytes());
    file.extend_from_slice(data);
    file
}

fn unwrap(file: &[u8], key: u64) -> Result<&[u8], Reject> {
    let Some((header, data)) = file.split_at_checked(HEADER) else {
        return Err(Reject::NotOurs);
    };
    let word = |at: usize| {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&header[at..at + 8]);
        u64::from_le_bytes(bytes)
    };
    if header[..8] != MAGIC {
        return Err(Reject::NotOurs);
    }
    if word(8) != key {
        return Err(Reject::Stale);
    }
    if word(16) != data.len() as u64 || word(24) != hash_of(data) {
        return Err(Reject::Corrupt);
    }
    Ok(data)
}

#[cfg(test)]
mod tests;

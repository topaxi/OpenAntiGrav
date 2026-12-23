//! The one pass over a compressed `.vpk` before the game starts, for the page:
//! its seek index, built on a Web Worker and held in the module's memory
//! (`oag_disc::vpk`), which the page saves in IndexedDB and hands back on the
//! next visit. See docs/tools/web.md, "Packages".

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use oag_disc::vpk::{IndexError, Watch};
use oag_thread::counter::Counter64;

struct Running {
    task: oag_thread::Task<Result<(), IndexError>>,
    done: Arc<Counter64>,
    cancel: Arc<AtomicBool>,
    total: u64,
}

thread_local! {
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
}

fn is_vpk(path: &str) -> bool {
    oag_source::title::is_vpk(path)
}

/// The names the indexes of the picked file `name` are kept under.
pub fn index_keys(name: &str) -> Vec<String> {
    let path = super::mount_path(name);
    if !is_vpk(&path) {
        return Vec::new();
    }
    oag_disc::vpk::index_keys(std::path::Path::new(&path))
}

/// Hands back an index the page saved under `key`.
pub fn import_index(key: &str, bytes: Vec<u8>) {
    oag_disc::vpk::import_index(key, bytes);
}

/// The index under `key`, for the page to save.
pub fn export_index(key: &str) -> Option<Vec<u8>> {
    oag_disc::vpk::export_index(key)
}

/// Starts the pass `name` still needs, and says whether it needs one. A file
/// that is refused for another reason needs none: starting it says why.
pub fn prepare(name: &str) -> bool {
    let path = super::mount_path(name);
    if !is_vpk(&path) {
        return false;
    }
    let path = std::path::PathBuf::from(path);
    let total = match oag_disc::vpk::check(&path) {
        Ok(checked) if checked.index > 0 => checked.index,
        _ => return false,
    };
    let done = Arc::new(Counter64::new(0));
    let cancel = Arc::new(AtomicBool::new(false));
    let (worker_done, worker_cancel) = (done.clone(), cancel.clone());
    let task = oag_thread::Task::spawn("vpk-index", move || {
        oag_disc::vpk::index_set(
            &path,
            Watch {
                done: &worker_done,
                cancel: &worker_cancel,
            },
        )
    });
    RUNNING.set(Some(Running {
        task,
        done,
        cancel,
        total,
    }));
    true
}

/// How far the pass is, 0 to 100, or `None` once it has finished.
///
/// # Errors
/// It failed or was cancelled.
pub fn poll() -> Result<Option<u32>, wasm_bindgen::JsValue> {
    RUNNING.with_borrow_mut(|running| {
        let Some(pass) = running else {
            return Ok(None);
        };
        if !pass.task.is_finished() {
            let percent = pass.done.get().saturating_mul(100) / pass.total.max(1);
            return Ok(Some(percent.min(99) as u32));
        }
        let outcome = pass.task.join();
        *running = None;
        let why = match outcome {
            Some(Ok(Ok(()))) => return Ok(None),
            Some(Ok(Err(why))) => why.to_string(),
            _ => "the indexing worker stopped".to_string(),
        };
        let why = anyhow::anyhow!(why);
        Err(super::rejection(
            &why,
            crate::web_fault::Kind::DiscUnsupported,
        ))
    })
}

/// Asks the running pass to stop; [`poll`] then says it was cancelled.
pub fn cancel() {
    RUNNING.with_borrow(|running| {
        if let Some(pass) = running {
            pass.cancel.store(true, Ordering::Relaxed);
        }
    });
}

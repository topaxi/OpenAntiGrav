//! The Fury backdrop off another title's disc, for a style whose own source ships none of the
//! point clouds (Omega's `FURY`): `docs/ghidra/functions/ps4-omega-eu/fe-style-colours.md`,
//! "Ours".
//!
//! Finding the disc opens every image on the search path until one has the clouds, so it runs
//! on a worker and the menus are drawn without a backdrop until it lands.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use oag_ui::backdrop::Tints;

use super::fury::{self, FuryAssets};

/// Assets a worker reads off the lending disc.
#[derive(Debug)]
pub struct Lent {
    reading: Mutex<oag_thread::Task<Option<Arc<FuryAssets>>>>,
    read: OnceLock<Option<Arc<FuryAssets>>>,
}

impl Lent {
    /// Starts looking through `candidates` for the lender's disc. `tints` are the booted
    /// title's own: how bright each of its pages lets the backdrop be.
    pub fn start(candidates: Vec<PathBuf>, tints: Tints) -> Self {
        let reading = oag_thread::Task::spawn("lent-backdrop", move || {
            candidates.iter().find_map(|path| read(path, &tints))
        });
        Self {
            reading: Mutex::new(reading),
            read: OnceLock::new(),
        }
    }

    /// The assets once they are in: `None` while the worker reads, and for good where no disc
    /// has them.
    pub fn landed(&self) -> Option<&Arc<FuryAssets>> {
        if self.read.get().is_none() {
            let reading = oag_thread::lock(&self.reading).ok()?;
            if !reading.is_finished() {
                return None;
            }
        }
        self.wait()
    }

    /// [`Self::landed`], waiting for the worker: for a still, which is one picture.
    pub fn wait(&self) -> Option<&Arc<FuryAssets>> {
        self.read
            .get_or_init(|| {
                oag_thread::lock(&self.reading)
                    .ok()
                    .and_then(|mut reading| reading.join())
                    .and_then(Result::ok)
                    .flatten()
            })
            .as_ref()
    }
}

/// The backdrop off the image at `path`, or `None` where it is another title's or has no
/// clouds (a Wipeout HD without the Fury content).
fn read(path: &std::path::Path, tints: &Tints) -> Option<Arc<FuryAssets>> {
    let source = path.to_string_lossy();
    if !oag_source::title::identify(&source).is_some_and(oag_source::title::lends_fury_front_end) {
        return None;
    }
    let mut report = vec![format!("menu backdrop: lent by {source}")];
    let assets = match oag_source::title::open_source(&source, Vec::new(), Vec::new()) {
        Ok(mut opened) => fury::read(&mut opened.archives, tints.clone(), &mut report),
        Err(error) => {
            report.push(format!("menu backdrop: {source} does not open: {error:#}"));
            None
        }
    };
    for line in report {
        log::debug!("{line}");
    }
    assets
}

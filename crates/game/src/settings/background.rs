//! Writing the settings file off the frame thread, in the order asked and before the process ends.

use anyhow::{Context, Result};
use log::warn;

use super::{Settings, path, render};
use crate::save_report::{self, Retry};
use oag_ui::save_notice::Source;

/// The write [`save_in_background`] started last. Each joins the one before it, and
/// [`super::save`] joins it before writing, so no older copy lands over a newer one.
static WRITER: std::sync::Mutex<Option<oag_thread::Task<()>>> = std::sync::Mutex::new(None);

/// [`super::save`] on a thread of its own, for a change made while a frame is being drawn. A
/// write that fails is logged. The process calls [`finish_background_saves`] on its way out.
pub fn save_in_background(settings: &Settings) {
    let settings = settings.clone();
    let write_it = move || {
        if let Err(e) = write(&settings) {
            warn!("could not save the settings: {e:#}");
        }
    };
    // The browser keeps the file in `localStorage`, which a Web Worker cannot reach.
    if cfg!(target_arch = "wasm32") {
        write_it();
        return;
    }
    let mut writer = WRITER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let earlier = writer.take();
    let pending = save_report::pending(Source::Settings);
    *writer = Some(oag_thread::Task::spawn("settings-save", move || {
        let _pending = pending;
        if let Some(mut earlier) = earlier {
            let _joined = earlier.join();
        }
        write_it();
    }));
}

/// Waits for the writes [`save_in_background`] started.
pub fn finish_background_saves() {
    let task = WRITER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(mut task) = task {
        let _joined = task.join();
    }
}

/// Renders `settings` and puts them at [`path`], on the calling thread.
pub(super) fn write(settings: &Settings) -> Result<()> {
    let written = write_rendered(settings);
    match &written {
        Ok(()) => save_report::succeeded(Source::Settings),
        Err(_) => save_report::failed(Retry::Settings),
    }
    written
}

fn write_rendered(settings: &Settings) -> Result<()> {
    save_report::testing::check(Source::Settings)?;
    let Some(path) = path() else {
        return Ok(());
    };
    let text = render(settings)?;
    if let Some(parent) = path.parent() {
        crate::profile::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    crate::profile::write(&path, text).with_context(|| format!("writing {}", path.display()))
}

//! What each craft source's disc holds of a mode's own data ([`crate::boot::mode_data_held`]),
//! read on a thread of its own, once per source, for RACE REMIX's MODE row.

use std::collections::BTreeMap;

use log::warn;
use oag_thread::Task;

/// The memo, keyed by source. A disc does not change under a session, and a mod's entries are
/// not in it (they are asked of the registry each time), so nothing ever re-reads.
#[derive(Debug, Default)]
pub(crate) struct ModeData {
    held: BTreeMap<String, Vec<String>>,
    reading: Vec<(String, Task<Vec<String>>)>,
    /// How many reads have been started.
    #[cfg(test)]
    pub(crate) opens: usize,
}

impl ModeData {
    /// The entries `source`'s disc holds, or `None` while they are being read; the first ask
    /// starts the read. A title with no mode data of its own needs none.
    pub(crate) fn held(
        &mut self,
        source: &str,
        title: &'static oag_title::Title,
    ) -> Option<&[String]> {
        if title.detonator_data().is_empty() {
            return Some(&[]);
        }
        if !self.held.contains_key(source) && !self.reading.iter().any(|(s, _)| s == source) {
            #[cfg(test)]
            {
                self.opens += 1;
            }
            let path = source.to_string();
            let task = Task::spawn("remix-mode-data", move || read(&path, title));
            self.reading.push((source.to_string(), task));
        }
        self.held.get(source).map(Vec::as_slice)
    }

    /// Takes in the reads that have finished; whether any did.
    pub(crate) fn poll(&mut self) -> bool {
        let mut arrived = false;
        let mut still = Vec::new();
        for (source, mut task) in std::mem::take(&mut self.reading) {
            if !task.is_finished() {
                still.push((source, task));
                continue;
            }
            // A read that panicked or never started counts as holding nothing, and is not retried.
            let held = task.join().and_then(Result::ok).unwrap_or_default();
            self.held.insert(source, held);
            arrived = true;
        }
        self.reading = still;
        arrived
    }

    /// Waits out every read under way.
    #[cfg(test)]
    pub(crate) fn wait(&mut self) {
        while !self.reading.is_empty() {
            self.poll();
            std::thread::yield_now();
        }
    }
}

fn read(source: &str, title: &oag_title::Title) -> Vec<String> {
    match oag_source::title::open_source(source, Vec::new(), Vec::new()) {
        Ok(opened) => crate::boot::mode_data_held(&opened.archives, title),
        Err(e) => {
            warn!("{source}: {e:#}");
            Vec::new()
        }
    }
}

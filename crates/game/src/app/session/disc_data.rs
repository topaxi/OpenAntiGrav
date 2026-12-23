//! What the menus ask of a title's disc: the circuits and roster a two-title race page lists
//! ([`crate::title_lists::catalogue`]) and what the disc holds of a mode's own data
//! ([`oag_raceplay::catalogue::modes::mode_data_held`]). Each source is read once a session, on a thread of its
//! own, and kept until the mods are rebuilt: a disc does not change under a session, but the
//! catalogue is read through the enabled mods' entries. The mode data is the disc's alone (a
//! mod's is asked of the registry each time).

use std::collections::BTreeMap;

use oag_thread::prepared::Prepared;

use crate::title_lists::Catalogue;

/// What one read of a source answers.
#[derive(Debug)]
pub(crate) struct Source {
    /// The mode data the disc holds; empty for a title with none of its own.
    held: Vec<String>,
    /// The catalogue, or why it could not be read.
    catalogue: Result<Catalogue, String>,
}

/// The memo, keyed by source.
#[derive(Debug, Default)]
pub(crate) struct DiscData {
    read: BTreeMap<String, Source>,
    reading: Vec<(String, Prepared<Source>)>,
    /// How many reads have been started.
    #[cfg(test)]
    pub(crate) opens: usize,
}

impl DiscData {
    /// Starts reading `source` on a worker, unless it is read or being read.
    pub(crate) fn want(&mut self, source: &str) {
        if self.read.contains_key(source) || self.reading.iter().any(|(s, _)| s == source) {
            return;
        }
        #[cfg(test)]
        {
            self.opens += 1;
        }
        log::debug!("{source}: reading it for the menus' lists");
        let path = source.to_string();
        let read = Prepared::spawn("disc-data", move || read(&path));
        self.reading.push((source.to_string(), read));
    }

    /// The entries of `title`'s own mode data that `source`'s disc holds, or `None` while they
    /// are being read; the first ask starts the read. A title with no mode data of its own
    /// needs none.
    pub(crate) fn held(
        &mut self,
        source: &str,
        title: &'static oag_title::Title,
    ) -> Option<&[String]> {
        if title.detonator_data().is_empty() {
            return Some(&[]);
        }
        self.want(source);
        self.read.get(source).map(|read| read.held.as_slice())
    }

    /// `source`'s catalogue, or why it could not be read; `None` while it is being read. The
    /// first ask starts the read.
    pub(crate) fn catalogue(&mut self, source: &str) -> Option<Result<&Catalogue, &str>> {
        self.want(source);
        self.read
            .get(source)
            .map(|read| read.catalogue.as_ref().map_err(String::as_str))
    }

    /// [`Self::catalogue`], waiting for the read: for a launch, which was pressed on rows
    /// listed from it.
    pub(crate) fn catalogue_now(&mut self, source: &str) -> Result<&Catalogue, &str> {
        self.want(source);
        if let Some(at) = self.reading.iter().position(|(s, _)| s == source) {
            let (source, read) = self.reading.swap_remove(at);
            self.take(source, read);
        }
        match self.read.get(source) {
            Some(read) => read.catalogue.as_ref().map_err(String::as_str),
            None => Err("the disc could not be read"),
        }
    }

    fn take(&mut self, source: String, mut read: Prepared<Source>) {
        // A read that panicked or never started counts as holding nothing, and is not retried.
        let read = read.take().unwrap_or_else(|| Source {
            held: Vec::new(),
            catalogue: Err("the disc could not be read".to_string()),
        });
        self.read.insert(source, read);
    }

    /// Whether a read is under way.
    pub(crate) fn is_reading(&self) -> bool {
        !self.reading.is_empty()
    }

    /// Takes in the reads that have finished; whether any did.
    pub(crate) fn poll(&mut self) -> bool {
        let mut arrived = false;
        for (source, read) in std::mem::take(&mut self.reading) {
            if read.is_ready() {
                self.take(source, read);
                arrived = true;
            } else {
                self.reading.push((source, read));
            }
        }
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

fn read(source: &str) -> Source {
    let opened = match oag_source::title::open_source(source, Vec::new(), Vec::new()) {
        Ok(opened) => opened,
        Err(e) => {
            log::warn!("{source}: {e:#}");
            return Source {
                held: Vec::new(),
                catalogue: Err(format!("opening {source}: {e:#}")),
            };
        }
    };
    let held = oag_raceplay::catalogue::modes::mode_data_held(&opened.archives, opened.title);
    let catalogue = crate::title_lists::catalogue_of(source, opened).map_err(|e| format!("{e:#}"));
    Source { held, catalogue }
}

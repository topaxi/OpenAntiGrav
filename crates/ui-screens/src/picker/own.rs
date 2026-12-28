//! Entries the source appends after the disc's own, and the line that says why one cannot be
//! confirmed.

use super::{Entry, Picker};

impl Picker {
    /// Adds entries after the ones the screen was built with: `reason`, where given, is the one
    /// line shown while the entry is selected, and the entry cannot be confirmed. The selection
    /// stays on its entry, or moves to `selected` where that is one of the new ones.
    pub fn append(&mut self, rows: Vec<(Entry, Option<String>)>, selected: Option<&str>) {
        for (entry, reason) in rows {
            if self.reasons.len() < self.entries.len() {
                self.reasons.resize(self.entries.len(), None);
            }
            let chosen = selected == Some(entry.id.as_str());
            self.entries.push(entry);
            self.reasons.push(reason);
            if chosen {
                self.index = self.entries.len() - 1;
                self.since_selection = 0.0;
            }
        }
    }

    /// The line of each entry that cannot be confirmed, in entry order ([`Self::unavailable`]).
    #[must_use]
    pub fn with_reasons(mut self, reasons: Vec<Option<String>>) -> Self {
        self.reasons = reasons;
        self
    }

    /// How strongly entry `index` is drawn: its list name, and its preview pictures while it
    /// is selected. An entry that cannot be confirmed is dimmed.
    #[must_use]
    pub fn entry_alpha(&self, index: usize) -> f32 {
        if self.reasons.get(index).is_some_and(Option::is_some) {
            super::body::UNAVAILABLE_ALPHA
        } else {
            1.0
        }
    }

    /// Why the selected entry cannot be confirmed, where it cannot.
    #[must_use]
    pub fn unavailable(&self) -> Option<&str> {
        self.reasons.get(self.index)?.as_deref()
    }
}

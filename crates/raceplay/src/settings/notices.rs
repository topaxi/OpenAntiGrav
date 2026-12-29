//! The `[notices]` section: which boot-time messages the player asked not to see again
//! (`docs/architecture/menus.md`, "Boot notices").

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The `[notices]` table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notices {
    /// One key per message and detail the player chose OK, DON'T SHOW AGAIN on. A message
    /// with a detail not listed here is shown again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub dismissed: BTreeSet<String>,
}

impl Notices {
    /// Whether nothing was dismissed, so the table stays out of the file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.dismissed.is_empty()
    }
}

/// A settings file's `[notices]` table and nothing else of it, for a build that writes the
/// file section by section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    #[serde(default)]
    pub notices: Notices,
}

impl Section {
    /// What `text` holds; nothing dismissed where it does not read.
    #[must_use]
    pub fn read(text: &str) -> Self {
        toml::from_str(text).unwrap_or_default()
    }
}

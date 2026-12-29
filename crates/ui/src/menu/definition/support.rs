//! What a host of the menus can serve, as data, and the pass that takes the rest
//! out of a built tree (`docs/architecture/menus.md`, "A host that serves less").
//!
//! A row's need is what it already is: the setting it edits, the action it fires
//! or the page it opens ([`key`]). A desktop serves everything but the rows that
//! say [`only_where_named`](super::super::RowMeta::only_where_named); a port
//! names the keys it serves in a list of its own, so a row nobody decided on is
//! left out.

use std::collections::{BTreeMap, BTreeSet};

use super::{Definition, Entry, RowMeta};

/// The key of a row, `None` for BACK, which follows its page.
///
/// `setting:<key>` for a choice or a switch, `action:<name>` for a row that
/// fires one, `page:<id>` for a row that opens a page (several pages edit the
/// same setting, so the page is what tells them apart), `binding` for any button
/// binding and `inert` for a row with nothing behind it.
#[must_use]
pub fn key(definition: &Definition, entry: &Entry) -> Option<String> {
    Some(match entry {
        Entry::Choice { setting, .. }
        | Entry::Toggle { setting, .. }
        | Entry::Shortcut { setting, .. } => {
            format!("setting:{setting}")
        }
        Entry::Run { action, .. } => format!("action:{}", action.name()),
        Entry::Submenu { target, .. } => format!("page:{}", definition.pages[*target].id),
        Entry::Binding { .. } => "binding".to_string(),
        Entry::Inert { .. } => "inert".to_string(),
        Entry::Back { .. } => return None,
    })
}

/// What a host serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Support {
    /// `None` serves every key but those of [`RowMeta::only_where_named`] rows.
    serves: Option<BTreeSet<String>>,
    /// Keys a listing host has decided against, each with why.
    lacks: BTreeMap<String, String>,
    /// Whether the host draws the front end's own selection screens, where TEAM,
    /// VARIANT and TRACK are picked on a title that authors them
    /// ([`Definition::drop_rows_picked_on_screen`]).
    selection_screens: bool,
}

/// A line of a support list that does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {problem}")]
pub struct BadSupport {
    /// Counted from 1.
    pub line: usize,
    /// What is wrong.
    pub problem: String,
}

impl Support {
    /// Every row, and the selection screens.
    #[must_use]
    pub fn desktop() -> Self {
        Self {
            serves: None,
            lacks: BTreeMap::new(),
            selection_screens: true,
        }
    }

    /// A port's list, one statement per line: `serves <key>`, `lacks <key> <why>`
    /// and `no-selection-screens`; blank lines and `#` comments are skipped.
    ///
    /// # Errors
    ///
    /// A line that is none of those, a key stated twice, or a `lacks` with no
    /// reason.
    pub fn parse(text: &str) -> Result<Self, BadSupport> {
        let mut serves = BTreeSet::new();
        let mut lacks = BTreeMap::new();
        let mut selection_screens = true;
        for (number, line) in text.lines().enumerate() {
            let bad = |problem: String| BadSupport {
                line: number + 1,
                problem,
            };
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line == "no-selection-screens" {
                selection_screens = false;
                continue;
            }
            let mut words = line.splitn(3, char::is_whitespace);
            let (verb, key, why) = (words.next(), words.next(), words.next());
            let Some(key) = key else {
                return Err(bad(format!("{line:?} names no key")));
            };
            if serves.contains(key) || lacks.contains_key(key) {
                return Err(bad(format!("{key} is stated twice")));
            }
            match (verb, why.map(str::trim)) {
                (Some("serves"), None) => {
                    serves.insert(key.to_string());
                }
                (Some("lacks"), Some(why)) if !why.is_empty() => {
                    lacks.insert(key.to_string(), why.to_string());
                }
                _ => return Err(bad(format!("{line:?} is not `serves` or `lacks <why>`"))),
            }
        }
        Ok(Self {
            serves: Some(serves),
            lacks,
            selection_screens,
        })
    }

    /// Whether the list says anything about `key`; a desktop does about all.
    #[must_use]
    pub fn decided(&self, key: &str) -> bool {
        match &self.serves {
            None => true,
            Some(serves) => serves.contains(key) || self.lacks.contains_key(key),
        }
    }

    fn keeps(&self, key: &str, only_where_named: bool) -> bool {
        match &self.serves {
            None => !only_where_named,
            Some(serves) => serves.contains(key),
        }
    }
}

impl Definition {
    /// The host's part of a title's trims: the rows picked on the front end's
    /// selection screens, for a host that draws them, then
    /// [`Self::keep_served`].
    pub fn adapt_to_host(&mut self, title: &oag_title::Title, support: &Support) {
        self.drop_rows_the_title_has_no_list_for(title);
        if support.selection_screens {
            self.drop_rows_the_screens_pick(title);
        }
        self.keep_served(support);
    }

    /// Takes out every row `support` does not serve. A page this empties (nothing
    /// left but BACK) takes the rows that open it with it, and theirs, until
    /// nothing changes. Rows attached to a dropped row go with it.
    ///
    /// A page that had nothing to begin with is left alone.
    pub fn keep_served(&mut self, support: &Support) {
        let keys: Vec<Vec<Option<String>>> = self
            .pages
            .iter()
            .map(|page| page.entries.iter().map(|entry| key(self, entry)).collect())
            .collect();
        let mut emptied = BTreeSet::new();
        for (index, (page, keys)) in self.pages.iter_mut().zip(&keys).enumerate() {
            let mut rows = keys.iter();
            let mut changed = false;
            page.retain_rows_with(|_, meta: &RowMeta| {
                let kept = rows
                    .next()
                    .and_then(Option::as_deref)
                    .is_none_or(|key| support.keeps(key, meta.only_where_named));
                changed |= !kept;
                kept
            });
            if changed && page.is_bare() {
                emptied.insert(index);
            }
        }
        let ids: Vec<String> = self.pages.iter().map(|page| page.id.clone()).collect();
        while !emptied.is_empty() {
            let dead = std::mem::take(&mut emptied);
            for (index, page) in self.pages.iter_mut().enumerate() {
                let mut changed = false;
                page.retain_rows_with(|entry, _| {
                    let kept = match entry {
                        Entry::Submenu { target, .. } => !dead.contains(target),
                        Entry::Run { action, .. } => action
                            .opens_page()
                            .is_none_or(|id| !dead.iter().any(|&at| ids[at] == id)),
                        _ => true,
                    };
                    changed |= !kept;
                    kept
                });
                if changed && page.is_bare() {
                    emptied.insert(index);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

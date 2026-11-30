//! Which of the files handed to the web page together is opened. Compiled on
//! every target so it runs under `cargo nextest`; the page's calls are in
//! `app::web`. See `docs/tools/web.md`, "Packages".

use std::path::PathBuf;

use oag_source::source::{is_listed, is_listed_ps4_package};

/// What files handed over together boot as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// Open this one; its reader finds the patch or DLC among the others.
    Boot(PathBuf),
    /// A PS4 package with no base to open: a patch alone, or another title's
    /// base without its patch.
    NeedsPair(PathBuf),
}

/// Which of `picked` to open, by the same two rules that decide which files of
/// a directory are rows of their own. A PS4 partner may also be a file handed
/// over earlier, so the answer can name one that is not in `picked`. Without a
/// row of its own among them, the last file is opened, to be refused or read as
/// it is. `None` for an empty set.
#[must_use]
pub fn primary_of(picked: &[PathBuf]) -> Option<Picked> {
    if let Some(package) = picked
        .iter()
        .find(|path| oag_disc::ps4_pkg::category(path).is_some())
    {
        let set = oag_disc::ps4_pkg::set::siblings(package);
        return Some(match set.into_iter().find(|p| is_listed_ps4_package(p)) {
            Some(base) => Picked::Boot(base),
            None => Picked::NeedsPair(package.clone()),
        });
    }
    picked
        .iter()
        .rev()
        .find(|path| is_listed(path))
        .or_else(|| picked.last())
        .cloned()
        .map(Picked::Boot)
}

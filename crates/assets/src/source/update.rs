//! Mounting an archive out of an [`UpdateFolder`](super::UpdateFolder).

use std::sync::Mutex;

use crate::{Container, Error, Result};

/// Says once per folder that an update is left out: a launch opens its source several times.
pub(super) fn report(root: &str, source: &str, error: &Error) {
    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut said = SAID
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let level = if said.iter().any(|folder| folder == root) {
        log::Level::Debug
    } else {
        said.push(root.to_string());
        log::Level::Warn
    };
    log::log!(
        level,
        "{root}: this update is not used, {source} opens without it: {error}"
    );
}

/// Opens `spec`, refusing what is not a whole PSARC (`docs/formats/hd-updates.md`, "A damaged
/// update").
///
/// An ordinary open is not enough: bytes without the PSARC magic are read as a WAD, which can
/// accept garbage, and a copy cut short parses its table of contents and fails later, mid-race.
pub(super) fn mount(spec: &str) -> Result<Container> {
    let damaged = |reason: &str| Error::DamagedUpdate {
        archive: spec.to_string(),
        reason: reason.to_string(),
    };
    match Container::open(spec)? {
        Container::Psarc(archive) if archive.is_whole() => Ok(Container::Psarc(archive)),
        Container::Psarc(_) => Err(damaged("the file is cut short")),
        Container::Wad(_) => Err(damaged("not a PSARC archive")),
    }
}

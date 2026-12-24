//! A disc game's installed update lying beside the image being added: a `PARAM.SFO` folder of
//! `CATEGORY` `GD` with the image's serial (`docs/ui/launcher.md`, "HD's update"). The engine looks
//! for it beside the image ([`oag_source::source::ps3_updates`]), so it goes where the image goes.

use std::path::{Path, PathBuf};

use oag_disc::DiscImage;

/// An update folder to take along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    /// The folder, beside its image.
    pub folder: PathBuf,
    /// The release it updates.
    serial: String,
}

impl Update {
    /// Whether `path` is an update of the same release: what the copy is checked against before it
    /// is placed.
    #[must_use]
    pub fn is_at(&self, path: &Path) -> bool {
        oag_source::source::ps3_update_of(path).is_some_and(|u| u.serial == self.serial)
    }
}

/// The update right beside each disc image of `files`, unless the games folder `games` already
/// holds one for that release, which then stays as it is. A linked folder is not beside anything.
///
/// Reads the files' headers, so: a worker.
#[must_use]
pub fn updates_beside(files: &[PathBuf], games: &Path) -> Vec<Update> {
    let mut found: Vec<Update> = Vec::new();
    let held = oag_source::source::ps3_updates_in(games);
    for file in files {
        let Some(beside) = file.parent() else {
            continue;
        };
        let mut updates = oag_source::source::ps3_updates_in(beside);
        if updates.is_empty() {
            continue;
        }
        let Some(serial) = DiscImage::open(file)
            .and_then(|mut disc| disc.identify())
            .ok()
            .and_then(|info| info.serial)
        else {
            continue;
        };
        updates.retain(|u| u.serial == serial);
        updates.sort_by(|a, b| a.root.cmp(&b.root));
        let Some(update) = updates
            .into_iter()
            .map(|u| PathBuf::from(u.root))
            .find(|root| std::fs::symlink_metadata(root).is_ok_and(|m| m.is_dir()))
        else {
            continue;
        };
        if held.iter().any(|u| u.serial == serial) {
            log::info!(
                "{}: the games folder already has an update for {serial}, which stays",
                update.display()
            );
        } else if !found.iter().any(|u| u.serial == serial) {
            found.push(Update {
                folder: update,
                serial,
            });
        }
    }
    found
}

//! The update lying beside the game being added, which goes where the game goes
//! (`docs/ui/launcher.md`, "HD's update" and "Omega's update"): for a disc image a `PARAM.SFO`
//! folder of `CATEGORY` `GD` with its serial ([`oag_source::source::ps3_updates`]), for a PS4 base
//! package the patch packages of its title.

use std::path::{Path, PathBuf};

use oag_disc::DiscImage;

/// An update to take along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    /// The folder or the patch package, beside its game.
    pub path: PathBuf,
    /// The release it updates.
    serial: String,
    /// A PS4 patch package, not a disc game's folder.
    package: bool,
}

impl Update {
    /// Whether `path` is an update of the same release: what the copy is checked against before it
    /// is placed.
    #[must_use]
    pub fn is_at(&self, path: &Path) -> bool {
        if self.package {
            is_patch_of(path, &self.serial)
        } else {
            oag_source::source::ps3_update_of(path).is_some_and(|u| u.serial == self.serial)
        }
    }
}

fn is_patch_of(path: &Path, serial: &str) -> bool {
    oag_disc::ps4_pkg::category(path).is_some_and(|c| c == "gp")
        && oag_disc::ps4_pkg::title_id(path).is_some_and(|id| id == serial)
}

/// The patch packages beside the base package `base` that are not already among `files`, unless
/// `games` holds a patch of that title.
fn patches_beside(base: &Path, files: &[PathBuf], games: &Path, found: &mut Vec<Update>) {
    let Some(serial) = oag_disc::ps4_pkg::title_id(base) else {
        return;
    };
    let patches: Vec<PathBuf> = oag_disc::ps4_pkg::set::siblings(base)
        .into_iter()
        .filter(|p| !files.contains(p) && is_patch_of(p, &serial))
        .filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file()))
        .collect();
    if patches.is_empty() {
        return;
    }
    let held = oag_source::source::ps4_patches_in(games)
        .iter()
        .any(|(_, id)| *id == serial);
    if held {
        log::info!("the games folder already has an update for {serial}, which stays");
        return;
    }
    for path in patches {
        if !found.iter().any(|u| u.path == path) {
            found.push(Update {
                path,
                serial: serial.clone(),
                package: true,
            });
        }
    }
}

/// The update right beside each game of `files`, unless the games folder `games` already
/// holds one for that release, which then stays as it is. A linked folder is not beside anything.
///
/// Reads the files' headers, so: a worker.
#[must_use]
pub fn updates_beside(files: &[PathBuf], games: &Path) -> Vec<Update> {
    let mut found: Vec<Update> = Vec::new();
    let held = oag_source::source::ps3_updates_in(games);
    for file in files {
        if oag_source::source::is_listed_ps4_package(file) {
            patches_beside(file, files, games, &mut found);
            continue;
        }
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
                path: update,
                serial,
                package: false,
            });
        }
    }
    found
}

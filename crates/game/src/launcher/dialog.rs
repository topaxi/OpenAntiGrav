//! The system's own file window, and the folder window: what ADD A GAME and OPEN GAMES FOLDER
//! ask of the desktop. Both block, so both are called from a worker.

use std::path::{Path, PathBuf};

/// How a file window ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Picked {
    /// The player chose these files.
    Files(Vec<PathBuf>),
    /// The player closed it.
    Nothing,
    /// There is no file window on this system.
    Unavailable,
}

/// The file window, asking for game files. Several may be chosen: Omega is two.
///
/// On Linux a closed window and a missing desktop portal both return nothing; one that returns
/// within [`TOO_FAST`] was never shown, and says so.
#[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
#[must_use]
pub fn pick_files(title: &str) -> Picked {
    let started = std::time::Instant::now();
    let chosen = pollster::block_on(
        rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter("Game files", &["chd", "iso", "vpk", "zip", "pkg"])
            .pick_files(),
    );
    match chosen {
        Some(files) if !files.is_empty() => {
            Picked::Files(files.iter().map(|f| f.path().to_path_buf()).collect())
        }
        _ if cfg!(target_os = "linux") && started.elapsed() < TOO_FAST => Picked::Unavailable,
        _ => Picked::Nothing,
    }
}

/// No hand closes a window this fast.
#[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
const TOO_FAST: std::time::Duration = std::time::Duration::from_millis(200);

#[cfg(any(target_os = "android", target_os = "ios", target_arch = "wasm32"))]
#[must_use]
pub fn pick_files(_title: &str) -> Picked {
    Picked::Unavailable
}

/// Makes `folder` and shows it in the system's file manager. `false` when it could not.
#[must_use]
pub fn open_folder(folder: &Path) -> bool {
    if std::fs::create_dir_all(folder).is_err() {
        return false;
    }
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(folder)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|mut child| {
            // Reaped on a thread of its own: an opener may stay up for a while.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        })
        .is_ok()
}

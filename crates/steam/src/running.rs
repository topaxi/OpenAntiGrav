//! Whether Steam is running, which decides if its files may be written.
//!
//! Steam reads `shortcuts.vdf` at start and rewrites it from memory on exit, so
//! a change made while it runs is lost or, worse, clobbers Steam's own.

use std::fs;
use std::path::{Path, PathBuf};

/// Where to look.
#[derive(Debug, Clone)]
pub struct Probe {
    /// Files that hold Steam's pid (`~/.steam/steam.pid`).
    pub pid_files: Vec<PathBuf>,
    /// The process table: `/proc`.
    pub proc: PathBuf,
}

impl Probe {
    /// The real machine's.
    #[must_use]
    pub fn system(home: &Path) -> Self {
        Self {
            pid_files: vec![
                home.join(".steam/steam.pid"),
                home.join(".var/app/com.valvesoftware.Steam/.steam/steam.pid"),
            ],
            proc: PathBuf::from("/proc"),
        }
    }

    /// Whether a Steam client process is alive: one a pid file names, or any
    /// process called `steam`.
    #[must_use]
    pub fn steam_running(&self) -> bool {
        let named = self.pid_files.iter().any(|file| {
            fs::read_to_string(file)
                .ok()
                .and_then(|t| t.trim().parse::<u32>().ok())
                .is_some_and(|pid| self.is_steam(pid))
        });
        named || self.scan()
    }

    fn is_steam(&self, pid: u32) -> bool {
        fs::read_to_string(self.proc.join(pid.to_string()).join("comm"))
            .is_ok_and(|comm| comm.trim() == "steam")
    }

    fn scan(&self) -> bool {
        let Ok(dir) = fs::read_dir(&self.proc) else {
            return false;
        };
        dir.flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
            .any(|pid| self.is_steam(pid))
    }
}

/// Whether this process was started by Steam (a shortcut or a library game),
/// which means Steam is running even where `/proc` cannot show it.
#[must_use]
pub fn started_by_steam(var: impl Fn(&str) -> Option<String>) -> bool {
    ["SteamAppId", "SteamGameId"]
        .iter()
        .any(|name| var(name).is_some_and(|v| !v.is_empty()))
}

/// Whether a game Steam started on a Linux desktop should draw through X11 (XWayland) rather
/// than Wayland. Steam Input feeds a game's controller configuration to its virtual pad only
/// while it sees the game's window focused, and it cannot see a native Wayland window, so the pad
/// reports nothing (`docs/tools/gamepads.md`, "Steam Input on Linux").
///
/// True when Steam started the process, the session has both a Wayland display and an X display
/// to fall back to, it is not gamescope's (Steam Deck game mode, which sets
/// `GAMESCOPE_WAYLAND_DISPLAY` and has its own focus), and `OAG_WAYLAND=1` does not keep Wayland.
#[must_use]
pub fn x11_for_steam_input(var: impl Fn(&str) -> Option<String>) -> bool {
    let set = |name: &str| var(name).is_some_and(|v| !v.is_empty());
    started_by_steam(&var)
        && set("WAYLAND_DISPLAY")
        && set("DISPLAY")
        && !set("GAMESCOPE_WAYLAND_DISPLAY")
        && var("OAG_WAYLAND").as_deref() != Some("1")
}

#[cfg(test)]
mod tests;

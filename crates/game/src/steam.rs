//! A title in the player's Steam library as a non-Steam game.
//!
//! The format work is [`oag_steam`]; this is what only the composition root
//! knows: which titles are installed, what id each goes by, and which program
//! and artwork a shortcut points at. `docs/tools/steam.md` is the user guide.

pub mod artwork;

use std::path::{Path, PathBuf};

use oag_steam::{Account, Choice, Install, Probe, Spec, Steam};

use crate::launcher::Candidate;

/// The id a title goes by in a shortcut and on the command line:
/// [`oag_title::Title::slug`] and the platform in lowercase, so Pulse on PSP
/// and on PS2 differ (`wipeout-pulse-psp`). `None` for a row that is not
/// playable. Nothing in it depends on where the image is, so it survives an
/// update and a moved disc.
#[must_use]
pub fn title_id(row: &Candidate) -> Option<String> {
    let title = row.playable()?;
    let slug = title.slug();
    Some(match row.platform {
        oag_disc::Platform::Unknown => slug,
        platform => format!("{slug}-{}", platform.to_string().to_lowercase()),
    })
}

/// Why an id names nothing to start.
#[derive(Debug, PartialEq, Eq)]
pub struct NotInstalled {
    /// What was asked for.
    pub asked: String,
    /// The ids that would have worked.
    pub available: Vec<String>,
}

impl std::fmt::Display for NotInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.available.is_empty() {
            write!(
                f,
                "no title {:?}: no playable image was found on the search path",
                self.asked
            )
        } else {
            write!(
                f,
                "no installed title {:?}; installed: {}",
                self.asked,
                self.available.join(", ")
            )
        }
    }
}

impl std::error::Error for NotInstalled {}

/// The first playable row of title `id`, in the survey's order (known names
/// first), which is the image a plain boot would open.
///
/// # Errors
///
/// No playable row has that id.
pub fn resolve<'a>(id: &str, rows: &'a [Candidate]) -> Result<&'a Candidate, NotInstalled> {
    rows.iter()
        .find(|row| title_id(row).as_deref() == Some(id))
        .ok_or_else(|| NotInstalled {
            asked: id.to_string(),
            available: ids(rows),
        })
}

/// Every id the playable rows go by, once each.
#[must_use]
pub fn ids(rows: &[Candidate]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in rows.iter().filter_map(title_id) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// The shortcut for `row`, pointing at `program`.
///
/// Inside an AppImage the running executable is a temporary mount that is gone
/// when the process ends, so the shortcut names the AppImage file
/// (`appimage`); a build run from its own folder names the executable. The
/// start directory is the AppImage's folder, or for a plain build the folder it
/// was added from, where the image search looks first. A shortcut started on a Deck's
/// 64-bit client runs in a container where an AppImage cannot mount itself, so
/// an AppImage's launch options carry `APPIMAGE_EXTRACT_AND_RUN=1`
/// (`docs/tools/packaging.md`).
#[must_use]
pub fn spec_for(
    row: &Candidate,
    appimage: Option<&Path>,
    current_exe: &Path,
    cwd: Option<&Path>,
) -> Option<Spec> {
    let id = title_id(row)?;
    let title = row.playable()?;
    let program = appimage.unwrap_or(current_exe);
    let name = if title.released.len() > 1 && row.platform != oag_disc::Platform::Unknown {
        format!("{} ({})", title.name, row.platform)
    } else {
        title.name.to_string()
    };
    Some(Spec {
        name,
        exe: program.display().to_string(),
        start_dir: start_dir(appimage.is_some(), program, cwd),
        args: Vec::new(),
        env: if appimage.is_some() {
            vec!["APPIMAGE_EXTRACT_AND_RUN=1".to_string()]
        } else {
            Vec::new()
        },
        title_id: id,
        icon: String::new(),
    })
}

/// Where the shortcut starts: an AppImage's own folder (the search looks
/// beside it), else the folder it was added from, because a plain build finds
/// `data/images/` relative to where the player runs it.
fn start_dir(is_appimage: bool, program: &Path, cwd: Option<&Path>) -> String {
    let folder = if is_appimage { None } else { cwd };
    folder
        .or_else(|| program.parent())
        .map_or_else(String::new, |p| p.display().to_string())
}

/// Why no shortcut can be written.
#[derive(Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// No Steam install was found.
    NoSteam,
    /// Steam is installed and has never been signed in on this machine.
    NoAccount,
    /// Several accounts and nothing says which; `--steam-account` names one.
    Several(Vec<(u32, Option<String>)>),
    /// `--steam-account` names an account this install does not have.
    UnknownAccount(u32),
}

impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSteam => write!(f, "no Steam installation was found"),
            Self::NoAccount => write!(f, "Steam has no signed-in account on this machine yet"),
            Self::Several(list) => {
                write!(f, "several Steam accounts: ")?;
                for (i, (id, name)) in list.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    match name {
                        Some(name) => write!(f, "{id} ({name})")?,
                        None => write!(f, "{id}")?,
                    }
                }
                write!(f, "; pick one with --steam-account <number>")
            }
            Self::UnknownAccount(id) => write!(f, "this Steam install has no account {id}"),
        }
    }
}

impl std::error::Error for Unavailable {}

/// The Steam install and account a shortcut would go to.
///
/// The first install that has an account wins (the native install before a
/// Flatpak one); within it `account` names one, else the only or most recently
/// signed-in account is used.
///
/// # Errors
///
/// There is no install, no account, or no way to tell which account.
pub fn connect(
    home: &Path,
    data_home: Option<&Path>,
    account: Option<u32>,
    probe: Probe,
) -> Result<Steam, Unavailable> {
    let installs = Install::discover(home, data_home);
    if installs.is_empty() {
        return Err(Unavailable::NoSteam);
    }
    for install in installs {
        let accounts = install.accounts();
        if accounts.is_empty() {
            continue;
        }
        let account = match account {
            Some(id) => accounts
                .into_iter()
                .find(|a| a.id == id)
                .ok_or(Unavailable::UnknownAccount(id))?,
            None => match oag_steam::install::choose(accounts) {
                Choice::One(a) => a,
                Choice::Ask(list) => {
                    return Err(Unavailable::Several(
                        list.into_iter().map(|a| (a.id, a.name)).collect(),
                    ));
                }
                Choice::None => continue,
            },
        };
        return Ok(Steam {
            install,
            account,
            probe,
            allow_running: false,
        });
    }
    Err(Unavailable::NoAccount)
}

/// [`connect`] for this machine and this run.
///
/// # Errors
///
/// As [`connect`].
pub fn connect_here(account: Option<u32>) -> Result<Steam, Unavailable> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or(Unavailable::NoSteam)?;
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    connect(&home, data_home.as_deref(), account, Probe::system(&home))
}

/// The AppImage file this run came from, if it is one.
#[must_use]
pub fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Whether this process was started by Steam, so Steam is running whatever
/// `/proc` shows (a sandbox hides it).
#[must_use]
pub fn started_by_steam() -> bool {
    oag_steam::running::started_by_steam(|name| std::env::var(name).ok())
}

/// What an Add or Remove came to, for a screen or a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// A new shortcut. Steam shows it after a restart.
    Added,
    /// The shortcut was already there and was brought up to date.
    Updated,
    /// The shortcut was already there and right.
    AlreadyAdded,
    /// The shortcut is gone.
    Removed,
    /// There was no shortcut to remove.
    NotAdded,
    /// Steam is running; nothing was written.
    SteamRunning,
    /// Nothing was written, and why.
    Failed(String),
}

impl Report {
    /// The string-table id of the line a screen shows for this.
    #[must_use]
    pub fn string_id(&self) -> &'static str {
        match self {
            Self::Added => "OAG_STEAM_ADDED",
            Self::Updated => "OAG_STEAM_UPDATED",
            Self::AlreadyAdded => "OAG_STEAM_ALREADY",
            Self::Removed => "OAG_STEAM_REMOVED",
            Self::NotAdded => "OAG_STEAM_NOT_ADDED",
            Self::SteamRunning => "OAG_STEAM_RUNNING",
            Self::Failed(_) => "OAG_STEAM_FAILED",
        }
    }
}

/// Registers `row`'s title with `steam`, artwork included.
#[must_use]
pub fn add(steam: &Steam, row: &Candidate) -> Report {
    let Ok(current) = std::env::current_exe() else {
        return Report::Failed("this program's own path is unknown".into());
    };
    let cwd = std::env::current_dir().ok();
    let Some(spec) = spec_for(row, appimage().as_deref(), &current, cwd.as_deref()) else {
        return Report::Failed("that title is not installed".into());
    };
    if !steam.allow_running && started_by_steam() {
        return Report::SteamRunning;
    }
    let art = artwork::build(&row.source);
    match steam.add(&spec, &art) {
        Ok(added) => {
            for warning in &added.warnings {
                log::warn!("steam: {warning}");
            }
            touch_layout(steam, &added.name);
            match added.change {
                oag_steam::Change::Added => Report::Added,
                oag_steam::Change::Updated => Report::Updated,
                oag_steam::Change::Unchanged => Report::AlreadyAdded,
            }
        }
        Err(oag_steam::Error::SteamRunning) => Report::SteamRunning,
        Err(why) => Report::Failed(why.to_string()),
    }
}

/// Gives the shortcut a Steam Input layout with Touchscreen Native Support, so touch reaches the
/// game as touch (`docs/tools/steam.md`, "Touchscreen"). Never stops the shortcut being added.
fn touch_layout(steam: &Steam, name: &str) {
    use oag_steam::layout::{self, Outcome};
    match layout::install(&steam.install.root, steam.account.id, name) {
        Ok(Outcome::Generated) => log::info!("steam: {name}: native touchscreen layout written"),
        Ok(Outcome::NoTemplate) => log::info!(
            "steam: {name}: no native touch layout written: this Steam has no gamepad template"
        ),
        Ok(Outcome::Present) => {}
        Err(why) => log::warn!("steam: {name}: touch layout not written: {why}"),
    }
}

/// Takes `id`'s shortcut out of `steam`.
#[must_use]
pub fn remove(steam: &Steam, id: &str) -> Report {
    if !steam.allow_running && started_by_steam() {
        return Report::SteamRunning;
    }
    match steam.remove(id) {
        Ok(true) => Report::Removed,
        Ok(false) => Report::NotAdded,
        Err(oag_steam::Error::SteamRunning) => Report::SteamRunning,
        Err(why) => Report::Failed(why.to_string()),
    }
}

/// Whether `id` has a shortcut; reads only.
#[must_use]
pub fn registered(steam: &Steam, id: &str) -> bool {
    steam.registered(id).unwrap_or(false)
}

/// The account list of a refused choice, for a message.
#[must_use]
pub fn account_label(account: &Account) -> String {
    match &account.name {
        Some(name) => format!("{} ({name})", account.id),
        None => account.id.to_string(),
    }
}

#[cfg(test)]
mod tests;

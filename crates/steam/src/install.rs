//! Finding a Steam install and the accounts that have used it.

use std::fs;
use std::path::{Path, PathBuf};

/// The difference between a SteamID64 and the account number `userdata` uses.
const STEAM_ID_BASE: u64 = 76_561_197_960_265_728;

/// A Steam installation: the folder that holds `userdata`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The folder, symlinks resolved.
    pub root: PathBuf,
}

/// One account's `userdata` folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The account number, the folder's name.
    pub id: u32,
    /// `userdata/<id>`.
    pub dir: PathBuf,
    /// The name the login screen shows, when `loginusers.vdf` has one.
    pub name: Option<String>,
    /// Whether `loginusers.vdf` marks it the most recent login.
    pub most_recent: bool,
}

/// Which account to write to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Exactly one account is the right one.
    One(Account),
    /// There is more than one and nothing says which; the user must.
    Ask(Vec<Account>),
    /// The install has no account folder: Steam has never been signed in.
    None,
}

impl Install {
    /// Every install under `home` (and `data_home`, `$XDG_DATA_HOME`), once
    /// each: `~/.steam/steam` and `~/.local/share/Steam` are usually the same
    /// folder and count as one.
    #[must_use]
    pub fn discover(home: &Path, data_home: Option<&Path>) -> Vec<Self> {
        let mut candidates = Vec::new();
        if let Some(data) = data_home {
            candidates.push(data.join("Steam"));
        }
        candidates.extend([
            home.join(".local/share/Steam"),
            home.join(".steam/steam"),
            home.join(".steam/root"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
        ]);
        let mut found: Vec<Self> = Vec::new();
        for path in candidates {
            let Ok(root) = fs::canonicalize(&path) else {
                continue;
            };
            if root.join("userdata").is_dir() && !found.iter().any(|i| i.root == root) {
                found.push(Self { root });
            }
        }
        found
    }

    /// The accounts with a `userdata` folder, lowest number first.
    #[must_use]
    pub fn accounts(&self) -> Vec<Account> {
        let users = fs::read_to_string(self.root.join("config/loginusers.vdf"))
            .map(|text| login_users(&text))
            .unwrap_or_default();
        let Ok(dir) = fs::read_dir(self.root.join("userdata")) else {
            return Vec::new();
        };
        let mut out: Vec<Account> = dir
            .flatten()
            .filter_map(|entry| {
                let id: u32 = entry.file_name().to_str()?.parse().ok()?;
                if id == 0 || !entry.path().is_dir() {
                    return None;
                }
                let user = users.iter().find(|u| u.id == id);
                Some(Account {
                    id,
                    dir: entry.path(),
                    name: user.and_then(|u| u.name.clone()),
                    most_recent: user.is_some_and(|u| u.most_recent),
                })
            })
            .collect();
        out.sort_by_key(|a| a.id);
        out
    }

    /// The account to write to: the only one, else the one `loginusers.vdf`
    /// marks most recent if exactly one is, else the user's to name.
    #[must_use]
    pub fn choose(&self) -> Choice {
        choose(self.accounts())
    }
}

/// [`Install::choose`] over a list.
#[must_use]
pub fn choose(mut accounts: Vec<Account>) -> Choice {
    match accounts.len() {
        0 => Choice::None,
        1 => Choice::One(accounts.remove(0)),
        _ => {
            let recent: Vec<usize> = (0..accounts.len())
                .filter(|&i| accounts[i].most_recent)
                .collect();
            if let [only] = recent[..] {
                Choice::One(accounts.remove(only))
            } else {
                Choice::Ask(accounts)
            }
        }
    }
}

struct LoginUser {
    id: u32,
    name: Option<String>,
    most_recent: bool,
}

/// Reads `loginusers.vdf`, Valve's text format: `"<steamid64>" { "AccountName"
/// "x" "MostRecent" "1" }`.
fn login_users(text: &str) -> Vec<LoginUser> {
    let tokens = tokens(text);
    let mut users = Vec::new();
    let mut i = 0;
    let mut depth = 0_usize;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "{" => depth += 1,
            "}" => depth = depth.saturating_sub(1),
            key if depth == 1 && tokens.get(i + 1).is_some_and(|t| t == "{") => {
                let Some(id64) = key.parse::<u64>().ok().filter(|v| *v > STEAM_ID_BASE) else {
                    i += 1;
                    continue;
                };
                let (mut name, mut recent) = (None, false);
                let mut j = i + 2;
                while j + 1 < tokens.len() && tokens[j] != "}" {
                    match tokens[j].to_ascii_lowercase().as_str() {
                        "personaname" if name.is_none() => name = Some(tokens[j + 1].clone()),
                        "accountname" => name = Some(tokens[j + 1].clone()),
                        "mostrecent" => recent = tokens[j + 1] == "1",
                        _ => {}
                    }
                    j += 2;
                }
                if let Ok(id) = u32::try_from(id64 - STEAM_ID_BASE) {
                    users.push(LoginUser {
                        id,
                        name,
                        most_recent: recent,
                    });
                }
            }
            _ => {}
        }
        i += 1;
    }
    users
}

/// Quoted strings and braces of a text VDF.
fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => out.push(c.to_string()),
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => {
                            if let Some(n) = chars.next() {
                                s.push(n);
                            }
                        }
                        c => s.push(c),
                    }
                }
                out.push(s);
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests;

//! The shortcut list: `shortcuts.vdf`'s `shortcuts` map of numbered entries.
//!
//! Entries are found by the title id in their launch options, never by their
//! name or executable: a player renames a shortcut and moves the AppImage, and
//! the entry must still be ours.

use crate::vdf::{self, Map, Value};

/// The launch option that names the title a shortcut starts.
pub const LAUNCH_FLAG: &str = "--launch-title";

/// What one of our shortcuts holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// The name the library shows. Only used when the entry is new.
    pub name: String,
    /// The executable's path, unquoted.
    pub exe: String,
    /// The directory it starts in, unquoted.
    pub start_dir: String,
    /// Arguments placed after `%command%`, one per element.
    pub args: Vec<String>,
    /// Text placed before `%command%` (environment assignments).
    pub env: Vec<String>,
    /// The title's stable id, passed after [`LAUNCH_FLAG`].
    pub title_id: String,
    /// An icon file's path, or empty.
    pub icon: String,
}

/// What [`Shortcuts::upsert`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// A new entry was added.
    Added,
    /// An entry of ours already held this and was left alone.
    Unchanged,
    /// An entry of ours was updated; its `appid`, name and other fields stay.
    Updated,
}

/// A parsed `shortcuts.vdf`.
#[derive(Debug, Clone, PartialEq)]
pub struct Shortcuts {
    root: Map,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self::empty()
    }
}

/// Why a shortcut list could not be read or written.
pub type Error = vdf::Error;

impl Shortcuts {
    /// A list with no shortcuts: what a missing file means.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            root: Map(vec![("shortcuts".into(), Value::Map(Map::default()))]),
        }
    }

    /// Reads a file's bytes.
    ///
    /// # Errors
    /// The data is not a binary VDF this crate will rewrite.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let root = vdf::parse(bytes)?;
        Ok(Self { root })
    }

    /// The bytes to write.
    ///
    /// # Errors
    /// A string holds a NUL.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        vdf::write(&self.root)
    }

    fn list(&self) -> Option<&Map> {
        match self
            .root
            .0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("shortcuts"))
        {
            Some((_, Value::Map(m))) => Some(m),
            _ => None,
        }
    }

    fn list_mut(&mut self) -> &mut Map {
        let at =
            self.root.0.iter().position(|(k, v)| {
                k.eq_ignore_ascii_case("shortcuts") && matches!(v, Value::Map(_))
            });
        let at = at.unwrap_or_else(|| {
            self.root
                .0
                .push(("shortcuts".into(), Value::Map(Map::default())));
            self.root.0.len() - 1
        });
        match &mut self.root.0[at].1 {
            Value::Map(m) => m,
            _ => unreachable!("position matched a map"),
        }
    }

    /// How many shortcuts the list holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.list().map_or(0, |m| m.0.len())
    }

    /// Whether the list holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `appid` of the shortcut that starts `title_id`, as Steam stores it.
    #[must_use]
    pub fn appid_of(&self, title_id: &str) -> Option<u32> {
        self.entry_of(title_id).and_then(|e| e.int("appid"))
    }

    /// The entry that starts `title_id`.
    #[must_use]
    pub fn entry_of(&self, title_id: &str) -> Option<&Map> {
        self.list()?.0.iter().find_map(|(_, v)| match v {
            Value::Map(entry) if title_of(entry).as_deref() == Some(title_id) => Some(entry),
            _ => None,
        })
    }

    /// Every title id some shortcut here starts.
    #[must_use]
    pub fn title_ids(&self) -> Vec<String> {
        self.list().map_or_else(Vec::new, |m| {
            m.0.iter()
                .filter_map(|(_, v)| match v {
                    Value::Map(entry) => title_of(entry),
                    _ => None,
                })
                .collect()
        })
    }

    /// Adds the shortcut, or brings an existing one of ours up to date.
    ///
    /// An existing entry keeps its `appid`, name, tags, play time and every
    /// field this crate does not own. Only the executable, start directory,
    /// launch options and icon follow `spec`, so a moved AppImage keeps its
    /// library entry.
    pub fn upsert(&mut self, spec: &Spec) -> Change {
        let exe = quote(&spec.exe);
        let start = quote(&spec.start_dir);
        let options = launch_options(spec);
        let list = self.list_mut();
        let found = list.0.iter().position(
            |(_, v)| matches!(v, Value::Map(e) if title_of(e).as_deref() == Some(&spec.title_id)),
        );
        let Some(at) = found else {
            let key = next_key(list);
            list.0
                .push((key, Value::Map(new_entry(spec, &exe, &start, &options))));
            return Change::Added;
        };
        let Value::Map(entry) = &mut list.0[at].1 else {
            unreachable!("position matched a map")
        };
        let before = entry.clone();
        entry.set("Exe", Value::Str(exe));
        entry.set("StartDir", Value::Str(start));
        entry.set("LaunchOptions", Value::Str(options));
        if !spec.icon.is_empty() {
            entry.set("icon", Value::Str(spec.icon.clone()));
        }
        if *entry == before {
            Change::Unchanged
        } else {
            Change::Updated
        }
    }

    /// Removes the shortcut that starts `title_id` and renumbers the rest
    /// `0..n`, as Steam writes them. Returns whether there was one.
    pub fn remove(&mut self, title_id: &str) -> bool {
        let list = self.list_mut();
        let before = list.0.len();
        list.0.retain(
            |(_, v)| !matches!(v, Value::Map(e) if title_of(e).as_deref() == Some(title_id)),
        );
        if list.0.len() == before {
            return false;
        }
        renumber(list);
        true
    }
}

fn renumber(list: &mut Map) {
    let numbered = list.0.iter().all(|(k, _)| k.parse::<usize>().is_ok());
    if numbered {
        for (i, (k, _)) in list.0.iter_mut().enumerate() {
            *k = i.to_string();
        }
    }
}

fn next_key(list: &Map) -> String {
    let next = list
        .0
        .iter()
        .filter_map(|(k, _)| k.parse::<usize>().ok())
        .max()
        .map_or(0, |m| m + 1);
    next.to_string()
}

/// Wraps a path in the quotes Steam stores executables and directories in.
fn quote(path: &str) -> String {
    format!("\"{}\"", path.replace('"', ""))
}

/// The launch options for `spec`: `ENV=1 %command% --launch-title id args`, or
/// `--launch-title id args` with no `env`.
///
/// `%command%` only goes in when something precedes it. Steam's log shows an
/// entry whose options began with `%command%` run `--launch-title` itself as
/// the program (`/bin/sh: --launch-title: command not found`); plain
/// arguments are appended to the executable by Steam.
fn launch_options(spec: &Spec) -> String {
    let mut parts: Vec<String> = spec.env.iter().map(|e| shell_word(e)).collect();
    if !parts.is_empty() {
        parts.push("%command%".into());
    }
    parts.push(LAUNCH_FLAG.into());
    parts.push(shell_word(&spec.title_id));
    parts.extend(spec.args.iter().map(|a| shell_word(a)));
    parts.join(" ")
}

/// A word Steam's launch options pass through a shell intact.
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./=:@+,".contains(&b));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// The title id after [`LAUNCH_FLAG`] in an entry's launch options.
fn title_of(entry: &Map) -> Option<String> {
    let options = entry.str("LaunchOptions")?;
    let mut words = shell_split(options).into_iter();
    while let Some(word) = words.next() {
        if word == LAUNCH_FLAG {
            return words.next();
        }
        if let Some(id) = word.strip_prefix("--launch-title=") {
            return Some(id.to_string());
        }
    }
    None
}

/// Splits on spaces, honouring single and double quotes, as far as
/// [`shell_word`] writes them.
fn shell_split(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut live = false;
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '\'' | '"') => {
                quote = Some(c);
                live = true;
            }
            (Some(q), c) if c == q => quote = None,
            (None, '\\') => {
                if let Some(n) = chars.next() {
                    word.push(n);
                    live = true;
                }
            }
            (None, c) if c.is_whitespace() => {
                if live {
                    words.push(std::mem::take(&mut word));
                    live = false;
                }
            }
            (_, c) => {
                word.push(c);
                live = true;
            }
        }
    }
    if live {
        words.push(word);
    }
    words
}

/// The `appid` Steam gives a new shortcut: the CRC-32 of the quoted executable
/// and the name, with the top bit set. Only used for a new entry; an existing
/// one keeps what it stores.
#[must_use]
pub fn new_appid(exe: &str, name: &str) -> u32 {
    crc32(format!("{}{name}", quote(exe)).as_bytes()) | 0x8000_0000
}

pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn new_entry(spec: &Spec, exe: &str, start: &str, options: &str) -> Map {
    let int = |k: &str, v: u32| (k.to_string(), Value::Int(v));
    let text = |k: &str, v: &str| (k.to_string(), Value::Str(v.to_string()));
    Map(vec![
        int("appid", new_appid(&spec.exe, &spec.name)),
        text("AppName", &spec.name),
        text("Exe", exe),
        text("StartDir", start),
        text("icon", &spec.icon),
        text("ShortcutPath", ""),
        text("LaunchOptions", options),
        int("IsHidden", 0),
        int("AllowDesktopConfig", 1),
        int("AllowOverlay", 1),
        int("OpenVR", 0),
        int("Devkit", 0),
        text("DevkitGameID", ""),
        int("DevkitOverrideAppID", 0),
        int("LastPlayTime", 0),
        text("FlatpakAppID", ""),
        ("tags".to_string(), Value::Map(Map::default())),
    ])
}

#[cfg(test)]
mod tests;

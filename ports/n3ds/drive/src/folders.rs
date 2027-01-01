//! The data folders a card holds: the converter's folder itself, and each folder one level
//! under it that has its own `version`. Two or more and the program opens on the launcher.

use std::path::Path;

use oag_console_pack::DATA_VERSION;
use oag_title::Title;

/// One converted folder.
/// What to do about a folder of another version, the whole of it that fits a launcher's line.
pub const CONVERT_AGAIN: &str = "Convert your disc again.";

#[derive(Debug, Clone)]
pub struct Folder {
    /// Ends in `/`; a race's files are read relative to it.
    pub path: String,
    /// Whose disc it was made from, where `choices.txt` says.
    pub title: Option<&'static Title>,
    /// Why this program does not read the folder.
    pub refusal: Option<String>,
}

/// The folder at `base`, then those one level under it, by name.
#[must_use]
pub fn scan(base: &str) -> Vec<Folder> {
    let mut found: Vec<Folder> = folder(base.to_string()).into_iter().collect();
    let mut under: Vec<String> = std::fs::read_dir(base)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    under.sort();
    found.extend(
        under
            .into_iter()
            .filter_map(|name| folder(format!("{base}{name}/"))),
    );
    found
}

fn folder(path: String) -> Option<Folder> {
    let version = std::fs::read_to_string(Path::new(&path).join("version")).ok()?;
    let choices = std::fs::read_to_string(Path::new(&path).join("choices.txt")).unwrap_or_default();
    let title = choices
        .lines()
        .find_map(|line| line.strip_prefix("title\t"))
        .and_then(|rest| rest.split('\t').next())
        .and_then(|id| oag_source::title::ALL.into_iter().find(|t| t.name == id));
    let refusal = refusal(&path, &version);
    Some(Folder {
        path,
        title,
        refusal,
    })
}

/// What to say of a folder of another format than this program's, in `version`.
#[must_use]
pub fn refusal(path: &str, version: &str) -> Option<String> {
    (version != DATA_VERSION).then(|| {
        format!(
            "The game data in {path} is\n\"{version}\", this program reads\n\"{DATA_VERSION}\".\n\
             {CONVERT_AGAIN}"
        )
    })
}

//! Where a skin's files lie: on disk, or inside a zip, named `<zip>!/<member>` and read where
//! they are with nothing unpacked (`docs/gameplay/player-skins.md`, "A zip").

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use oag_mod::Container;

use super::FileStamp;

/// What joins a zip's path to a file inside it.
const NESTED: &str = "!/";

/// The most entries of one zip looked at.
const MEMBERS_MAX: usize = 256;

/// The most zips kept open, so a scan does not reread a directory for every file.
const OPEN_MAX: usize = 4;

/// The zips last opened, each as long as its file is unchanged.
static OPEN: Mutex<Vec<(PathBuf, FileStamp, Arc<Container>)>> = Mutex::new(Vec::new());

fn open(zip: &Path) -> Result<Arc<Container>, String> {
    let stamp = on_disk(zip);
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, _, container)) = open
        .iter()
        .find(|(path, seen, _)| path == zip && *seen == stamp)
    {
        return Ok(container.clone());
    }
    let container = Arc::new(Container::open(zip).map_err(|error| error.to_string())?);
    open.retain(|(path, _, _)| path != zip);
    if open.len() >= OPEN_MAX {
        open.remove(0);
    }
    open.push((zip.to_path_buf(), stamp, container.clone()));
    Ok(container)
}

/// `path` as `(zip, member)`, when it names a file inside a zip.
fn inside(path: &Path) -> Option<(PathBuf, &str)> {
    let text = path.to_str()?;
    let at = text.to_ascii_lowercase().find(".zip!/")? + ".zip".len();
    Some((PathBuf::from(&text[..at]), &text[at + NESTED.len()..]))
}

/// Whether `path` is a zip on disk.
pub(super) fn is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
        && path.is_file()
}

/// The files of the zip at `zip`, each as a path [`read`] takes: none for a zip that will not
/// open. A name that climbs out, or is absolute, is left out.
pub(super) fn members(zip: &Path) -> Vec<PathBuf> {
    let container = match open(zip) {
        Ok(container) => container,
        Err(why) => {
            super::once(zip, &why);
            return Vec::new();
        }
    };
    let names = container.names();
    if names.len() > MEMBERS_MAX {
        super::once(zip, "only its first 256 files are looked at");
    }
    names
        .into_iter()
        .filter(|name| !added_by_a_file_manager(name))
        .take(MEMBERS_MAX)
        .filter(|name| {
            !name.starts_with(['/', '\\'])
                && !name.contains(':')
                && !name.split(['/', '\\']).any(|part| part == "..")
        })
        .map(|name| PathBuf::from(format!("{}{NESTED}{name}", zip.display())))
        .collect()
}

/// macOS's second copy of every file, `__MACOSX/` and `._name`.
fn added_by_a_file_manager(name: &str) -> bool {
    name.split('/')
        .any(|part| part == "__MACOSX" || part.starts_with("._"))
}

/// The team folder a zip's member lies in, when that is at most one folder down from the zip's own
/// or from its one wrapping folder. `hull` is whether a hull's folder lies under the team's.
pub(super) fn folder_in_zip(member: &Path, hull: bool) -> Option<String> {
    let (_, name) = inside(member)?;
    let mut parts: Vec<&str> = name.split('/').collect();
    if hull {
        parts.remove(parts.len().checked_sub(2)?);
    }
    match parts[..] {
        [folder, _] | [_, folder, _] => Some(folder.to_string()),
        _ => None,
    }
}

/// The folder a zip's member lies directly in.
pub(super) fn parent_in_zip(member: &Path) -> Option<String> {
    let (_, name) = inside(member)?;
    name.rsplit('/').nth(1).map(str::to_string)
}

fn on_disk(path: &Path) -> FileStamp {
    let meta = std::fs::metadata(path).ok();
    (
        meta.as_ref().map_or(0, std::fs::Metadata::len),
        meta.and_then(|meta| meta.modified().ok()),
    )
}

/// The length and time of `path`: the zip's for a member.
pub(super) fn stamp(path: &Path) -> FileStamp {
    match inside(path) {
        None => on_disk(path),
        Some((zip, _)) if is_file(path) => on_disk(&zip),
        Some(_) => (0, None),
    }
}

/// Whether there is a file at `path`.
pub(super) fn is_file(path: &Path) -> bool {
    match inside(path) {
        None => path.is_file(),
        Some((zip, name)) => open(&zip).is_ok_and(|zip| zip.contains(name)),
    }
}

/// Whether the file at `path` is still to be had: there, or in a zip that will not open just
/// now, as one being saved will not.
pub(super) fn still_there(path: &Path) -> bool {
    match inside(path) {
        Some((zip, _)) if zip.is_file() && open(&zip).is_err() => true,
        _ => is_file(path),
    }
}

/// The bytes of the file at `path`, no more than `limit` and one past it, counted as they are
/// read.
pub(super) fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    if let Some((zip, name)) = inside(path) {
        return open(&zip)?
            .read_up_to(name, limit)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "not a file of the zip".to_string());
    }
    if !std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("not a file".to_string());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

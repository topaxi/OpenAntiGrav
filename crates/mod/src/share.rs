//! A mod as one file that may travel from a LAN host to a joiner: what may be sent, the
//! package written, and the checks a received one passes before anything reads it
//! (`docs/architecture/adr/0118-a-lan-host-sends-its-race-mods.md`).
//!
//! Everything received is hostile. [`vet`] runs before a manifest is parsed, takes no length
//! on trust and never writes: a package is read in memory and, once accepted, kept as the one
//! file it arrived as, never unpacked.

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path};
use std::sync::Arc;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::{License, MANIFEST, Mod, Origin};

/// What a package may hold. **Chosen.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The package file's bytes.
    pub package: u64,
    /// Files in it.
    pub entries: usize,
    /// One file's bytes unpacked.
    pub entry: u64,
    /// All files' bytes unpacked.
    pub unpacked: u64,
    /// Unpacked bytes per package byte, past [`Self::RATIO_FREE`].
    pub ratio: u64,
}

impl Limits {
    /// What a package may unpack to whatever its ratio: small text files compress far.
    pub const RATIO_FREE: u64 = 4 << 20;

    /// What a LAN transfer is held to.
    pub const LAN: Self = Self {
        package: 64 << 20,
        entries: 4_096,
        entry: 64 << 20,
        unpacked: 256 << 20,
        ratio: 100,
    };
}

/// Licence identifiers that let a copy of a binary be handed on as it is. A licence that
/// also obliges its sender to hand on source (the GPL family, MPL) is not here: a package
/// carries no source.
const REDISTRIBUTABLE: &[&str] = &[
    "0bsd",
    "apache-2.0",
    "bsd-2-clause",
    "bsd-3-clause",
    "bsl-1.0",
    "cc-by-3.0",
    "cc-by-4.0",
    "cc-by-nc-3.0",
    "cc-by-nc-4.0",
    "cc-by-nc-nd-4.0",
    "cc-by-nc-sa-3.0",
    "cc-by-nc-sa-4.0",
    "cc-by-nd-4.0",
    "cc-by-sa-3.0",
    "cc-by-sa-4.0",
    "cc0-1.0",
    "isc",
    "mit",
    "mit-0",
    "ofl-1.1",
    "unlicense",
    "wtfpl",
    "zlib",
];

/// Directories that are a mod author's working files, left out of a package unless the
/// manifest names a file in one. A dot-file or dot-directory is left out too.
const BUILD_DIRS: &[&str] = &["guest", "node_modules", "target"];

/// Why a mod is not sent. The host says which, the joiner reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotShareable {
    /// Its manifest states no licence that allows handing it on.
    Licence,
    /// A texture pack, which holds textures read from a game disc.
    TexturePack,
    /// The extras compiled into the game.
    BuiltIn,
    /// It is larger than a transfer takes.
    TooLarge,
    /// It could not be packed: a file that will not read, or a link that leads out of it.
    Unreadable,
}

/// Why a received package is refused.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    /// Larger than a transfer takes, packed or unpacked.
    #[error("the package is too large: {0}")]
    TooLarge(&'static str),
    /// Not a readable zip, or an entry that will not decompress.
    #[error("the package will not read: {0}")]
    Unreadable(String),
    /// A name that is not a plain path inside the mod.
    #[error("{0:?} is not a path inside the mod")]
    Name(String),
    /// Two entries of one name, or names that differ only by case.
    #[error("the package names {0:?} twice")]
    Duplicate(String),
    /// A symbolic link.
    #[error("{0:?} is a link")]
    Link(String),
    /// An entry whose bytes are not as many as it declares.
    #[error("{0:?} is not the size it declares")]
    Size(String),
    /// No manifest, or one that does not check.
    #[error("not a mod: {0}")]
    NotAMod(String),
}

/// Whether `license` allows a copy to be handed on: an SPDX expression whose every
/// required term is one of [`REDISTRIBUTABLE`]. A `license-file`'s terms cannot be read.
#[must_use]
pub fn redistributable(license: &License) -> bool {
    let License::Spdx(expression) = license else {
        return false;
    };
    let spaced = expression.replace('(', " ( ").replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut at = 0;
    any_of(&tokens, &mut at, 0) == Some(true) && at == tokens.len()
}

/// `a OR b`: one allowed term is enough. `None` for an expression that does not parse.
fn any_of(tokens: &[&str], at: &mut usize, depth: u8) -> Option<bool> {
    let mut allowed = all_of(tokens, at, depth)?;
    while tokens
        .get(*at)
        .is_some_and(|t| t.eq_ignore_ascii_case("OR"))
    {
        *at += 1;
        allowed |= all_of(tokens, at, depth)?;
    }
    Some(allowed)
}

/// `a AND b`: every term must be allowed.
fn all_of(tokens: &[&str], at: &mut usize, depth: u8) -> Option<bool> {
    let mut allowed = term(tokens, at, depth)?;
    while tokens
        .get(*at)
        .is_some_and(|t| t.eq_ignore_ascii_case("AND"))
    {
        *at += 1;
        allowed &= term(tokens, at, depth)?;
    }
    Some(allowed)
}

fn term(tokens: &[&str], at: &mut usize, depth: u8) -> Option<bool> {
    let token = *tokens.get(*at)?;
    *at += 1;
    if token == "(" {
        let inner = any_of(tokens, at, depth.checked_add(1).filter(|d| *d < 8)?)?;
        let close = tokens.get(*at)?;
        *at += 1;
        return (*close == ")").then_some(inner);
    }
    let id = token.trim_end_matches('+').to_ascii_lowercase();
    // An exception only adds permissions to the licence it follows.
    if tokens
        .get(*at)
        .is_some_and(|t| t.eq_ignore_ascii_case("WITH"))
    {
        *at += 2;
    }
    Some(REDISTRIBUTABLE.contains(&id.as_str()))
}

/// Why `module` is never sent, whatever its files are. `None` when it may be.
#[must_use]
pub fn not_shareable(module: &Mod) -> Option<NotShareable> {
    if module.origin() == Origin::Builtin {
        Some(NotShareable::BuiltIn)
    } else if module.manifest.texture_pack.is_some() {
        Some(NotShareable::TexturePack)
    } else if !redistributable(&module.manifest.license) {
        Some(NotShareable::Licence)
    } else {
        None
    }
}

/// Whether `module` brings code a joiner's machine would hold: a WebAssembly module or a
/// shader.
#[must_use]
pub fn has_code(module: &Mod) -> bool {
    module.manifest.extension.is_some() || !module.manifest.shaders.is_empty()
}

/// The files a manifest names, which travel wherever they lie.
fn named_files(module: &Mod) -> BTreeSet<String> {
    let manifest = &module.manifest;
    let mut named: BTreeSet<String> = manifest
        .icons
        .values()
        .chain(manifest.shaders.values())
        .chain(manifest.sounds.values())
        .cloned()
        .collect();
    named.extend(manifest.effects.values().map(|e| e.file.clone()));
    if let Some(extension) = &manifest.extension {
        named.extend(extension.rules.iter().map(|r| r.module.clone()));
        if let Some(track) = &extension.track {
            named.extend([track.module.clone(), track.track.clone()]);
        }
    }
    named
}

fn working_file(name: &str) -> bool {
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        if part.starts_with('.') || (parts.peek().is_some() && BUILD_DIRS.contains(&part)) {
            return true;
        }
    }
    false
}

/// Whether `name` under `root` is, or lies under, a symbolic link.
fn through_a_link(root: &Path, name: &str) -> bool {
    let mut path = root.to_path_buf();
    Path::new(name).components().any(|part| {
        let Component::Normal(part) = part else {
            return true;
        };
        path.push(part);
        path.symlink_metadata()
            .map_or(true, |meta| meta.file_type().is_symlink())
    })
}

/// The files of `module` a package of it holds, sorted: every file but an author's working
/// files, a file the manifest names always included.
#[must_use]
pub fn shipped_files(module: &Mod) -> Vec<String> {
    let named = named_files(module);
    let mut names = module.names();
    names.retain(|name| named.contains(name) || !working_file(name));
    names
}

/// `module` as the bytes of a `.oagmod`: its [`shipped_files`].
///
/// # Errors
///
/// [`NotShareable`].
pub fn package(module: &Mod, limits: Limits) -> Result<Vec<u8>, NotShareable> {
    if let Some(why) = not_shareable(module) {
        return Err(why);
    }
    let root = module.local_path("");
    let mut names = shipped_files(module);
    if names.len() > limits.entries {
        return Err(NotShareable::TooLarge);
    }
    // The manifest first, so a reader finds it without scanning.
    names.sort_by_key(|name| (name != MANIFEST, name.clone()));
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut unpacked = 0;
    for name in names {
        if let Some(root) = &root {
            if through_a_link(root, &name) {
                return Err(NotShareable::Unreadable);
            }
            let len = root
                .join(&name)
                .metadata()
                .map_err(|_| NotShareable::Unreadable)?
                .len();
            if len > limits.entry || unpacked + len > limits.unpacked {
                return Err(NotShareable::TooLarge);
            }
        }
        let bytes = match module.read(&name) {
            Ok(Some(bytes)) => bytes,
            _ => return Err(NotShareable::Unreadable),
        };
        unpacked += bytes.len() as u64;
        if bytes.len() as u64 > limits.entry || unpacked > limits.unpacked {
            return Err(NotShareable::TooLarge);
        }
        // Zstd's own default: a host packs while joiners wait.
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Zstd);
        writer
            .start_file(name, options)
            .map_err(|_| NotShareable::Unreadable)?;
        writer
            .write_all(&bytes)
            .map_err(|_| NotShareable::Unreadable)?;
    }
    let bytes = writer
        .finish()
        .map_err(|_| NotShareable::Unreadable)?
        .into_inner();
    if bytes.len() as u64 > limits.package {
        return Err(NotShareable::TooLarge);
    }
    // A package this side would refuse is not offered.
    match vet(&bytes, limits) {
        Ok(()) => Ok(bytes),
        Err(Refused::TooLarge(_)) => Err(NotShareable::TooLarge),
        Err(_) => Err(NotShareable::Unreadable),
    }
}

/// Whether `name` is a plain relative path as this program writes one: no root, no `.` or
/// `..` part, no backslash, drive letter or control character, and no part another
/// filesystem would rewrite.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', ':'])
        && !name.chars().any(char::is_control)
        && name.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.ends_with('.')
                && !part.ends_with(' ')
        })
}

/// Checks a received package: its size, its entry count, every name, no link, no duplicate
/// or case-colliding name, and every entry decompressing to exactly the bytes it declares,
/// within the limits. Nothing is written and no manifest is parsed.
///
/// # Errors
///
/// [`Refused`].
pub fn vet(bytes: &[u8], limits: Limits) -> Result<(), Refused> {
    let packed = bytes.len() as u64;
    if packed > limits.package {
        return Err(Refused::TooLarge("the file"));
    }
    let unreadable = |e: zip::result::ZipError| Refused::Unreadable(e.to_string());
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(unreadable)?;
    if zip.has_duplicate_names() {
        return Err(Refused::Duplicate("a name".to_string()));
    }
    if zip.len() > limits.entries {
        return Err(Refused::TooLarge("the entry count"));
    }
    let allowed = limits
        .unpacked
        .min(Limits::RATIO_FREE.max(packed.saturating_mul(limits.ratio)));
    let mut seen = BTreeSet::new();
    let mut declared = 0u64;
    let mut manifest = false;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(unreadable)?;
        let name = entry.name().map_err(unreadable)?.into_owned();
        if entry.is_symlink() {
            return Err(Refused::Link(name));
        }
        if !plain_name(&name) {
            return Err(Refused::Name(name));
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(Refused::Duplicate(name));
        }
        let size = entry.size();
        declared = declared.saturating_add(size);
        if size > limits.entry {
            return Err(Refused::TooLarge("one file"));
        }
        if declared > allowed {
            return Err(Refused::TooLarge("the unpacked files"));
        }
        // One byte past the declared size is enough to know the declaration is false.
        let got = std::io::copy(&mut (&mut entry).take(size + 1), &mut std::io::sink())
            .map_err(|e| Refused::Unreadable(format!("{name}: {e}")))?;
        if got != size {
            return Err(Refused::Size(name));
        }
        manifest |= name == MANIFEST;
    }
    if !manifest {
        return Err(Refused::NotAMod(format!("no {MANIFEST} at its root")));
    }
    Ok(())
}

/// [`vet`], then the mod the bytes are.
///
/// # Errors
///
/// [`Refused`], a manifest that does not check included.
pub fn open_vetted(label: &str, bytes: Arc<[u8]>, limits: Limits) -> Result<Mod, Refused> {
    vet(&bytes, limits)?;
    Mod::from_zip_bytes(label, bytes).map_err(|e| Refused::NotAMod(e.to_string()))
}

#[cfg(test)]
mod tests;

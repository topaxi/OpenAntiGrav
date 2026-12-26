//! A PPSSPP or PCSX2 texture pack as a mod.
//!
//! A PPSSPP pack is a folder or a `.zip` with `textures.ini` at its root; a PCSX2 pack has
//! `textures/<serial>/replacements/` there instead (its PNGs name themselves by hash,
//! `docs/formats/pcsx2-texture-pack.md`). Neither is edited to be a mod: **a container with
//! one of those and no `oag-mod.toml` is recognised and given a manifest here**. The pack stays as its author made it, so
//! a PPSSPP memstick folder shared with the emulator gains nothing, and a 553 MB
//! `textures.zip` is read in place. An `oag-mod.toml` with a `[texture-pack]` table
//! wins over recognition: a pack's author writes one for a name, a release and a
//! licence, and [`write_manifest`] writes one for a checkout `just fetch-texture-packs`
//! makes, from the same [`recognise`] so the two cannot drift.
//!
//! Hashing, the ini and the PNGs are `oag-texture`'s and the race load's; this crate
//! finds the pack and says what it is (`docs/formats/ppsspp-texture-pack.md`, "A pack is
//! a mod to the game").

use std::path::{Path, PathBuf};
use std::sync::Arc;

use oag_texture::replacement_pack::Pack;
use oag_texture::replacer::{Files, Names, Replacements};
use serde::Serialize;

use crate::{
    Container, Error, License, MANIFEST, Manifest, Mod, PackFormat, SCHEMA_KIND, SCHEMA_MAJOR,
    TexturePack, texture_file,
};

/// A pack's ini, at the pack's root.
pub const INI: &str = "textures.ini";

/// The zip a pack ships its PNGs in, beside (or instead of) a loose tree.
pub const ZIP: &str = "textures.zip";

/// The disc serials `ini` names under `[games]`, as written; empty when it is absent or
/// has none.
#[must_use]
pub fn serials(container: &Container, ini: &str) -> Vec<String> {
    let Ok(Some(bytes)) = container.read(ini) else {
        return Vec::new();
    };
    Pack::parse(&String::from_utf8_lossy(&bytes))
        .games
        .into_iter()
        .map(|(serial, _)| serial)
        .collect()
}

/// The titles a pack is for: the title `resolve` names for each of `serials` (the answer is a
/// title's slug, as `titles` spells it), each once, in the order first met. A serial `resolve`
/// does not know adds nothing, so a pack none of whose serials resolve is for every title, as a
/// manifest with no `titles` is. The caller owns the answer because this crate knows no title.
#[must_use]
pub fn titles(serials: &[String], resolve: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for slug in serials.iter().filter_map(|serial| resolve(serial)) {
        if !out.contains(&slug) {
            out.push(slug);
        }
    }
    out
}

/// The `YYYY-MM-DD` date a pack's name carries (`WipEout Pure-Pulse - PPSSPP Pack (YYYY-MM-DD)`),
/// the newest such date when it has several, as `(year, month, day)`; `None` for a name with no
/// date. Packs are dated by their name because a recognised pack has no version of its own.
#[must_use]
pub fn release_date(name: &str) -> Option<(u32, u32, u32)> {
    let bytes = name.as_bytes();
    let digits = |from: usize, len: usize| -> Option<u32> {
        let part = bytes.get(from..from + len)?;
        part.iter()
            .all(u8::is_ascii_digit)
            .then(|| part.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0')))
    };
    (0..bytes.len())
        .filter_map(|i| {
            let boundary = i == 0 || !bytes[i - 1].is_ascii_digit();
            let (year, month, day) = (digits(i, 4)?, digits(i + 5, 2)?, digits(i + 8, 2)?);
            let dashes = bytes.get(i + 4) == Some(&b'-') && bytes.get(i + 7) == Some(&b'-');
            let after = bytes.get(i + 10).is_none_or(|b| !b.is_ascii_digit());
            (boundary && dashes && after && (1..=12).contains(&month) && (1..=31).contains(&day))
                .then_some((year, month, day))
        })
        .max()
}

/// Names the titles of a texture pack whose manifest names none, from its `[games]` serials
/// ([`titles`]); anything else is left as it is, so an author's own `titles` always wins.
pub fn assign_titles(manifest: &mut Manifest, resolve: &dyn Fn(&str) -> Option<String>) {
    if !manifest.titles.is_empty() {
        return;
    }
    if let Some(pack) = &manifest.texture_pack {
        manifest.titles = titles(&pack.serials, resolve);
    }
}

/// Where a PCSX2 pack's PNGs are in `names` (a container's files): the first
/// `textures/<serial>/replacements` folder, and the `<serial>` it is named for.
#[must_use]
pub fn pcsx2_root(names: &[String]) -> Option<(String, String)> {
    names.iter().find_map(|name| pcsx2_folder(name))
}

/// `textures/<serial>/replacements` when `name` lies under it.
fn pcsx2_folder(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix("textures/")?;
    let (serial, below) = rest.split_once('/')?;
    below.starts_with("replacements/").then(|| {
        (
            format!("textures/{serial}/replacements"),
            serial.to_string(),
        )
    })
}

/// Whether `name`, a file of a container, shows the container to be a pack's root.
#[must_use]
pub fn is_pack_entry(name: &str) -> bool {
    name == INI || pcsx2_folder(name).is_some()
}

/// The serials of the pack `pack` is, read from the container when the manifest names none.
#[must_use]
pub fn pack_serials(container: &Container, pack: &TexturePack) -> Vec<String> {
    match pack.format {
        PackFormat::Ppsspp => serials(container, &pack.root),
        PackFormat::Pcsx2 => pack
            .root
            .split('/')
            .nth(1)
            .map(str::to_string)
            .into_iter()
            .collect(),
    }
}

/// The manifest of a container that holds a texture pack and no `oag-mod.toml`; `None`
/// when it holds neither a `textures.ini` nor a `textures/<serial>/replacements` folder.
#[must_use]
pub fn recognise(container: &Container) -> Option<Manifest> {
    let pack = if container.contains(INI) {
        TexturePack {
            format: PackFormat::Ppsspp,
            root: INI.to_string(),
            serials: serials(container, INI),
        }
    } else {
        let (root, serial) = pcsx2_root(&container.names())?;
        TexturePack {
            format: PackFormat::Pcsx2,
            root,
            serials: vec![serial],
        }
    };
    let name = display_name(Path::new(&container.label()));
    let prefix = match pack.format {
        PackFormat::Ppsspp => "ppsspp",
        PackFormat::Pcsx2 => "pcsx2",
    };
    Some(Manifest {
        id: format!("{prefix}.{}", slug(&name)),
        name,
        version: semver::Version::new(0, 0, 0),
        authors: Vec::new(),
        license: License::None,
        description: format!(
            "A {} texture pack, drawn in place of the disc's textures.",
            pack.format.emulator()
        ),
        repository: None,
        homepage: None,
        keywords: vec!["texture-pack".to_string()],
        titles: Vec::new(),
        needs_titles: Vec::new(),
        needs_title_count: None,
        oag: None,
        campaign_medals: None,
        extension: None,
        icons: std::collections::BTreeMap::new(),
        effects: std::collections::BTreeMap::new(),
        shaders: std::collections::BTreeMap::new(),
        sounds: std::collections::BTreeMap::new(),
        pickup: None,
        pickup_titles: Vec::new(),
        pickup_odds: Vec::new(),
        channels: crate::Channels::default(),
        texture_pack: Some(pack),
        default_enabled: false,
        network_races: true,
        weapon_stats: Vec::new(),
        ai_aim: Vec::new(),
        tournament_grid: None,
    })
}

/// What [`write_manifest`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// A new `oag-mod.toml` at this path.
    Wrote(PathBuf),
    /// An `oag-mod.toml` was already there and is untouched, whoever wrote it.
    Kept(PathBuf),
}

/// The author a written manifest names when the repository's owner cannot be read from its
/// URL: the schema wants one.
pub const UNKNOWN_AUTHOR: &str = "unknown";

#[derive(Serialize)]
struct File<'a> {
    #[serde(rename = "toml-schema")]
    header: oag_schema::Header,
    #[serde(rename = "mod")]
    module: ModTable<'a>,
    #[serde(rename = "texture-pack")]
    texture_pack: PackTable,
}

#[derive(Serialize)]
struct ModTable<'a> {
    id: &'a str,
    name: &'a str,
    version: String,
    authors: Vec<String>,
    description: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    repository: Option<&'a str>,
    keywords: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    titles: &'a [String],
    #[serde(rename = "default-enabled")]
    default_enabled: bool,
}

#[derive(Serialize)]
struct PackTable {
    format: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
}

/// `<owner>` of `https://host/<owner>/<repo>[.git]`; [`UNKNOWN_AUTHOR`] for anything else.
fn owner(repository: Option<&str>) -> String {
    repository
        .and_then(|url| url.split_once("://"))
        .and_then(|(_, rest)| rest.split('/').nth(1))
        .filter(|owner| !owner.trim().is_empty())
        .map_or_else(|| UNKNOWN_AUTHOR.to_string(), str::to_string)
}

/// `manifest` (what [`recognise`] made, with [`assign_titles`] applied) as the text of an
/// `oag-mod.toml`. The `[texture-pack]` table names no `serials`: the ini is read on every
/// load, so they follow the pack when it moves to another commit. `titles` is written when the
/// serials resolved to any, so a pack is known as a Pure pack in its own file. The author is the repository's owner, and no
/// licence is named, as recognition has none.
///
/// # Errors
///
/// The manifest is not one [`recognise`] makes: it has no `[texture-pack]`.
pub fn manifest_text(manifest: &Manifest, repository: Option<&str>) -> Result<String, String> {
    let Some(pack) = &manifest.texture_pack else {
        return Err(format!("{}: not a texture pack", manifest.id));
    };
    let file = File {
        header: oag_schema::Header {
            location: oag_schema::location(SCHEMA_KIND, SCHEMA_MAJOR),
            version: oag_schema::LANGUAGE_VERSION.to_string(),
        },
        module: ModTable {
            id: &manifest.id,
            name: &manifest.name,
            version: manifest.version.to_string(),
            authors: vec![owner(repository)],
            description: &manifest.description,
            repository,
            keywords: &manifest.keywords,
            titles: &manifest.titles,
            default_enabled: manifest.default_enabled,
        },
        texture_pack: PackTable {
            format: pack.format.word(),
            folder: (pack.format == PackFormat::Pcsx2).then(|| pack.root.clone()),
        },
    };
    toml::to_string(&file).map_err(|e| e.to_string())
}

/// Writes `folder`'s `oag-mod.toml` from what [`recognise`] makes of it, unless one is
/// there: **an existing manifest is never touched**, so a hand edit survives every re-run.
/// Nothing the file says goes stale (id and name follow the folder, serials the ini), which
/// is why keeping it is enough. `resolve` maps a serial to a title's slug ([`titles`]). A pack read from a `textures.zip` is not written for: a
/// folder manifest would shadow the zip PPSSPP prefers.
///
/// # Errors
///
/// `folder` holds no `textures.ini` at its root, or the file cannot be written.
pub fn write_manifest(
    folder: &Path,
    repository: Option<&str>,
    resolve: &dyn Fn(&str) -> Option<String>,
) -> Result<Written, Error> {
    let path = folder.join(MANIFEST);
    if path.exists() {
        return Ok(Written::Kept(path));
    }
    let container = Container::open(folder)?;
    let not_written = |why: String| Error::Io {
        origin: container.label(),
        source: std::io::Error::other(why),
    };
    let mut manifest =
        recognise(&container).ok_or_else(|| not_written(format!("no {INI} at its root")))?;
    assign_titles(&mut manifest, resolve);
    let text = manifest_text(&manifest, repository).map_err(not_written)?;
    std::fs::write(&path, text).map_err(|source| Error::Io {
        origin: path.display().to_string(),
        source,
    })?;
    Ok(Written::Wrote(path))
}

impl Files for Mod {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        Mod::read(self, name).ok().flatten()
    }
}

/// The pictures `module` gives `disc`: its own texture file's names ([`texture_file`]) and,
/// when `keyed` says the pack was made for this disc's platform, the keys of the pack it is (a
/// PPSSPP pack's `textures.ini` read once, a PCSX2 pack's file names read once). The PNGs are
/// read as a texture asks for them. What one of the two cannot use is in
/// [`Replacements::notes`] and leaves the other.
///
/// # Errors
///
/// Neither can be used: the texture file will not read, or the pack will not (its ini is
/// missing, or it hashes in a way this build does not compute, `oag_texture::replacer::Refused`).
pub fn replacements(
    module: Mod,
    disc: texture_file::For<'_>,
    keyed: bool,
) -> Result<Replacements, String> {
    let label = module.label();
    let name = module.manifest.name.clone();
    let pack = module.manifest.texture_pack.clone().filter(|_| keyed);
    let (names, mut notes, failed) = match texture_file::read(&module, disc) {
        Ok(Some(read)) => (read.names, read.problems, None),
        Ok(None) => (Names::default(), Vec::new(), None),
        Err(why) => (Names::default(), Vec::new(), Some(why)),
    };
    let Some(pack) = pack else {
        if let Some(why) = failed {
            return Err(why);
        }
        let mut replacements = Replacements::by_name(&name, names, Box::new(module));
        replacements.add_notes(notes);
        return Ok(replacements);
    };
    notes.extend(failed);
    let paths: Vec<String> = match pack.format {
        PackFormat::Ppsspp => Vec::new(),
        PackFormat::Pcsx2 => {
            let below = format!("{}/", pack.root);
            module
                .names()
                .into_iter()
                .filter(|path| path.starts_with(&below))
                .collect()
        }
    };
    let ini = match pack.format {
        PackFormat::Ppsspp => module.read_text(&pack.root).map_err(|e| e.to_string())?,
        PackFormat::Pcsx2 => None,
    };
    let module = Arc::new(module);
    let files = || Box::new(Shared(Arc::clone(&module)));
    let keys = match pack.format {
        PackFormat::Ppsspp => ini
            .ok_or_else(|| format!("{label}: no {}", pack.root))
            .and_then(|text| {
                Replacements::new(&name, &text, files()).map_err(|why| format!("{label}: {why}"))
            }),
        PackFormat::Pcsx2 => match pack.serials.first() {
            None => Err(format!("{label}: the pack names no disc serial")),
            Some(_) if paths.is_empty() => Err(format!("{label}: no files under {}", pack.root)),
            Some(serial) => Ok(Replacements::pcsx2(&name, serial, paths, files())),
        },
    };
    let mut replacements = match keys {
        Ok(mut keys) => {
            keys.add_names(names);
            keys
        }
        Err(why) if !names.is_empty() => {
            notes.push(why);
            Replacements::by_name(&name, names, files())
        }
        Err(why) => return Err(why),
    };
    replacements.add_notes(notes);
    Ok(replacements)
}

/// A mod's files, for a [`Replacements`] that is built in more than one try.
struct Shared(Arc<Mod>);

impl Files for Shared {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        Files::read(&*self.0, name)
    }
}

/// What a pack is called: its folder, or its zip's stem; a bare `textures.zip` takes the
/// folder it lies in, which is the name the pack's author gave it. A dot-named folder (where an
/// add stages its files) names nothing.
fn display_name(path: &Path) -> String {
    let stem = |p: &Path| {
        p.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let own = stem(path);
    if own.eq_ignore_ascii_case("textures")
        && let Some(parent) = path
            .parent()
            .map(stem)
            .filter(|n| !n.is_empty() && !n.starts_with('.'))
    {
        return parent;
    }
    own
}

/// `name` as the tail of a mod id: lower case, letters digits '.', '-' and '_', no
/// leading or trailing separator.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let keep = c.is_ascii_alphanumeric() || c == '.' || c == '_';
        if keep {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches(|c| c == '-' || c == '.');
    if trimmed.is_empty() {
        "pack".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests;

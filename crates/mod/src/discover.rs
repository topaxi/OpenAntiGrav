//! Finding mods on disk, and loading what is found.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use crate::{Error, Mod};

/// A colon-separated (semicolon on Windows) list of directories that replaces
/// the default search path, as `OAG_OVERRIDES` does for overrides.
pub const SEARCH_ENV: &str = "OAG_MODS";

/// The repository's example mods, relative to the working directory: found when
/// the game runs from a checkout (`just play`), the way `data/mods` is, and by
/// nothing a player installs, which has no such folder.
pub const EXAMPLES: &str = "assets/mods/examples";

/// The project's official mods (`OpenAntiGrav/official-mods`, ADR-0083), relative to the
/// working directory: a checkout's submodule. The game runs without it.
pub const OFFICIAL: &str = "assets/mods/official";

/// Where PPSSPP texture packs are looked for beside the mods: a checkout's
/// `data/texture-packs`, which `just fetch-texture-packs` fills.
pub const TEXTURE_PACKS: &str = "data/texture-packs";

/// Where mods are looked for when nothing names a directory: `data/mods` in a
/// checkout, [`OFFICIAL`] and [`EXAMPLES`] in a checkout, `mods` beside the AppImage file and beside the program (inside the image
/// for an AppImage; `Contents/Resources/mods` for a macOS bundle), and `<data dir>/oag/mods`; then the texture packs: [`TEXTURE_PACKS`],
/// `<data dir>/oag/texture-packs` and a PPSSPP memstick's `PSP/TEXTURES`.
#[must_use]
pub fn mods_search_path() -> Vec<PathBuf> {
    if let Some(from_env) = std::env::var_os(SEARCH_ENV) {
        let paths: Vec<PathBuf> = std::env::split_paths(&from_env).collect();
        if !paths.is_empty() {
            return paths;
        }
    }
    let mut paths = vec![PathBuf::from("data/mods")];
    paths.push(PathBuf::from(OFFICIAL));
    paths.push(PathBuf::from(EXAMPLES));
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let program = std::env::current_exe().ok();
    packaged_mods(appimage.as_deref(), program.as_deref(), &mut paths);
    paths.extend(user_mods_dir());
    paths.push(PathBuf::from(TEXTURE_PACKS));
    if let Some(data) = dirs::data_dir() {
        paths.push(data.join("oag").join("texture-packs"));
    }
    if let Some(config) = dirs::config_dir() {
        paths.push(config.join("ppsspp").join("PSP").join("TEXTURES"));
    }
    paths
}

/// The folder a player's own mods live in, `<data dir>/oag/mods`: on the search path, and
/// where the game writes the mods it makes (a campaign saved from the editor).
#[must_use]
pub fn user_mods_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|data| data.join("oag").join("mods"))
}

/// Adds the `mods` folders a packaged build ships: beside the AppImage file (where a
/// player puts their own) and beside the program, which for an AppImage is inside the
/// mounted image (`usr/bin`, where the build puts the official mods). A program inside a
/// macOS bundle (`<name>.app/Contents/MacOS/<program>`) also searches
/// `Contents/Resources/mods`: `Contents/MacOS` holds code only, so the build stages the
/// official mods in `Resources` (`docs/tools/packaging.md`, "Official mods").
pub(crate) fn packaged_mods(
    appimage: Option<&Path>,
    program: Option<&Path>,
    paths: &mut Vec<PathBuf>,
) {
    let mut push = |mods: PathBuf| {
        if !paths.contains(&mods) {
            paths.push(mods);
        }
    };
    for file in [appimage, program].into_iter().flatten() {
        if let Some(directory) = file.parent() {
            push(directory.join("mods"));
        }
    }
    if let Some(contents) = program.and_then(bundle_contents) {
        push(contents.join("Resources").join("mods"));
    }
}

/// The `Contents` folder of the macOS bundle a program sits in, when its path is
/// `Contents/MacOS/<program>`.
fn bundle_contents(program: &Path) -> Option<&Path> {
    let macos = program.parent()?;
    let contents = macos.parent()?;
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents").then_some(contents)
}

/// One candidate under a search directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The folder, `.zip` or `.oagmod`.
    pub path: PathBuf,
}

/// Every candidate directly inside `bases`: a folder holding an `oag-mod.toml`, a `.zip`, or a
/// `.oagmod`, and a texture pack: a folder holding a `textures.ini` (read as it lies) or a
/// `textures.zip` (the zip is the candidate, as PPSSPP prefers it), or a PCSX2 pack's
/// `textures/<serial>/replacements` folder. A download that **holds several packs** is
/// offered as each of them: a folder (or a `.zip`, read where it lies) with a `Texture Packs`
/// folder in it, such as the "WipEout Mods" collection, yields every pack under that folder
/// ([`collection`]). Sorted by name within a base, the bases in the order given; a path
/// already found under another name (a memstick folder linked once per game serial) is found
/// once.
#[must_use]
pub fn search(bases: &[PathBuf]) -> Vec<Found> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for base in bases {
        let Ok(read) = std::fs::read_dir(base) else {
            continue;
        };
        let mut here: Vec<PathBuf> = read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| !is_hidden(path))
            .flat_map(|path| candidates(&path))
            .collect();
        here.sort();
        for path in here {
            let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if seen.insert(canonical) {
                out.push(Found { path });
            }
        }
    }
    out
}

/// Whether an entry's name starts with a dot: not the player's own, and for `.oag-adding` (where an
/// add stages its files) not whole yet.
fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'))
}

/// What one folder, `.zip` or `.oagmod` offers as mods, the way [`search`] reads it where it
/// lies in a search folder: itself, each pack of a collection, or nothing for another file.
#[must_use]
pub fn candidates(path: &Path) -> Vec<PathBuf> {
    if path.is_dir() {
        return collection::in_folder(path, false);
    }
    let Some(ext) = path.extension() else {
        return Vec::new();
    };
    if ext.eq_ignore_ascii_case("oagmod") {
        vec![path.to_path_buf()]
    } else if ext.eq_ignore_ascii_case("zip") {
        collection::in_zip(path)
    } else {
        Vec::new()
    }
}

/// Texture-pack collections: one download that holds several packs under a `Texture Packs`
/// folder (`docs/tools/mods.md`, "Pack collections"). Only a pack this build recognises is
/// offered, so a collection's DuckStation or N64 packs are left out quietly.
mod collection {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use crate::container::NESTED;
    use crate::{Container, MANIFEST, texture_pack};

    /// The folder a collection keeps its packs in, any case.
    const FOLDER: &str = "Texture Packs";

    /// How far below a collection's `Texture Packs` folder a pack is looked for.
    const DEPTH: usize = 3;

    fn is_folder(name: &str) -> bool {
        name.eq_ignore_ascii_case(FOLDER)
    }

    /// What a folder offers: itself or its `textures.zip` when it is a mod or a pack, else,
    /// when it is (or, `inside`, lies in) a collection, every pack under it.
    pub(super) fn in_folder(dir: &Path, inside: bool) -> Vec<PathBuf> {
        in_folder_at(dir, inside, DEPTH)
    }

    fn in_folder_at(dir: &Path, inside: bool, depth: usize) -> Vec<PathBuf> {
        if dir.join(MANIFEST).is_file() {
            return vec![dir.to_path_buf()];
        }
        let zip = dir.join(texture_pack::ZIP);
        if zip.is_file() {
            return vec![zip];
        }
        if dir.join(texture_pack::INI).is_file() || holds_pcsx2(dir) {
            return vec![dir.to_path_buf()];
        }
        let Ok(read) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let children: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
        let collects = inside
            || dir
                .file_name()
                .is_some_and(|name| is_folder(&name.to_string_lossy()))
            || children.iter().any(|child| {
                child.is_dir()
                    && child
                        .file_name()
                        .is_some_and(|name| is_folder(&name.to_string_lossy()))
            });
        if !collects || depth == 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for child in children {
            if child.is_dir() {
                out.extend(in_folder_at(&child, true, depth - 1));
            } else if child
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
                && is_pack(&child)
            {
                out.push(child);
            }
        }
        out.sort();
        out
    }

    /// Whether `dir` has a `textures/<serial>/replacements` folder.
    fn holds_pcsx2(dir: &Path) -> bool {
        std::fs::read_dir(dir.join("textures")).is_ok_and(|read| {
            read.flatten()
                .any(|serial| serial.path().join("replacements").is_dir())
        })
    }

    /// Whether the zip at `path` (or inside one) is a pack this build reads.
    fn is_pack(path: &Path) -> bool {
        Container::open(path).is_ok_and(|c| {
            c.names()
                .iter()
                .any(|name| texture_pack::is_pack_entry(name))
        })
    }

    /// What a `.zip` offers: itself when it is a mod or a pack (or nothing here is), else
    /// every pack inside it, as `<zip>!/<inside>`.
    pub(super) fn in_zip(path: &Path) -> Vec<PathBuf> {
        let Ok(container) = Container::open(path) else {
            return vec![path.to_path_buf()];
        };
        let names = container.names();
        if container.contains(MANIFEST) || names.iter().any(|n| texture_pack::is_pack_entry(n)) {
            return vec![path.to_path_buf()];
        }
        let found = inside(path, &names);
        if found.is_empty() {
            vec![path.to_path_buf()]
        } else {
            found
        }
    }

    fn inside(outer: &Path, names: &[String]) -> Vec<PathBuf> {
        let mut places = BTreeSet::new();
        for name in names {
            let lower = name.to_ascii_lowercase();
            let leaf = lower.rsplit('/').next().unwrap_or(&lower);
            let in_collection = name.split('/').any(is_folder);
            if lower.ends_with(".zip") && (leaf == texture_pack::ZIP || in_collection) {
                places.insert(name.clone());
            } else if let Some(dir) = name.strip_suffix(texture_pack::INI)
                && (dir.is_empty() || dir.ends_with('/'))
            {
                places.insert(dir.to_string());
            } else if let Some(at) = name.find("textures/")
                && (at == 0 || name.as_bytes()[at - 1] == b'/')
                && texture_pack::is_pack_entry(&name[at..])
            {
                places.insert(name[..at].to_string());
            }
        }
        places
            .into_iter()
            .filter(|place| !place.is_empty())
            .map(|place| PathBuf::from(format!("{}{NESTED}{place}", outer.display())))
            .filter(|candidate| is_pack(candidate))
            .collect()
    }
}

/// A candidate the search left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The folder, `.zip` or `.oagmod`.
    pub path: PathBuf,
    /// The mod's id, when its manifest was read before the reason arose.
    pub id: Option<String>,
    /// Why it was left out.
    pub reason: String,
}

impl Failed {
    /// [`Self::reason`] without the leading `<path>: `, for a list that names the file already.
    #[must_use]
    pub fn cause(&self) -> &str {
        self.reason
            .strip_prefix(&format!("{}: ", self.path.display()))
            .unwrap_or(&self.reason)
    }

    /// The path's last component, which is what a list names a mod that never opened by.
    #[must_use]
    pub fn file_name(&self) -> String {
        self.path.file_name().map_or_else(
            || self.path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.reason)
    }
}

/// What a search loaded, and what it had to leave out.
#[derive(Debug, Default)]
pub struct Loaded {
    /// The mods that opened, in the order found.
    pub mods: Vec<Mod>,
    /// Each candidate left out, with the reason; its `Display` is the load report's line.
    pub failed: Vec<Failed>,
}

/// A `.zip` a build was handed in memory, named as its file would be.
struct Packaged {
    name: String,
    bytes: Arc<[u8]>,
}

/// What [`register_packaged`] was handed. Written before boot and only read after.
static PACKAGED: RwLock<Vec<Packaged>> = RwLock::new(Vec::new());

/// Hands [`load`] a mod zip held in memory: what a build with no file system to search
/// carries (the web build, `docs/tools/web.md`, "Official mods"). `name` is its file name,
/// which a load report shows.
pub fn register_packaged(name: &str, bytes: Vec<u8>) {
    PACKAGED
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(Packaged {
            name: name.to_string(),
            bytes: bytes.into(),
        });
}

fn packaged() -> Vec<(PathBuf, Result<Mod, Error>)> {
    PACKAGED
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|mod_| {
            (
                PathBuf::from(&mod_.name),
                Mod::from_zip_bytes(&mod_.name, mod_.bytes.clone()),
            )
        })
        .collect()
}

/// Opens every candidate under `bases`, then every zip [`register_packaged`] was handed. A
/// broken one, a second copy of an id already loaded, and one for another game version are
/// left out and named in [`Loaded::failed`]: a bad mod never stops the game from starting.
#[must_use]
pub fn load(bases: &[PathBuf], game: &semver::Version) -> Loaded {
    let mut loaded = Loaded::default();
    let on_disk = search(bases).into_iter().map(|found| {
        let opened = Mod::open(&found.path);
        (found.path, opened)
    });
    for (path, opened) in on_disk.chain(packaged()) {
        match opened {
            Ok(module) => {
                if !module.manifest.works_with(game) {
                    loaded.failed.push(Failed {
                        reason: format!(
                            "{}: {} asks for oag {}, this is {game}",
                            path.display(),
                            module.manifest.id,
                            module
                                .manifest
                                .oag
                                .as_ref()
                                .map_or_else(String::new, ToString::to_string),
                        ),
                        id: Some(module.manifest.id.clone()),
                        path,
                    });
                } else if let Some(first) = loaded
                    .mods
                    .iter()
                    .find(|have| have.manifest.id == module.manifest.id)
                {
                    loaded.failed.push(Failed {
                        reason: format!(
                            "{}: id {:?} is already loaded from {}",
                            path.display(),
                            module.manifest.id,
                            first.label()
                        ),
                        id: Some(module.manifest.id.clone()),
                        path,
                    });
                } else {
                    loaded.mods.push(module);
                }
            }
            Err(error) => loaded.failed.push(Failed {
                reason: error_line(&error),
                id: None,
                path,
            }),
        }
    }
    loaded
}

fn error_line(error: &Error) -> String {
    error.to_string()
}

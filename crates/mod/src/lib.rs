//! Mods: content a player adds to the game without touching the program.
//!
//! A mod is a folder, a `.zip` or a `.oagmod` (a zip container under this
//! project's own extension) holding an `oag-mod.toml` manifest and, by
//! convention, a `menu.toml` and `strings/<language>.toml`. It is **read in
//! place**: a folder is read file by file, a zip entry by entry, and nothing is
//! unpacked to disk. The format is [`docs/tools/mods.md`]'s subject; the model
//! is ADR-0066.
//!
//! This crate knows nothing of menus or titles. It finds mods ([`discover`]),
//! checks a manifest ([`Manifest`]), and hands a loaded [`Mod`]'s files to
//! whoever reads that kind of content. The game's own extras ride in the same
//! shape as [`extras`], embedded in the binary.
//!
//! [`docs/tools/mods.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/tools/mods.md

pub mod campaign;
// The console targets read no mods from files (`container_absent.rs`), only the embedded ones.
#[cfg_attr(
    any(target_os = "psp", target_os = "horizon"),
    path = "container_absent.rs"
)]
mod container;
mod discover;
pub mod extras;
mod manifest;
mod origin;
#[cfg(not(any(target_arch = "wasm32", target_os = "psp", target_os = "horizon")))]
pub mod pack;
mod revision;
pub mod rumble;
#[cfg(not(any(target_arch = "wasm32", target_os = "psp", target_os = "horizon")))]
pub mod share;
mod shipped;
pub mod texture_file;
pub mod texture_pack;

pub use container::Container;
pub use discover::{
    EXAMPLES, Failed, Found, Loaded, OFFICIAL, SEARCH_ENV, TEXTURE_PACKS, candidates, load,
    mods_search_path, register_packaged, search, user_mods_dir,
};
pub use manifest::{
    CampaignMedals, Channels, Error as ManifestError, Extension, License, MANIFEST, MAX_CHANNELS,
    Manifest, MedalSource, ModEffect, PackFormat, Rules, SCHEMA_KIND, SCHEMA_MAJOR, TexturePack,
    Track,
};
pub use origin::{Origin, Stamp};
pub use revision::checkout_head;
pub use shipped::shipped_files;

/// Why a mod could not be opened or read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file system refused.
    #[error("{origin}: {source}")]
    Io {
        /// The mod's path or name.
        origin: String,
        /// What the OS said.
        source: std::io::Error,
    },
    /// The container is not a readable zip, or an entry in it is not.
    #[cfg(not(any(target_os = "psp", target_os = "horizon")))]
    #[error("{origin}: {source}")]
    Zip {
        /// The mod's path.
        origin: String,
        /// What the zip reader said.
        source: zip::result::ZipError,
    },
    /// No `oag-mod.toml` at the root.
    #[error("{0}: no oag-mod.toml at the root")]
    NoManifest(String),
    /// The manifest is there and is wrong.
    #[error("{origin}: {source}")]
    Manifest {
        /// The mod's path.
        origin: String,
        /// What is wrong with it.
        source: ManifestError,
    },
    /// A file name that escapes the mod (`..`) or is absolute.
    #[error("{origin}: {name:?} is not a path inside the mod")]
    BadName {
        /// The mod's path.
        origin: String,
        /// The name asked for.
        name: String,
    },
}

/// A mod, opened: its manifest and a reader for its files. A clone reads the
/// same files.
#[derive(Debug, Clone)]
pub struct Mod {
    /// The checked manifest.
    pub manifest: Manifest,
    container: Container,
}

impl Mod {
    /// Opens a folder, a `.zip` or a `.oagmod` and checks its manifest.
    ///
    /// # Errors
    ///
    /// The container will not open, has no manifest, or the manifest is wrong.
    pub fn open(path: &std::path::Path) -> Result<Self, Error> {
        Self::from_container(Container::open(path)?)
    }

    /// A `.zip` held in memory.
    ///
    /// # Errors
    ///
    /// As [`Self::open`].
    pub fn from_zip_bytes(label: &str, bytes: std::sync::Arc<[u8]>) -> Result<Self, Error> {
        Self::from_container(Container::zip_bytes(label, bytes)?)
    }

    /// A mod over an already opened container.
    ///
    /// # Errors
    ///
    /// No manifest, or a wrong one.
    pub fn from_container(container: Container) -> Result<Self, Error> {
        let origin = container.label();
        let Some(bytes) = container.read(MANIFEST)? else {
            return texture_pack::recognise(&container)
                .map(|manifest| Self {
                    manifest,
                    container,
                })
                .ok_or(Error::NoManifest(origin));
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut manifest = Manifest::parse(&text, &|name| container.contains(name))
            .map_err(|source| Error::Manifest { origin, source })?;
        if let Some(pack) = manifest
            .texture_pack
            .as_mut()
            .filter(|p| p.serials.is_empty())
        {
            pack.serials = texture_pack::pack_serials(&container, pack);
        }
        Ok(Self {
            manifest,
            container,
        })
    }

    /// Where this mod came from, for a load report.
    #[must_use]
    pub fn label(&self) -> String {
        self.container.label()
    }

    /// The container's origin kind.
    #[must_use]
    pub fn origin(&self) -> Origin {
        self.container.origin()
    }

    /// One file by its path inside the mod, or `None` when the mod has none.
    ///
    /// # Errors
    ///
    /// The path escapes the mod, or the entry will not read.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        self.container.read(name)
    }

    /// One file as UTF-8 text.
    ///
    /// # Errors
    ///
    /// As [`Self::read`]; a file that is not UTF-8 reads lossily.
    pub fn read_text(&self, name: &str) -> Result<Option<String>, Error> {
        Ok(self
            .read(name)?
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// Whether the mod holds its own texture file ([`texture_file::FILE`]).
    #[must_use]
    pub fn has_texture_file(&self) -> bool {
        self.container.contains(texture_file::FILE)
    }

    /// The file `name` on disk, for a mod that is a folder; `None` otherwise.
    /// What a reader that takes a path (a track file and the `.glb` beside it)
    /// needs.
    #[must_use]
    pub fn local_path(&self, name: &str) -> Option<std::path::PathBuf> {
        self.container.local_path(name)
    }

    /// [`Container::stamp`].
    #[must_use]
    pub fn stamp(&self) -> Option<Stamp> {
        self.container.stamp()
    }

    /// Every file in the mod, by path.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.container.names()
    }

    /// The event channels the mod's track files publish (`[channels] publishes` of each
    /// `*.track.toml`), in file order: what a listener in another mod hears from a track
    /// without a module. A file that does not read or parse publishes nothing here; loading
    /// the track says why.
    #[must_use]
    pub fn track_channels(&self) -> Vec<String> {
        #[derive(serde::Deserialize)]
        struct Table {
            #[serde(default)]
            publishes: Vec<String>,
        }
        #[derive(serde::Deserialize)]
        struct File {
            channels: Option<Table>,
        }
        let mut out = Vec::new();
        for name in self.names().iter().filter(|n| n.ends_with(".track.toml")) {
            let Ok(Some(text)) = self.read_text(name) else {
                continue;
            };
            if let Ok(File {
                channels: Some(table),
            }) = toml::from_str::<File>(&text)
            {
                out.extend(table.publishes);
            }
        }
        out
    }

    /// The mod's menu file, `menu.toml`, when it has one.
    ///
    /// # Errors
    ///
    /// As [`Self::read_text`].
    pub fn menu(&self) -> Result<Option<String>, Error> {
        self.read_text("menu.toml")
    }

    /// The mod's strings for `language` (`strings/<language>.toml`), when it has them.
    ///
    /// # Errors
    ///
    /// As [`Self::read_text`].
    pub fn strings(&self, language: &str) -> Result<Option<String>, Error> {
        self.read_text(&format!("strings/{}.toml", language.to_ascii_lowercase()))
    }

    /// One line for the load report: id, version, license, where from.
    #[must_use]
    pub fn describe(&self) -> String {
        let m = &self.manifest;
        // A folder in a git checkout names its commit: a submodule `git pull` left behind
        // loads its old files with nothing else to tell.
        let git = (self.local_path(""))
            .and_then(|dir| checkout_head(&dir))
            .map_or_else(String::new, |hash| format!(", git {hash}"));
        format!(
            "{} {} ({}{git}) license: {}",
            m.id,
            m.version,
            self.label(),
            m.license.report()
        )
    }
}

#[cfg(test)]
mod tests;

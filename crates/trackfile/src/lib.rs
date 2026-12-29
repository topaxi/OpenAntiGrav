//! This project's own custom-track format (ADR-0063): a glTF 2.0 binary (`.glb`)
//! holding every number the race reads, and a TOML manifest beside it holding the
//! version, the names and the integer structure.
//!
//! **Nothing here is measured off an original game.** The model is the plain
//! data a race already consumes from a disc circuit (`oag_vex` types), so a
//! disc exporter and a foreign importer both target it and the simulation learns
//! nothing of where a track came from. What the format has no field for is
//! [`ABSENT`]; a loader names it rather than borrowing it from a host.
//!
//! Every `f32` the simulation reads travels as little-endian binary in a glTF
//! accessor, never as decimal text, so a read is bit-identical on every
//! platform and a write-read round trip is exact.

// What only the readers and writers use is unused where they are stood in for.
#![cfg_attr(any(target_os = "psp", target_os = "horizon"), allow(dead_code))]

pub mod art;
mod error;
pub mod fixture;
// The console targets link no glTF reader, so they read and write no track file: the two
// halves are stood in for. The model types are the race's own and stay.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), path = "glb_absent.rs")]
mod glb;
#[cfg_attr(
    any(target_os = "psp", target_os = "horizon"),
    path = "manifest_absent.rs"
)]
mod manifest;
mod model;
pub mod moving;
mod pads;
pub mod props;
pub mod sends;

use std::path::{Path, PathBuf};

/// The schema kind a manifest declares in its `[toml-schema]` header.
pub const SCHEMA_KIND: &str = "track";
/// The one schema major this reader reads. A file of another major is refused
/// by name. There is no minor: a compatible addition goes into the same `v1`
/// schema, and a reader of this major reports a key it does not know as unread.
pub const FORMAT_MAJOR: u32 = 1;

pub use error::Error;
pub use model::{ABSENT, AIR_SECONDS, Loaded, Loading, Track};
pub use moving::Trapped;
pub use pads::{MAX_WEAPON_SETS, PadRule, PadRules};

/// A manifest and its glb as bytes: what [`write`] puts on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// The TOML manifest.
    pub manifest: String,
    /// The glTF binary.
    pub glb: Vec<u8>,
}

/// Serialises `track` to its manifest and glb.
///
/// `glb_name` is the file name the manifest records for the glb, relative to
/// the manifest's own directory.
///
/// # Errors
///
/// A track the format cannot hold: an empty id, an empty collision mesh, a
/// non-finite number, a count past what the format indexes.
pub fn to_parts(track: &Track, glb_name: &str) -> Result<Parts, Error> {
    props::check(track)?;
    moving::check(track)?;
    let glb = glb::write(track)?;
    let manifest = manifest::write(track, glb_name)?;
    Ok(Parts { manifest, glb })
}

/// Reads a track from a manifest and the bytes of the glb it names.
///
/// # Errors
///
/// Malformed or unsupported input, each named: an unknown major version, a
/// count the manifest and the glb disagree on, an unknown collision tag, a
/// transformed record node, a strided or mistyped accessor.
pub fn from_parts(manifest: &str, glb: &[u8]) -> Result<Loaded, Error> {
    let parsed = manifest::read(manifest)?;
    glb::read(parsed, glb)
}

/// Writes `track` as `<manifest>` and the glb beside it (same stem, `.glb`).
///
/// # Errors
///
/// As [`to_parts`], and any I/O failure.
pub fn write(track: &Track, manifest: &Path) -> Result<(), Error> {
    let glb_path = glb_path_beside(manifest);
    let name = glb_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::Path(manifest.display().to_string()))?
        .to_string();
    let parts = to_parts(track, &name)?;
    std::fs::write(&glb_path, parts.glb).map_err(|e| Error::io(&glb_path, &e))?;
    std::fs::write(manifest, parts.manifest).map_err(|e| Error::io(manifest, &e))
}

/// Reads the track whose manifest is at `manifest`.
///
/// # Errors
///
/// As [`from_parts`], and any I/O failure.
pub fn read(manifest: &Path) -> Result<Loaded, Error> {
    let text = std::fs::read_to_string(manifest).map_err(|e| Error::io(manifest, &e))?;
    let parsed = manifest::read(&text)?;
    let glb_path = manifest
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(&parsed.glb);
    let bytes = std::fs::read(&glb_path).map_err(|e| Error::io(&glb_path, &e))?;
    glb::read(parsed, &bytes)
}

/// What the manifest at `manifest` supplies of its own loading screen (`[loading]`), without
/// reading the glb: the loading screen goes up before the track is built.
///
/// # Errors
///
/// As [`from_parts`] for the manifest alone, and any I/O failure.
pub fn read_loading(manifest: &Path) -> Result<Option<Loading>, Error> {
    let text = std::fs::read_to_string(manifest).map_err(|e| Error::io(manifest, &e))?;
    Ok(manifest::read(&text)?.loading)
}

/// What the manifest at `manifest` says of the track without its glb: the title, the host and
/// the titles it is offered on. For a list that must name a file whose geometry will not read.
///
/// # Errors
///
/// As [`read_loading`].
pub fn read_heading(manifest: &Path) -> Result<Heading, Error> {
    let text = std::fs::read_to_string(manifest).map_err(|e| Error::io(manifest, &e))?;
    let parsed = manifest::read(&text)?;
    Ok(Heading {
        title: parsed.title,
        host: parsed.host,
        titles: parsed.titles,
    })
}

/// [`read_heading`]'s answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub title: String,
    pub host: Option<String>,
    pub titles: Vec<String>,
}

fn glb_path_beside(manifest: &Path) -> PathBuf {
    let stem = manifest
        .file_name()
        .and_then(|n| n.to_str())
        .map_or("track", |n| n.trim_suffix(".track.toml"));
    manifest.with_file_name(format!("{stem}.glb"))
}

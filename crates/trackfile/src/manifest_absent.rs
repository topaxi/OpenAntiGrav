//! Stands in for `manifest.rs` on the console targets (`psp`, `horizon`): a track file is
//! refused before it is parsed.

use crate::{Error, Loading, Track};

pub(crate) const REFUSAL: &str = "this build reads no track files";

/// What `read` would give of a manifest; there is never one.
pub(crate) struct Parsed {
    pub(crate) glb: String,
    pub(crate) loading: Option<Loading>,
    pub(crate) title: String,
    pub(crate) host: Option<String>,
    pub(crate) titles: Vec<String>,
}

pub(crate) fn write(_track: &Track, _glb_name: &str) -> Result<String, Error> {
    Err(Error::Manifest(REFUSAL.into()))
}

pub(crate) fn read(_text: &str) -> Result<Parsed, Error> {
    Err(Error::Manifest(REFUSAL.into()))
}

//! Stands in for `glb.rs` on the console targets (`psp`, `horizon`).

use crate::manifest::{Parsed, REFUSAL};
use crate::{Error, Loaded, Track};

pub(crate) fn write(_track: &Track) -> Result<Vec<u8>, Error> {
    Err(Error::Glb(REFUSAL.into()))
}

pub(crate) fn read(_manifest: Parsed, _bytes: &[u8]) -> Result<Loaded, Error> {
    Err(Error::Glb(REFUSAL.into()))
}

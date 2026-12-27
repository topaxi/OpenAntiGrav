//! Stands in for `read.rs` on the console targets (`psp`, `horizon`), which link no glTF
//! reader.

use super::OwnHull;

/// Why an own hull was not read.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// This build reads none.
    #[error("this build reads no own hull file")]
    Unread,
}

/// Refuses every file.
///
/// # Errors
///
/// Always.
pub fn parse(_bytes: &[u8]) -> Result<OwnHull, ReadError> {
    Err(ReadError::Unread)
}

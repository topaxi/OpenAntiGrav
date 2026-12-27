//! Stands in for `unzip.rs` on the console targets (`psp`, `horizon`): no zip opens.

use std::convert::Infallible;
use std::io::Read;
use std::marker::PhantomData;
use std::path::PathBuf;

/// Why a zip did not open.
#[derive(Debug, thiserror::Error)]
#[error("this build reads no zip")]
pub(super) struct Unread;

/// An archive, of which these targets have none.
pub(super) struct ZipArchive<R> {
    never: Infallible,
    reader: PhantomData<R>,
}

pub(super) struct Member {
    never: Infallible,
}

impl<R> ZipArchive<R> {
    pub(super) fn new(_reader: R) -> Result<Self, Unread> {
        Err(Unread)
    }

    pub(super) fn len(&self) -> usize {
        match self.never {}
    }

    pub(super) fn by_index(&mut self, _index: usize) -> Result<Member, Unread> {
        match self.never {}
    }
}

impl Member {
    pub(super) fn enclosed_name(&self) -> Option<PathBuf> {
        match self.never {}
    }

    pub(super) fn size(&self) -> u64 {
        match self.never {}
    }
}

impl Read for Member {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        match self.never {}
    }
}

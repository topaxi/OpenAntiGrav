//! Paths of the form `device:/folder/file`.

use core::ffi::c_int;

use crate::abi::PATH_MAX;

/// A path in a fixed buffer, kept zero terminated.
#[derive(Clone, Copy)]
pub struct PathBuf {
    bytes: [u8; PATH_MAX],
    len: usize,
}

impl PathBuf {
    pub const fn new() -> Self {
        PathBuf {
            bytes: [0; PATH_MAX],
            len: 0,
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    /// The path with its terminating zero.
    pub fn with_nul(&self) -> &[u8] {
        &self.bytes[..=self.len]
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn push(&mut self, part: &[u8]) -> Result<(), c_int> {
        let end = self.len + part.len();
        if end >= PATH_MAX {
            return Err(libc::ENAMETOOLONG);
        }
        self.bytes[self.len..end].copy_from_slice(part);
        self.bytes[end] = 0;
        self.len = end;
        Ok(())
    }

    fn truncate(&mut self, len: usize) {
        self.len = len;
        self.bytes[len] = 0;
    }
}

impl Default for PathBuf {
    fn default() -> Self {
        Self::new()
    }
}

/// The device a path names before its first colon, and the rest.
pub fn split_device(path: &[u8]) -> (Option<&[u8]>, &[u8]) {
    match path.iter().position(|b| *b == b':') {
        Some(at) => (Some(&path[..at]), &path[at + 1..]),
        None => (None, path),
    }
}

/// An absolute path without `.`, `..` or repeated slashes. A relative `path` starts at `cwd`,
/// which is itself absolute and names its device; a path naming another device starts at that
/// device's root. `..` at a root stays there.
pub fn resolve(cwd: &[u8], path: &[u8]) -> Result<PathBuf, c_int> {
    if path.is_empty() {
        return Err(libc::ENOENT);
    }
    if path.len() >= PATH_MAX {
        return Err(libc::ENAMETOOLONG);
    }
    let (cwd_device, cwd_rest) = split_device(cwd);
    let (device, rest) = split_device(path);
    let device = device.or(cwd_device);
    let mut out = PathBuf::new();
    if let Some(device) = device {
        out.push(device)?;
        out.push(b":")?;
    }
    let root = out.len;
    out.push(b"/")?;
    let from_cwd = !rest.starts_with(b"/") && device == cwd_device;
    let start: &[u8] = if from_cwd { cwd_rest } else { b"" };
    for part in start
        .split(|b| *b == b'/')
        .chain(rest.split(|b| *b == b'/'))
    {
        match part {
            b"" | b"." => {}
            b".." => {
                let end = out.as_bytes()[root..]
                    .iter()
                    .rposition(|b| *b == b'/')
                    .map_or(root + 1, |at| (root + at).max(root + 1));
                out.truncate(end);
            }
            part => {
                if out.as_bytes().last() != Some(&b'/') {
                    out.push(b"/")?;
                }
                out.push(part)?;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;

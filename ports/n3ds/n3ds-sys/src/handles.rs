//! The descriptor table: descriptors name open files, a file lives as long as a descriptor
//! names it or a call is using it.

use core::ffi::c_int;

/// Descriptors, and open files, the program may hold at once.
pub const MAX_FDS: usize = 256;

#[derive(Clone, Copy)]
struct Entry<P> {
    payload: P,
    refs: u32,
}

/// A file a call is using: give `id` back to [`Table::release`].
pub struct Borrowed<P> {
    pub id: usize,
    pub payload: P,
}

pub struct Table<P: Copy> {
    /// File index plus one; zero is a free descriptor.
    fds: [u16; MAX_FDS],
    files: [Option<Entry<P>>; MAX_FDS],
}

impl<P: Copy> Table<P> {
    pub const fn new() -> Self {
        Table {
            fds: [0; MAX_FDS],
            files: [const { None }; MAX_FDS],
        }
    }

    /// A table whose first descriptors are already open.
    pub const fn with_standard<const N: usize>(payloads: [P; N]) -> Self {
        let mut table = Self::new();
        let mut at = 0;
        while at < N {
            table.fds[at] = at as u16 + 1;
            table.files[at] = Some(Entry {
                payload: payloads[at],
                refs: 1,
            });
            at += 1;
        }
        table
    }

    fn file_of(&self, fd: c_int) -> Result<usize, c_int> {
        usize::try_from(fd)
            .ok()
            .and_then(|fd| self.fds.get(fd))
            .filter(|id| **id != 0)
            .map(|id| usize::from(*id) - 1)
            .ok_or(libc::EBADF)
    }

    fn free_fd(&self) -> Result<usize, c_int> {
        self.fds.iter().position(|id| *id == 0).ok_or(libc::EMFILE)
    }

    /// The lowest free descriptor, naming a new file.
    pub fn insert(&mut self, payload: P) -> Result<c_int, c_int> {
        let fd = self.free_fd()?;
        let id = self
            .files
            .iter()
            .position(Option::is_none)
            .ok_or(libc::EMFILE)?;
        self.files[id] = Some(Entry { payload, refs: 1 });
        self.fds[fd] = id as u16 + 1;
        Ok(fd as c_int)
    }

    pub fn get(&self, fd: c_int) -> Result<P, c_int> {
        let id = self.file_of(fd)?;
        self.files[id]
            .as_ref()
            .map(|e| e.payload)
            .ok_or(libc::EBADF)
    }

    /// The file a call works on, kept alive until [`Table::release`].
    pub fn borrow(&mut self, fd: c_int) -> Result<Borrowed<P>, c_int> {
        let id = self.file_of(fd)?;
        let entry = self.files[id].as_mut().ok_or(libc::EBADF)?;
        entry.refs += 1;
        Ok(Borrowed {
            id,
            payload: entry.payload,
        })
    }

    /// Gives one reference back; the payload is returned when it was the last, to be closed.
    #[must_use]
    pub fn release(&mut self, id: usize) -> Option<P> {
        let entry = self.files.get_mut(id)?.as_mut()?;
        entry.refs -= 1;
        if entry.refs > 0 {
            return None;
        }
        self.files[id].take().map(|e| e.payload)
    }

    /// Frees the descriptor. `Ok(Some)` is a file nothing names or uses any more.
    pub fn close(&mut self, fd: c_int) -> Result<Option<P>, c_int> {
        let id = self.file_of(fd)?;
        self.fds[fd as usize] = 0;
        Ok(self.release(id))
    }

    pub fn dup(&mut self, fd: c_int) -> Result<c_int, c_int> {
        let id = self.file_of(fd)?;
        let new = self.free_fd()?;
        self.files[id].as_mut().ok_or(libc::EBADF)?.refs += 1;
        self.fds[new] = id as u16 + 1;
        Ok(new as c_int)
    }

    /// Makes `new` name what `old` names. `Ok(Some)` is what `new` named before and nothing
    /// names now.
    pub fn dup2(&mut self, old: c_int, new: c_int) -> Result<Option<P>, c_int> {
        let id = self.file_of(old)?;
        let at = usize::try_from(new)
            .ok()
            .filter(|new| *new < MAX_FDS)
            .ok_or(libc::EBADF)?;
        if old == new {
            return Ok(None);
        }
        self.files[id].as_mut().ok_or(libc::EBADF)?.refs += 1;
        let gone = self.close(new).unwrap_or(None);
        self.fds[at] = id as u16 + 1;
        Ok(gone)
    }
}

impl<P: Copy> Default for Table<P> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;

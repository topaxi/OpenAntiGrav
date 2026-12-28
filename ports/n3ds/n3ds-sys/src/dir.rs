//! Directory streams, `opendir` to `closedir`.

use core::ffi::{c_char, c_int};
use core::mem::MaybeUninit;

use crate::abi::{DirIter, Reent};
use crate::files::{Device, Files, call, path_bytes};

/// Longest name a `dirent` holds, its terminating zero not included.
const NAME_MAX: usize = 255;
/// Room for what a device writes as a name before it is measured.
const NAME_ROOM: usize = 4 * (NAME_MAX + 1);

/// `DIR`, followed by the device's own state.
#[repr(C, align(8))]
pub struct Dir {
    iter: DirIter,
    index: usize,
    generation: u32,
    entry: libc::dirent,
}

impl Files {
    /// # Safety
    /// `r` is the calling thread's state and `path` a zero terminated string.
    pub unsafe fn open_dir(&self, r: *mut Reent, path: *const c_char) -> Result<*mut Dir, c_int> {
        // SAFETY: as the caller's.
        let device = self.device_for(unsafe { path_bytes(path) }?)?;
        let ops = device.ops();
        let open = ops.diropen_r.ok_or(libc::ENOSYS)?;
        ops.dirnext_r.ok_or(libc::ENOSYS)?;
        let size = size_of::<Dir>()
            .checked_add(ops.dir_state_size)
            .ok_or(libc::ENOMEM)?;
        // SAFETY: a zeroed block of `size` bytes, `malloc`'s alignment being 8.
        let dir = unsafe { libc::calloc(1, size) }.cast::<Dir>();
        if dir.is_null() {
            return Err(libc::ENOMEM);
        }
        // SAFETY: the block holds the `Dir` and the device's state behind it.
        let out = unsafe {
            (*dir).iter = DirIter {
                device: device.index as c_int,
                dir_struct: dir.add(1).cast(),
            };
            (*dir).index = device.index;
            (*dir).generation = self.generation(device.index);
            let iter = &raw mut (*dir).iter;
            call(r, device, || {
                if open(r, iter, path).is_null() { -1 } else { 0 }
            })
        };
        if let Err(errno) = out {
            // SAFETY: the block was never handed out.
            unsafe { libc::free(dir.cast()) };
            return Err(errno);
        }
        Ok(dir)
    }

    /// The device of a stream, if it is still there.
    ///
    /// # Safety
    /// `dir` is an open stream.
    unsafe fn dir_device(&self, dir: *mut Dir) -> Result<Device, c_int> {
        // SAFETY: as the caller's.
        let (index, generation) = unsafe { ((*dir).index, (*dir).generation) };
        if self.generation(index) != generation {
            return Err(libc::ENODEV);
        }
        self.device_at(index)
    }

    /// The next entry, or null at the end. `errno` is written for an error alone, so a caller
    /// that cleared it can tell the two apart.
    ///
    /// # Safety
    /// `r` is the calling thread's state and `dir` an open stream.
    pub unsafe fn read_dir(
        &self,
        r: *mut Reent,
        dir: *mut Dir,
    ) -> Result<*mut libc::dirent, c_int> {
        // SAFETY: as the caller's.
        let device = unsafe { self.dir_device(dir) }?;
        let next = device.ops().dirnext_r.ok_or(libc::ENOSYS)?;
        let mut name = [0 as c_char; NAME_ROOM];
        let mut st = MaybeUninit::<libc::stat>::zeroed();
        // SAFETY: the stream is open, and the buffers have the room a device asks for.
        unsafe {
            let before = (*r).errno();
            let iter = &raw mut (*dir).iter;
            let out = call(r, device, || {
                next(r, iter, name.as_mut_ptr(), st.as_mut_ptr())
            });
            (*r).set_errno(before);
            match out {
                Err(libc::ENOENT) => return Ok(core::ptr::null_mut()),
                Err(errno) => return Err(errno),
                Ok(_) => {}
            }
            let len = name
                .iter()
                .position(|c| *c == 0)
                .filter(|len| *len <= NAME_MAX)
                .ok_or(libc::ENAMETOOLONG)?;
            let st = st.assume_init();
            let entry = &raw mut (*dir).entry;
            (*entry).d_ino = st.st_ino as _;
            (*entry).d_type = ((st.st_mode & 0o170_000) >> 12) as u8;
            (&mut (*entry).d_name)[..len].copy_from_slice(&name[..len]);
            (&mut (*entry).d_name)[len] = 0;
            Ok(entry)
        }
    }

    /// # Safety
    /// `r` is the calling thread's state and `dir` an open stream, unusable afterwards.
    pub unsafe fn close_dir(&self, r: *mut Reent, dir: *mut Dir) -> Result<(), c_int> {
        if dir.is_null() {
            return Err(libc::EBADF);
        }
        // SAFETY: as the caller's.
        let out = match unsafe { self.dir_device(dir) } {
            Ok(device) => match device.ops().dirclose_r {
                // SAFETY: the stream is open.
                Some(close) => unsafe {
                    let iter = &raw mut (*dir).iter;
                    call(r, device, || close(r, iter)).map(|_| ())
                },
                None => Ok(()),
            },
            Err(_) => Ok(()),
        };
        // SAFETY: the stream is the start of its `calloc` block.
        unsafe { libc::free(dir.cast()) };
        out
    }
}

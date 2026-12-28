//! Descriptors and paths, dispatched to the devices. A device sees `errno` and `deviceData` in
//! the calling thread's state; no lock is held while it runs.

use core::ffi::{CStr, c_char, c_int};

use crate::abi::{Devoptab, Handle, PATH_MAX, PathFn, Reent, STD_MAX, STD_STREAMS};
use crate::device::{self, List};
use crate::handles::Table;
use crate::lock::Lock;
use crate::path::{self, PathBuf};

/// Where `fileStruct` starts behind the handle, so a device's 64 bit fields stay aligned.
const FILE_STRUCT_AT: usize = 16;

/// An open file.
#[derive(Clone, Copy)]
pub struct Open {
    handle: *mut Handle,
    /// The device slot's count when the file was opened; a removed device is never called.
    generation: u32,
    owned: bool,
}

struct State {
    list: *mut List,
    default: usize,
    generations: [u32; STD_MAX],
    table: Table<Open>,
    /// The working directory; empty until a `chdir`.
    cwd: PathBuf,
}

/// A device and its slot.
#[derive(Clone, Copy)]
pub struct Device {
    pub ops: *const Devoptab,
    pub index: usize,
}

impl Device {
    pub fn ops<'a>(self) -> &'a Devoptab {
        // SAFETY: a slot's device outlives its place in the table.
        unsafe { &*self.ops }
    }
}

/// The file layer over one device table.
pub struct Files {
    state: Lock<State>,
}

/// Runs a device operation and turns its `-1` into the errno it left. One that succeeds leaves
/// the caller's errno as it was, so a clean-up after a failure does not hide the failure's cause.
///
/// # Safety
/// `r` is the calling thread's state.
pub unsafe fn call<T: PartialOrd + Default>(
    r: *mut Reent,
    device: Device,
    run: impl FnOnce() -> T,
) -> Result<T, c_int> {
    // SAFETY: as the caller's.
    let before = unsafe {
        Reent::set_device_data(r, device.ops().device_data);
        let before = (*r).errno();
        (*r).set_errno(0);
        before
    };
    let out = run();
    if out < T::default() {
        // SAFETY: as the caller's.
        let errno = unsafe { (*r).errno() };
        return Err(if errno == 0 { libc::EIO } else { errno });
    }
    // SAFETY: as the caller's.
    unsafe { (*r).set_errno(before) };
    Ok(out)
}

/// A C string no longer than a path may be.
///
/// # Safety
/// `path` is a zero terminated string.
pub unsafe fn path_bytes<'a>(path: *const c_char) -> Result<&'a [u8], c_int> {
    if path.is_null() {
        return Err(libc::EFAULT);
    }
    // SAFETY: as the caller's.
    let bytes = unsafe { CStr::from_ptr(path) }.to_bytes();
    if bytes.is_empty() {
        Err(libc::ENOENT)
    } else if bytes.len() >= PATH_MAX {
        Err(libc::ENAMETOOLONG)
    } else {
        Ok(bytes)
    }
}

impl Files {
    /// `list` holds the three standard streams' devices in its first slots, `standard` their
    /// handles.
    pub const fn new(list: *mut List, standard: [*mut Handle; STD_STREAMS]) -> Self {
        const fn open(handle: *mut Handle) -> Open {
            Open {
                handle,
                generation: 0,
                owned: false,
            }
        }
        let [a, b, c] = standard;
        Files {
            state: Lock::new(State {
                list,
                default: 0,
                generations: [0; STD_MAX],
                table: Table::with_standard([open(a), open(b), open(c)]),
                cwd: PathBuf::new(),
            }),
        }
    }

    fn with<R>(&self, f: impl FnOnce(&mut State, &mut List) -> R) -> R {
        self.state.with(|state| {
            // SAFETY: the list lives as long as this layer, and it is read and written under
            // the lock (`consoleInit`'s own writes aside, as before).
            let list = unsafe { &mut *state.list };
            f(state, list)
        })
    }

    /// The device a path names.
    pub fn device_for(&self, path: &[u8]) -> Result<Device, c_int> {
        self.with(|state, list| {
            // SAFETY: the slots hold live devices.
            let index = unsafe { device::find(list, state.default, path) }?;
            Ok(Device {
                ops: list[index],
                index,
            })
        })
    }

    /// The device in a slot.
    pub fn device_at(&self, index: usize) -> Result<Device, c_int> {
        let ops = self
            .with(|_, list| list.get(index).copied())
            .ok_or(libc::ENODEV)?;
        // SAFETY: the slot holds a live device or nothing.
        match unsafe { ops.as_ref() } {
            Some(_) => Ok(Device { ops, index }),
            None => Err(libc::ENODEV),
        }
    }

    /// # Safety
    /// `dev` is null or points to a device that lives as long as it is in the table.
    pub unsafe fn add_device(&self, dev: *const Devoptab) -> Option<usize> {
        self.with(|state, list| {
            // SAFETY: the caller's device and the slots are live.
            let at = unsafe { device::add(list, dev) }?;
            state.generations[at] += 1;
            Some(at)
        })
    }

    pub fn remove_device(&self, name: &[u8], empty: *const Devoptab) -> Result<(), c_int> {
        self.with(|state, list| {
            // SAFETY: the slots hold live devices.
            let at = unsafe { device::find(list, state.default, name) }?;
            if at < STD_STREAMS || crate::path::split_device(name).0.is_none() {
                return Err(libc::ENODEV);
            }
            list[at] = empty;
            state.generations[at] += 1;
            if state.default == at {
                state.default = 0;
            }
            Ok(())
        })
    }

    pub fn set_default_device(&self, at: usize) {
        self.with(|state, list| {
            // SAFETY: the slots hold live devices.
            if at < STD_MAX && !unsafe { device::is_free(list[at]) } {
                state.default = at;
            }
        });
    }

    /// The number of times the slot's device changed, for what outlives a call.
    pub fn generation(&self, at: usize) -> u32 {
        self.with(|state, _| state.generations[at])
    }

    /// A descriptor with a zeroed `fileStruct` of the device's size.
    pub fn alloc_handle(&self, device: usize) -> Result<c_int, c_int> {
        if device >= STD_MAX {
            return Err(libc::ENODEV);
        }
        let ops = self.with(|_, list| list[device]);
        // SAFETY: the slot holds a live device or nothing.
        let size = unsafe { ops.as_ref() }.ok_or(libc::ENODEV)?.struct_size;
        let size = FILE_STRUCT_AT.checked_add(size).ok_or(libc::ENOMEM)?;
        // SAFETY: a zeroed block of `size` bytes, at least the handle's own.
        let block = unsafe { libc::calloc(1, size) }.cast::<u8>();
        if block.is_null() {
            return Err(libc::ENOMEM);
        }
        let handle = block.cast::<Handle>();
        // SAFETY: the block holds the handle and, after it, `struct_size` bytes.
        unsafe {
            handle.write(Handle {
                device: device as u32,
                refcount: 1,
                file_struct: block.add(FILE_STRUCT_AT).cast(),
            });
        }
        let fd = self.with(|state, _| {
            let generation = state.generations[device];
            state.table.insert(Open {
                handle,
                generation,
                owned: true,
            })
        });
        if fd.is_err() {
            // SAFETY: the block was never published.
            unsafe { libc::free(block.cast()) };
        }
        fd
    }

    pub fn handle(&self, fd: c_int) -> Result<*mut Handle, c_int> {
        self.with(|state, _| state.table.get(fd).map(|open| open.handle))
    }

    /// Frees a descriptor whose device was never opened on it.
    pub fn release_handle(&self, fd: c_int) {
        if let Ok(Some(gone)) = self.with(|state, _| state.table.close(fd)) {
            free(gone);
        }
    }

    /// The device of an open file as it is now, if it is still the one the file was opened on.
    fn live(&self, open: Open) -> Result<Device, c_int> {
        // SAFETY: a published handle is live until the file is finished.
        let index = unsafe { (*open.handle).device } as usize;
        self.with(|state, list| {
            if index >= STD_MAX || state.generations[index] != open.generation {
                return Err(libc::ENODEV);
            }
            // SAFETY: the slot holds a live device or nothing.
            match unsafe { list[index].as_ref() } {
                Some(_) => Ok(Device {
                    ops: list[index],
                    index,
                }),
                None => Err(libc::ENODEV),
            }
        })
    }

    /// Closes a file nothing names or uses any more.
    ///
    /// # Safety
    /// `r` is the calling thread's state.
    unsafe fn finish(&self, r: *mut Reent, open: Open) -> Result<(), c_int> {
        let result = match self.live(open) {
            Ok(device) => match device.ops().close_r {
                // SAFETY: the handle and `r` are live.
                Some(close) => unsafe {
                    let file = (*open.handle).file_struct;
                    call(r, device, || close(r, file)).map(|_| ())
                },
                None => Ok(()),
            },
            // The device took its files with it.
            Err(_) => Ok(()),
        };
        free(open);
        result
    }

    /// Runs `run` on the device and `fileStruct` of a descriptor; the file outlives the call
    /// even when another thread closes it.
    ///
    /// # Safety
    /// `r` is the calling thread's state.
    pub unsafe fn on_file<T>(
        &self,
        r: *mut Reent,
        fd: c_int,
        run: impl FnOnce(Device, *mut core::ffi::c_void) -> Result<T, c_int>,
    ) -> Result<T, c_int> {
        let borrowed = self.with(|state, _| state.table.borrow(fd))?;
        let open = borrowed.payload;
        let out = self.live(open).and_then(|device| {
            // SAFETY: the borrow keeps the handle alive.
            run(device, unsafe { (*open.handle).file_struct })
        });
        if let Some(gone) = self.with(|state, _| state.table.release(borrowed.id)) {
            // SAFETY: as the caller's.
            let _ = unsafe { self.finish(r, gone) };
        }
        out
    }

    /// # Safety
    /// `r` is the calling thread's state and `path` a zero terminated string.
    pub unsafe fn open(
        &self,
        r: *mut Reent,
        path: *const c_char,
        flags: c_int,
        mode: c_int,
    ) -> Result<c_int, c_int> {
        // SAFETY: as the caller's.
        let bytes = unsafe { path_bytes(path) }?;
        let device = self.device_for(bytes)?;
        let open_r = device.ops().open_r.ok_or(libc::ENOSYS)?;
        let fd = self.alloc_handle(device.index)?;
        let handle = self.handle(fd)?;
        // SAFETY: the handle is new and `r` the caller's.
        let out = unsafe {
            let file = (*handle).file_struct;
            call(r, device, || open_r(r, file, path, flags, mode))
        };
        match out {
            Ok(_) => Ok(fd),
            Err(errno) => {
                self.release_handle(fd);
                Err(errno)
            }
        }
    }

    /// # Safety
    /// `r` is the calling thread's state.
    pub unsafe fn close(&self, r: *mut Reent, fd: c_int) -> Result<(), c_int> {
        match self.with(|state, _| state.table.close(fd))? {
            // SAFETY: as the caller's.
            Some(open) => unsafe { self.finish(r, open) },
            None => Ok(()),
        }
    }

    pub fn dup(&self, fd: c_int) -> Result<c_int, c_int> {
        self.with(|state, _| state.table.dup(fd))
    }

    /// # Safety
    /// `r` is the calling thread's state.
    pub unsafe fn dup2(&self, r: *mut Reent, old: c_int, new: c_int) -> Result<c_int, c_int> {
        if let Some(gone) = self.with(|state, _| state.table.dup2(old, new))? {
            // POSIX has `dup2` drop an error from the close it implies.
            // SAFETY: as the caller's.
            let _ = unsafe { self.finish(r, gone) };
        }
        Ok(new)
    }

    /// # Safety
    /// `r` is the calling thread's state and `data` holds `len` bytes.
    pub unsafe fn write(
        &self,
        r: *mut Reent,
        fd: c_int,
        data: *const c_char,
        len: usize,
    ) -> Result<isize, c_int> {
        // SAFETY: as the caller's.
        unsafe {
            self.on_file(r, fd, |device, file| {
                let write = device.ops().write_r.ok_or(libc::EBADF)?;
                call(r, device, || write(r, file, data, len))
            })
        }
    }

    /// # Safety
    /// `r` is the calling thread's state and `data` has room for `len` bytes.
    pub unsafe fn read(
        &self,
        r: *mut Reent,
        fd: c_int,
        data: *mut c_char,
        len: usize,
    ) -> Result<isize, c_int> {
        // SAFETY: as the caller's.
        unsafe {
            self.on_file(r, fd, |device, file| {
                let read = device.ops().read_r.ok_or(libc::EBADF)?;
                call(r, device, || read(r, file, data, len))
            })
        }
    }

    /// # Safety
    /// `r` is the calling thread's state.
    pub unsafe fn seek(
        &self,
        r: *mut Reent,
        fd: c_int,
        offset: i64,
        whence: c_int,
    ) -> Result<i64, c_int> {
        // SAFETY: as the caller's.
        unsafe {
            self.on_file(r, fd, |device, file| {
                let seek = device.ops().seek_r.ok_or(libc::ESPIPE)?;
                call(r, device, || seek(r, file, offset, whence))
            })
        }
    }

    /// # Safety
    /// `r` is the calling thread's state and `st` has room for a `stat`.
    pub unsafe fn fstat(&self, r: *mut Reent, fd: c_int, st: *mut libc::stat) -> Result<(), c_int> {
        // SAFETY: as the caller's.
        unsafe {
            self.on_file(r, fd, |device, file| {
                let fstat = device.ops().fstat_r.ok_or(libc::ENOSYS)?;
                call(r, device, || fstat(r, file, st)).map(|_| ())
            })
        }
    }

    /// `stat`, or `lstat` with `link`.
    ///
    /// # Safety
    /// `r` is the calling thread's state, `path` a zero terminated string and `st` has room for
    /// a `stat`.
    pub unsafe fn stat(
        &self,
        r: *mut Reent,
        path: *const c_char,
        st: *mut libc::stat,
        link: bool,
    ) -> Result<(), c_int> {
        // SAFETY: as the caller's.
        unsafe {
            let device = self.device_for(path_bytes(path)?)?;
            let ops = device.ops();
            let run = if link {
                ops.lstat_r.or(ops.stat_r)
            } else {
                ops.stat_r
            };
            let run = run.ok_or(libc::ENOSYS)?;
            call(r, device, || run(r, path, st)).map(|_| ())
        }
    }

    /// An operation on one path: `unlink` or `rmdir`, picked from the device.
    ///
    /// # Safety
    /// `r` is the calling thread's state and `path` a zero terminated string.
    pub unsafe fn on_path(
        &self,
        r: *mut Reent,
        path: *const c_char,
        pick: fn(&Devoptab) -> Option<PathFn>,
    ) -> Result<(), c_int> {
        // SAFETY: as the caller's.
        unsafe {
            let device = self.device_for(path_bytes(path)?)?;
            let run = pick(device.ops()).ok_or(libc::ENOSYS)?;
            call(r, device, || run(r, path)).map(|_| ())
        }
    }

    /// # Safety
    /// `r` is the calling thread's state and `path` a zero terminated string.
    pub unsafe fn mkdir(
        &self,
        r: *mut Reent,
        path: *const c_char,
        mode: c_int,
    ) -> Result<(), c_int> {
        // SAFETY: as the caller's.
        unsafe {
            let device = self.device_for(path_bytes(path)?)?;
            let mkdir = device.ops().mkdir_r.ok_or(libc::ENOSYS)?;
            call(r, device, || mkdir(r, path, mode)).map(|_| ())
        }
    }

    /// # Safety
    /// `r` is the calling thread's state and both paths zero terminated strings.
    pub unsafe fn rename(
        &self,
        r: *mut Reent,
        old: *const c_char,
        new: *const c_char,
    ) -> Result<(), c_int> {
        // SAFETY: as the caller's.
        unsafe {
            let from = self.device_for(path_bytes(old)?)?;
            let to = self.device_for(path_bytes(new)?)?;
            if from.index != to.index {
                return Err(libc::EXDEV);
            }
            let rename = from.ops().rename_r.ok_or(libc::ENOSYS)?;
            call(r, from, || rename(r, old, new)).map(|_| ())
        }
    }

    /// The working directory, `device:/folder`.
    pub fn cwd(&self) -> PathBuf {
        self.with(|state, list| {
            // SAFETY: the default slot holds a live device.
            let ops = unsafe { list[state.default].as_ref() };
            let name = ops
                // SAFETY: the slot holds a live device.
                .filter(|_| !unsafe { device::is_free(list[state.default]) })
                // SAFETY: a device's name is a zero terminated string.
                .map(|ops| unsafe { CStr::from_ptr(ops.name) }.to_bytes());
            if path::split_device(state.cwd.as_bytes()).0 == name && !state.cwd.is_empty() {
                return state.cwd;
            }
            let mut root = [0u8; PATH_MAX];
            let name = name.unwrap_or_default();
            let len = name.len().min(PATH_MAX - 3);
            root[..len].copy_from_slice(&name[..len]);
            let end = if len > 0 {
                root[len] = b':';
                root[len + 1] = b'/';
                len + 2
            } else {
                root[0] = b'/';
                1
            };
            path::resolve(&root[..end], b".").unwrap_or_default()
        })
    }

    /// `path` as an absolute one from the working directory.
    pub fn absolute(&self, path: &[u8]) -> Result<PathBuf, c_int> {
        path::resolve(self.cwd().as_bytes(), path)
    }

    /// Changes the working directory, and the default device with it.
    ///
    /// # Safety
    /// `r` is the calling thread's state and `path` a zero terminated string.
    pub unsafe fn chdir(&self, r: *mut Reent, path: *const c_char) -> Result<(), c_int> {
        // SAFETY: as the caller's.
        let full = self.absolute(unsafe { path_bytes(path) }?)?;
        let device = self.device_for(full.as_bytes())?;
        let chdir = device.ops().chdir_r.ok_or(libc::ENOSYS)?;
        // SAFETY: `full` is zero terminated.
        unsafe {
            call(r, device, || chdir(r, full.with_nul().as_ptr().cast()))?;
        }
        self.with(|state, _| {
            state.default = device.index;
            state.cwd = full;
        });
        Ok(())
    }

    /// The absolute form of `path`, which must exist. No device here has links.
    ///
    /// # Safety
    /// `r` is the calling thread's state and `path` a zero terminated string.
    pub unsafe fn realpath(&self, r: *mut Reent, path: *const c_char) -> Result<PathBuf, c_int> {
        // SAFETY: as the caller's.
        let full = self.absolute(unsafe { path_bytes(path) }?)?;
        let mut st = core::mem::MaybeUninit::<libc::stat>::zeroed();
        // SAFETY: `full` is zero terminated and `st` has room.
        unsafe { self.stat(r, full.with_nul().as_ptr().cast(), st.as_mut_ptr(), false) }?;
        Ok(full)
    }
}

fn free(open: Open) {
    if open.owned {
        // SAFETY: an owned handle is the start of its `calloc` block.
        unsafe { libc::free(open.handle.cast()) };
    }
}

#[cfg(test)]
mod tests;

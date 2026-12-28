//! The C face on the console: the names newlib, `libctru` and `std` link against. Each sets
//! `errno` from the plain Rust layer's result; time, locks, the thread's state and exit go to
//! `libctru`'s own `__syscall_*`.

use core::ffi::{c_char, c_int, c_void};
use core::sync::atomic::AtomicUsize;

use crate::abi::{Devoptab, Handle, PATH_MAX, Reent, STD_MAX, STD_STREAMS};
use crate::device::{List, NULL_NAME};
use crate::dir::Dir;
use crate::files::Files;
use crate::path;

unsafe extern "C" {
    fn __syscall_getreent() -> *mut Reent;
    fn __syscall_exit(code: c_int) -> !;
    fn __syscall_clock_gettime(clock: libc::clockid_t, time: *mut libc::timespec) -> c_int;
    fn __syscall_gettod_r(r: *mut Reent, time: *mut libc::timeval, zone: *mut c_void) -> c_int;
    fn __syscall_nanosleep(request: *const libc::timespec, remaining: *mut libc::timespec)
    -> c_int;
    fn __syscall_lock_acquire_recursive(lock: *mut c_void);
    fn __syscall_lock_release_recursive(lock: *mut c_void);
}

struct Shared<T>(T);
// SAFETY: the device is only read.
unsafe impl<T> Sync for Shared<T> {}

/// Writes to a standard stream before anything listens are thrown away.
unsafe extern "C" fn discard(_: *mut Reent, _: *mut c_void, _: *const c_char, len: usize) -> isize {
    len as isize
}

static NOTHING: Shared<Devoptab> = Shared({
    let mut device = Devoptab::empty(NULL_NAME.as_ptr());
    device.write_r = Some(discard);
    device
});

fn nothing() -> *const Devoptab {
    &NOTHING.0
}

/// The device table. `libctru`'s console writes its two output slots.
#[unsafe(no_mangle)]
pub static mut devoptab_list: List = [&NOTHING.0; STD_MAX];

static mut STANDARD: [Handle; STD_STREAMS] = [
    Handle {
        device: 0,
        refcount: 1,
        file_struct: core::ptr::null_mut(),
    },
    Handle {
        device: 1,
        refcount: 1,
        file_struct: core::ptr::null_mut(),
    },
    Handle {
        device: 2,
        refcount: 1,
        file_struct: core::ptr::null_mut(),
    },
];

static FILES: Files = {
    let standard = (&raw mut STANDARD).cast::<Handle>();
    // SAFETY: the three elements of `STANDARD`.
    Files::new(&raw mut devoptab_list, unsafe {
        [standard, standard.add(1), standard.add(2)]
    })
};

/// The calling thread's C library state.
fn reent() -> *mut Reent {
    // SAFETY: `libctru` sets it up before a thread runs.
    unsafe { __syscall_getreent() }
}

/// Writes `errno` into `r` and answers `-1`.
fn fail(r: *mut Reent, errno: c_int) -> c_int {
    // SAFETY: `r` is a live thread state.
    unsafe { (*r).set_errno(errno) };
    -1
}

fn status(r: *mut Reent, result: Result<(), c_int>) -> c_int {
    match result {
        Ok(()) => 0,
        Err(errno) => fail(r, errno),
    }
}

fn count(r: *mut Reent, result: Result<isize, c_int>) -> isize {
    result.unwrap_or_else(|errno| fail(r, errno) as isize)
}

fn number(r: *mut Reent, result: Result<c_int, c_int>) -> c_int {
    result.unwrap_or_else(|errno| fail(r, errno))
}

#[unsafe(no_mangle)]
pub extern "C" fn __getreent() -> *mut Reent {
    reent()
}

#[unsafe(no_mangle)]
pub extern "C" fn _exit(code: c_int) -> ! {
    // SAFETY: ends the program.
    unsafe { __syscall_exit(code) }
}

#[unsafe(no_mangle)]
pub extern "C" fn _getpid_r(_: *mut Reent) -> c_int {
    1
}

/// No signals reach a process here; `abort` then leaves through `_exit`.
#[unsafe(no_mangle)]
pub extern "C" fn _kill_r(r: *mut Reent, _: c_int, _: c_int) -> c_int {
    fail(r, libc::ENOSYS)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __libc_lock_acquire_recursive(lock: *mut c_void) {
    // SAFETY: the caller's lock.
    unsafe { __syscall_lock_acquire_recursive(lock) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __libc_lock_release_recursive(lock: *mut c_void) {
    // SAFETY: the caller's lock, held by this thread.
    unsafe { __syscall_lock_release_recursive(lock) }
}

#[unsafe(no_mangle)]
pub static mut fake_heap_start: *mut c_char = core::ptr::null_mut();
#[unsafe(no_mangle)]
pub static mut fake_heap_end: *mut c_char = core::ptr::null_mut();

/// The break, zero until `malloc` first asks: `libctru` moves `fake_heap_start` while it starts.
static BREAK: AtomicUsize = AtomicUsize::new(0);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _sbrk_r(r: *mut Reent, increment: isize) -> *mut c_void {
    // SAFETY: set once at startup, before `malloc` runs.
    let (start, end) = unsafe { (fake_heap_start as usize, fake_heap_end as usize) };
    match crate::heap::sbrk(&BREAK, start, end, increment) {
        Some(old) => old as *mut c_void,
        None => {
            fail(r, libc::ENOMEM);
            usize::MAX as *mut c_void
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn clock_gettime(clock: libc::clockid_t, time: *mut libc::timespec) -> c_int {
    // SAFETY: the caller's buffer.
    unsafe { __syscall_clock_gettime(clock, time) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _gettimeofday_r(
    r: *mut Reent,
    time: *mut libc::timeval,
    zone: *mut c_void,
) -> c_int {
    // SAFETY: the caller's buffers.
    unsafe { __syscall_gettod_r(r, time, zone) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nanosleep(
    request: *const libc::timespec,
    remaining: *mut libc::timespec,
) -> c_int {
    // SAFETY: the caller's request.
    let valid = unsafe { request.as_ref() }
        .is_some_and(|t| t.tv_sec >= 0 && (0..1_000_000_000).contains(&t.tv_nsec));
    if !valid {
        return fail(reent(), libc::EINVAL);
    }
    // SAFETY: checked above.
    unsafe { __syscall_nanosleep(request, remaining) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn AddDevice(dev: *const Devoptab) -> c_int {
    // SAFETY: the caller's device.
    unsafe { FILES.add_device(dev) }.map_or(-1, |at| at as c_int)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn FindDevice(name: *const c_char) -> c_int {
    // SAFETY: the caller's string.
    unsafe { crate::files::path_bytes(name) }
        .and_then(|name| FILES.device_for(name))
        .map_or(-1, |d| d.index as c_int)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn RemoveDevice(name: *const c_char) -> c_int {
    // SAFETY: the caller's string.
    unsafe { crate::files::path_bytes(name) }
        .and_then(|name| FILES.remove_device(name, nothing()))
        .map_or(-1, |()| 0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GetDeviceOpTab(name: *const c_char) -> *const Devoptab {
    let name = if name.is_null() {
        &[][..]
    } else {
        // SAFETY: the caller's string.
        unsafe { core::ffi::CStr::from_ptr(name) }.to_bytes()
    };
    FILES.device_for(name).map_or(core::ptr::null(), |d| d.ops)
}

#[unsafe(no_mangle)]
pub extern "C" fn setDefaultDevice(device: c_int) {
    if let Ok(at) = usize::try_from(device) {
        FILES.set_default_device(at);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __alloc_handle(device: c_int) -> c_int {
    let device = usize::try_from(device).unwrap_or(usize::MAX);
    number(reent(), FILES.alloc_handle(device))
}

#[unsafe(no_mangle)]
pub extern "C" fn __get_handle(fd: c_int) -> *mut Handle {
    FILES.handle(fd).unwrap_or_else(|errno| {
        fail(reent(), errno);
        core::ptr::null_mut()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn __release_handle(fd: c_int) {
    FILES.release_handle(fd);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _open_r(
    r: *mut Reent,
    path: *const c_char,
    flags: c_int,
    mode: c_int,
) -> c_int {
    // SAFETY: the caller's state and string.
    number(r, unsafe { FILES.open(r, path, flags, mode) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _close_r(r: *mut Reent, fd: c_int) -> c_int {
    // SAFETY: the caller's state.
    status(r, unsafe { FILES.close(r, fd) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _write_r(
    r: *mut Reent,
    fd: c_int,
    data: *const c_void,
    len: usize,
) -> isize {
    // SAFETY: the caller's state and buffer.
    count(r, unsafe { FILES.write(r, fd, data.cast(), len) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _read_r(r: *mut Reent, fd: c_int, data: *mut c_void, len: usize) -> isize {
    // SAFETY: the caller's state and buffer.
    count(r, unsafe { FILES.read(r, fd, data.cast(), len) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _lseek_r(r: *mut Reent, fd: c_int, offset: i64, whence: c_int) -> i64 {
    // SAFETY: the caller's state.
    unsafe { FILES.seek(r, fd, offset, whence) }.unwrap_or_else(|errno| i64::from(fail(r, errno)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _fstat_r(r: *mut Reent, fd: c_int, st: *mut libc::stat) -> c_int {
    // SAFETY: the caller's state and buffer.
    status(r, unsafe { FILES.fstat(r, fd, st) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _stat_r(r: *mut Reent, path: *const c_char, st: *mut libc::stat) -> c_int {
    // SAFETY: the caller's state, string and buffer.
    status(r, unsafe { FILES.stat(r, path, st, false) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lstat(path: *const c_char, st: *mut libc::stat) -> c_int {
    let r = reent();
    // SAFETY: the caller's string and buffer.
    status(r, unsafe { FILES.stat(r, path, st, true) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _unlink_r(r: *mut Reent, path: *const c_char) -> c_int {
    // SAFETY: the caller's state and string.
    status(r, unsafe { FILES.on_path(r, path, |d| d.unlink_r) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rmdir(path: *const c_char) -> c_int {
    let r = reent();
    // SAFETY: the caller's string.
    status(r, unsafe { FILES.on_path(r, path, |d| d.rmdir_r) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mkdir(path: *const c_char, mode: libc::mode_t) -> c_int {
    let r = reent();
    // SAFETY: the caller's string.
    status(r, unsafe { FILES.mkdir(r, path, mode as c_int) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _rename_r(r: *mut Reent, old: *const c_char, new: *const c_char) -> c_int {
    // SAFETY: the caller's state and strings.
    status(r, unsafe { FILES.rename(r, old, new) })
}

#[unsafe(no_mangle)]
pub extern "C" fn dup(fd: c_int) -> c_int {
    number(reent(), FILES.dup(fd))
}

#[unsafe(no_mangle)]
pub extern "C" fn dup2(old: c_int, new: c_int) -> c_int {
    let r = reent();
    // SAFETY: this thread's own state.
    number(r, unsafe { FILES.dup2(r, old, new) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn opendir(path: *const c_char) -> *mut Dir {
    let r = reent();
    // SAFETY: the caller's string.
    unsafe { FILES.open_dir(r, path) }.unwrap_or_else(|errno| {
        fail(r, errno);
        core::ptr::null_mut()
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn readdir(dir: *mut Dir) -> *mut libc::dirent {
    let r = reent();
    if dir.is_null() {
        fail(r, libc::EBADF);
        return core::ptr::null_mut();
    }
    // SAFETY: an open stream of ours.
    unsafe { FILES.read_dir(r, dir) }.unwrap_or_else(|errno| {
        fail(r, errno);
        core::ptr::null_mut()
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn closedir(dir: *mut Dir) -> c_int {
    let r = reent();
    // SAFETY: an open stream of ours.
    status(r, unsafe { FILES.close_dir(r, dir) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn chdir(path: *const c_char) -> c_int {
    let r = reent();
    // SAFETY: the caller's string.
    status(r, unsafe { FILES.chdir(r, path) })
}

/// Copies `path` and its zero into `buf`, or into a block the caller frees when `buf` is null.
///
/// # Safety
/// `buf` is null or holds `size` bytes.
unsafe fn give(path: &path::PathBuf, buf: *mut c_char, size: usize) -> Result<*mut c_char, c_int> {
    let text = path.with_nul();
    let buf = if buf.is_null() {
        // SAFETY: a block of the length copied into it.
        unsafe { libc::malloc(text.len().max(size)) }.cast::<c_char>()
    } else if text.len() > size {
        return Err(libc::ERANGE);
    } else {
        buf
    };
    if buf.is_null() {
        return Err(libc::ENOMEM);
    }
    // SAFETY: `buf` holds at least `text.len()` bytes.
    unsafe { core::ptr::copy_nonoverlapping(text.as_ptr().cast(), buf, text.len()) };
    Ok(buf)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn getcwd(buf: *mut c_char, size: usize) -> *mut c_char {
    let r = reent();
    let result = if !buf.is_null() && size == 0 {
        Err(libc::EINVAL)
    } else {
        // SAFETY: the caller's buffer.
        unsafe { give(&FILES.cwd(), buf, size) }
    };
    result.unwrap_or_else(|errno| {
        fail(r, errno);
        core::ptr::null_mut()
    })
}

/// `resolved` holds `PATH_MAX` bytes, or is null for a block the caller frees.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn realpath(path: *const c_char, resolved: *mut c_char) -> *mut c_char {
    let r = reent();
    // SAFETY: the caller's string and buffer.
    let result = unsafe {
        FILES.realpath(r, path).and_then(|full| {
            give(
                &full,
                resolved,
                if resolved.is_null() { 0 } else { PATH_MAX },
            )
        })
    };
    result.unwrap_or_else(|errno| {
        fail(r, errno);
        core::ptr::null_mut()
    })
}

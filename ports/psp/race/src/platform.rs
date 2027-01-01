//! What the extended `std` asks of the program (`../../real-std.py`): reading files beside
//! `EBOOT.PBP` and a clock.

use core::ffi::c_void;

use psp::sys::{self, IoOpenFlags, IoWhence, SceIoDirent, SceIoStat, SceUid};

/// Waits for a thread the caller created and gives its stack back. The thread returns and
/// leaves its deletion to this: the number of one that deletes itself is free again, and a
/// wait for it would then be a wait for whichever thread got the number next.
pub(crate) fn join(thread: SceUid) {
    // SAFETY: the caller's own thread, which exists until it is deleted here.
    unsafe {
        sys::sceKernelWaitThreadEnd(thread, core::ptr::null_mut());
        sys::sceKernelDeleteThread(thread);
    }
}

/// [`join`] with an end to the wait: whether the thread ended within `micros` and was deleted.
pub(crate) fn join_within(thread: SceUid, micros: u32) -> bool {
    let mut left = micros;
    // SAFETY: as `join`; a thread that has not ended is left to run.
    unsafe {
        if sys::sceKernelWaitThreadEnd(thread, &mut left) < 0 {
            return false;
        }
        sys::sceKernelDeleteThread(thread);
    }
    true
}

#[unsafe(no_mangle)]
extern "C" fn oag_time_micros() -> u64 {
    // SAFETY: reads the system timer.
    unsafe { sys::sceKernelGetSystemTimeWide() as u64 }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_open(path: *const u8) -> i32 {
    // SAFETY: the caller's terminated path; read only.
    unsafe { sys::sceIoOpen(path, IoOpenFlags::RD_ONLY, 0).0 }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_read(file: i32, into: *mut u8, length: usize) -> i32 {
    // SAFETY: the caller's buffer of `length` bytes.
    unsafe { sys::sceIoRead(SceUid(file), into.cast::<c_void>(), length as u32) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_seek(file: i32, offset: i64, whence: i32) -> i64 {
    let whence = match whence {
        0 => IoWhence::Set,
        1 => IoWhence::Cur,
        _ => IoWhence::End,
    };
    // SAFETY: plain values.
    unsafe { sys::sceIoLseek(SceUid(file), offset, whence) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_close(file: i32) {
    // SAFETY: a file this program opened.
    unsafe { sys::sceIoClose(SceUid(file)) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_stat(path: *const u8, size: *mut u64, directory: *mut bool) -> i32 {
    // SAFETY: a terminated path, a zeroed record to fill and the caller's two places.
    unsafe {
        let mut stat: SceIoStat = core::mem::zeroed();
        let code = sys::sceIoGetstat(path, &mut stat);
        if code >= 0 {
            *size = stat.st_size as u64;
            *directory = stat.st_attr.contains(sys::IoStatAttr::IFDIR);
        }
        code
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_opendir(path: *const u8) -> i32 {
    // SAFETY: a terminated path.
    unsafe { sys::sceIoDopen(path).0 }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_readdir(
    dir: i32,
    name: *mut u8,
    size: *mut u64,
    directory: *mut bool,
) -> i32 {
    // SAFETY: a zeroed record as the call asks; `name` has room for 256 bytes.
    unsafe {
        let mut entry: SceIoDirent = core::mem::zeroed();
        let code = sys::sceIoDread(SceUid(dir), &mut entry);
        if code > 0 {
            core::ptr::copy_nonoverlapping(entry.d_name.as_ptr().cast(), name, 255);
            *size = entry.d_stat.st_size as u64;
            *directory = entry.d_stat.st_attr.contains(sys::IoStatAttr::IFDIR);
        }
        code
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn oag_fs_closedir(dir: i32) {
    // SAFETY: a folder this program opened.
    unsafe { sys::sceIoDclose(SceUid(dir)) };
}

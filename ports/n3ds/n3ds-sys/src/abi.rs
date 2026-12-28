//! The C structures a device driver and this layer share (`sys/iosupport.h`).

use core::ffi::{c_char, c_int, c_void};

/// Devices the table holds, the three standard streams among them.
pub const STD_MAX: usize = 35;
/// The standard streams' slots and descriptors.
pub const STD_STREAMS: usize = 3;
/// The longest path, its terminating zero included.
pub const PATH_MAX: usize = 1024;

/// The calling thread's C library state, as far as a device reads it: `errno` comes first, and
/// `deviceData` lies where the toolchain's header puts it.
#[cfg(target_os = "horizon")]
#[repr(C)]
pub struct Reent {
    errno: c_int,
}

/// The stand-in for the PC, where no toolchain header applies.
#[cfg(not(target_os = "horizon"))]
#[repr(C)]
pub struct Reent {
    errno: c_int,
    device_data: *mut c_void,
}

#[cfg(target_os = "horizon")]
unsafe extern "C" {
    static n3ds_sys_reent_device_data: usize;
}

impl Reent {
    #[cfg(not(target_os = "horizon"))]
    pub fn blank() -> Self {
        Reent {
            errno: 0,
            device_data: core::ptr::null_mut(),
        }
    }

    pub fn errno(&self) -> c_int {
        self.errno
    }

    pub fn set_errno(&mut self, errno: c_int) {
        self.errno = errno;
    }

    #[cfg(not(target_os = "horizon"))]
    pub fn device_data(&self) -> *mut c_void {
        self.device_data
    }

    /// # Safety
    /// `this` points to a whole `struct _reent`.
    pub unsafe fn set_device_data(this: *mut Reent, data: *mut c_void) {
        #[cfg(target_os = "horizon")]
        // SAFETY: the offset is the header's, and the caller passes a whole `struct _reent`.
        unsafe {
            this.cast::<u8>()
                .add(n3ds_sys_reent_device_data)
                .cast::<*mut c_void>()
                .write(data);
        }
        #[cfg(not(target_os = "horizon"))]
        // SAFETY: the caller passes a live `Reent`.
        unsafe {
            (*this).device_data = data;
        }
    }
}

/// `__handle`: what an open descriptor is, as `soc` and `gdbhio` read and write it.
#[repr(C)]
pub struct Handle {
    pub device: u32,
    pub refcount: u32,
    pub file_struct: *mut c_void,
}

/// `DIR_ITER`.
#[repr(C)]
pub struct DirIter {
    pub device: c_int,
    pub dir_struct: *mut c_void,
}

pub type OpenFn =
    unsafe extern "C" fn(*mut Reent, *mut c_void, *const c_char, c_int, c_int) -> c_int;
pub type CloseFn = unsafe extern "C" fn(*mut Reent, *mut c_void) -> c_int;
pub type WriteFn = unsafe extern "C" fn(*mut Reent, *mut c_void, *const c_char, usize) -> isize;
pub type ReadFn = unsafe extern "C" fn(*mut Reent, *mut c_void, *mut c_char, usize) -> isize;
pub type SeekFn = unsafe extern "C" fn(*mut Reent, *mut c_void, i64, c_int) -> i64;
pub type FstatFn = unsafe extern "C" fn(*mut Reent, *mut c_void, *mut libc::stat) -> c_int;
pub type StatFn = unsafe extern "C" fn(*mut Reent, *const c_char, *mut libc::stat) -> c_int;
pub type PathFn = unsafe extern "C" fn(*mut Reent, *const c_char) -> c_int;
pub type RenameFn = unsafe extern "C" fn(*mut Reent, *const c_char, *const c_char) -> c_int;
pub type MkdirFn = unsafe extern "C" fn(*mut Reent, *const c_char, c_int) -> c_int;
pub type DirOpenFn = unsafe extern "C" fn(*mut Reent, *mut DirIter, *const c_char) -> *mut DirIter;
pub type DirNextFn =
    unsafe extern "C" fn(*mut Reent, *mut DirIter, *mut c_char, *mut libc::stat) -> c_int;
pub type DirCloseFn = unsafe extern "C" fn(*mut Reent, *mut DirIter) -> c_int;

/// `devoptab_t`. The entries nothing here calls are kept as bare pointers for the layout.
#[repr(C)]
pub struct Devoptab {
    pub name: *const c_char,
    pub struct_size: usize,
    pub open_r: Option<OpenFn>,
    pub close_r: Option<CloseFn>,
    pub write_r: Option<WriteFn>,
    pub read_r: Option<ReadFn>,
    pub seek_r: Option<SeekFn>,
    pub fstat_r: Option<FstatFn>,
    pub stat_r: Option<StatFn>,
    pub link_r: *const c_void,
    pub unlink_r: Option<PathFn>,
    pub chdir_r: Option<PathFn>,
    pub rename_r: Option<RenameFn>,
    pub mkdir_r: Option<MkdirFn>,
    pub dir_state_size: usize,
    pub diropen_r: Option<DirOpenFn>,
    pub dirreset_r: *const c_void,
    pub dirnext_r: Option<DirNextFn>,
    pub dirclose_r: Option<DirCloseFn>,
    pub statvfs_r: *const c_void,
    pub ftruncate_r: *const c_void,
    pub fsync_r: *const c_void,
    pub device_data: *mut c_void,
    pub chmod_r: *const c_void,
    pub fchmod_r: *const c_void,
    pub rmdir_r: Option<PathFn>,
    pub lstat_r: Option<StatFn>,
    pub utimes_r: *const c_void,
    pub fpathconf_r: *const c_void,
    pub pathconf_r: *const c_void,
    pub symlink_r: *const c_void,
    pub readlink_r: *const c_void,
}

impl Devoptab {
    /// A device with no operations, to be filled in by name.
    pub const fn empty(name: *const c_char) -> Self {
        Devoptab {
            name,
            struct_size: 0,
            open_r: None,
            close_r: None,
            write_r: None,
            read_r: None,
            seek_r: None,
            fstat_r: None,
            stat_r: None,
            link_r: core::ptr::null(),
            unlink_r: None,
            chdir_r: None,
            rename_r: None,
            mkdir_r: None,
            dir_state_size: 0,
            diropen_r: None,
            dirreset_r: core::ptr::null(),
            dirnext_r: None,
            dirclose_r: None,
            statvfs_r: core::ptr::null(),
            ftruncate_r: core::ptr::null(),
            fsync_r: core::ptr::null(),
            device_data: core::ptr::null_mut(),
            chmod_r: core::ptr::null(),
            fchmod_r: core::ptr::null(),
            rmdir_r: None,
            lstat_r: None,
            utimes_r: core::ptr::null(),
            fpathconf_r: core::ptr::null(),
            pathconf_r: core::ptr::null(),
            symlink_r: core::ptr::null(),
            readlink_r: core::ptr::null(),
        }
    }
}

#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<Devoptab>() == 32 * 4);

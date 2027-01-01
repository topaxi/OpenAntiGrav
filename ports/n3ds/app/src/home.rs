//! The two calls `dirs` needs that newlib lacks, for a program that opens a disc.

/// `dirs` asks for a home directory when `HOME` is unset, and newlib has neither call.
/// No user and no home: every directory the engine would look in is then none.
#[unsafe(no_mangle)]
extern "C" fn getuid() -> libc::uid_t {
    0
}

/// See [`getuid`].
#[unsafe(no_mangle)]
unsafe extern "C" fn getpwuid_r(
    _uid: libc::uid_t,
    _record: *mut libc::passwd,
    _buffer: *mut libc::c_char,
    _length: libc::size_t,
    result: *mut *mut libc::passwd,
) -> libc::c_int {
    // SAFETY: the caller's out-pointer.
    unsafe { *result = core::ptr::null_mut() };
    libc::ENOENT
}

//! Linux and Android: the loader's own list, and `madvise`.

#![allow(unsafe_code)]

use super::{Answer, Module};
use std::ops::Range;

/// ELF's flags of a readable and of a writable segment, which `libc` does not have for Android.
const READABLE: u32 = 4;
const WRITABLE: u32 = 2;

/// The modules the loader has mapped. On Android the program is a library of the app's process.
pub(super) fn modules() -> Vec<Module> {
    unsafe extern "C" fn add(
        info: *mut libc::dl_phdr_info,
        _size: libc::size_t,
        list: *mut libc::c_void,
    ) -> libc::c_int {
        // SAFETY: the loader hands a valid entry for the length of this call, whose header table
        // has `dlpi_phnum` rows, and `list` is the vector `modules` passed below.
        let (base, headers, list) = unsafe {
            let info = &*info;
            if info.dlpi_phdr.is_null() {
                return 0;
            }
            let rows = usize::from(info.dlpi_phnum);
            let headers = std::slice::from_raw_parts(info.dlpi_phdr, rows);
            (
                info.dlpi_addr as usize,
                headers,
                &mut *list.cast::<Vec<Module>>(),
            )
        };
        list.push(module(base, headers));
        0
    }
    let mut list: Vec<Module> = Vec::new();
    // SAFETY: `add` has the signature the loader calls, never unwinds, and `list` outlives the
    // call, which is over before it returns.
    unsafe { libc::dl_iterate_phdr(Some(add), (&raw mut list).cast()) };
    list
}

fn module(base: usize, headers: &[libc::Elf64_Phdr]) -> Module {
    let page = page_bytes();
    let here = super::address_in_program();
    let mut program = false;
    let mut parts = Vec::new();
    for header in headers.iter().filter(|h| h.p_type == libc::PT_LOAD) {
        let start = base.wrapping_add(header.p_vaddr as usize);
        let end = start.wrapping_add(header.p_memsz as usize);
        program |= (start..end).contains(&here);
        if header.p_flags & (READABLE | WRITABLE) == READABLE {
            parts.push(start / page * page..end.next_multiple_of(page));
        }
    }
    Module { program, parts }
}

fn page_bytes() -> usize {
    // SAFETY: `sysconf` only answers a number.
    let bytes = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    usize::try_from(bytes).unwrap_or(4096).max(4096)
}

pub(super) fn ask(part: Range<usize>) -> std::io::Result<Answer> {
    match advise(&part, libc::MADV_POPULATE_READ) {
        Ok(()) => Ok(Answer::Loaded),
        // A kernel before 5.14 does not know the request.
        Err(why) if why.raw_os_error() == Some(libc::EINVAL) => {
            advise(&part, libc::MADV_WILLNEED).map(|()| Answer::Hinted)
        }
        Err(why) => Err(why),
    }
}

fn advise(part: &Range<usize>, advice: libc::c_int) -> std::io::Result<()> {
    let at = std::ptr::with_exposed_provenance_mut(part.start);
    // SAFETY: both requests only read pages in and change no byte, whatever is mapped at the
    // address by now; a part that is gone, or a page that cannot be read, is an error code.
    let answer = unsafe { libc::madvise(at, part.len(), advice) };
    if answer == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

//! macOS and iOS: the program's own Mach-O segments, and `madvise`. The system's libraries lie in
//! one cache every process shares, so only the program is listed.

#![allow(unsafe_code)]
// `libc` points to the `mach2` crate for these; it is not worth a dependency for five names.
#![allow(deprecated)]

use super::{Answer, Module};
use std::ops::Range;

pub(super) fn modules() -> Vec<Module> {
    // SAFETY: image 0 is the program, which is never unloaded, so its header and the load commands
    // behind it stay readable; each command says how long it is, and `ncmds` how many there are.
    let parts = unsafe {
        let header = libc::_dyld_get_image_header(0).cast::<libc::mach_header_64>();
        if header.is_null() || (*header).magic != libc::MH_MAGIC_64 {
            return Vec::new();
        }
        let slide = libc::_dyld_get_image_vmaddr_slide(0);
        let mut parts = Vec::new();
        let mut command = header.add(1).cast::<libc::load_command>();
        for _ in 0..(*header).ncmds {
            if (*command).cmd == libc::LC_SEGMENT_64 {
                let segment = command.cast::<libc::segment_command_64>().read_unaligned();
                parts.extend(readable_part(&segment, slide));
            }
            command = command.byte_add((*command).cmdsize as usize);
        }
        parts
    };
    vec![Module {
        program: true,
        parts,
    }]
}

/// Where a segment lies, if it is read and never written. The empty page at address 0 is neither.
fn readable_part(segment: &libc::segment_command_64, slide: isize) -> Option<Range<usize>> {
    let readable = segment.initprot & libc::VM_PROT_READ != 0;
    let written = segment.initprot & libc::VM_PROT_WRITE != 0;
    let start = (segment.vmaddr as usize).wrapping_add_signed(slide);
    // Only what the file holds: a segment may reserve more than that.
    let len = segment.vmsize.min(segment.filesize) as usize;
    (readable && !written && len > 0).then(|| start..start + len)
}

/// `MADV_WILLNEED` is a hint here, so the caller reads the program's pages after it.
pub(super) fn ask(part: Range<usize>) -> std::io::Result<Answer> {
    let at = std::ptr::with_exposed_provenance_mut(part.start);
    // SAFETY: the request only reads pages in and changes no byte.
    let answer = unsafe { libc::madvise(at, part.len(), libc::MADV_WILLNEED) };
    if answer == 0 {
        Ok(Answer::Hinted)
    } else {
        Err(std::io::Error::last_os_error())
    }
}

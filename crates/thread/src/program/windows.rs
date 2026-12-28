//! Windows: the process's module list, and `PrefetchVirtualMemory`.

#![allow(unsafe_code)]

use super::{Answer, Module};
use std::ops::Range;
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{PrefetchVirtualMemory, WIN32_MEMORY_RANGE_ENTRY};
use windows_sys::Win32::System::ProcessStatus::{
    K32EnumProcessModules, K32GetModuleInformation, MODULEINFO,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// More modules than a game with its drivers has; the rest would be left alone.
const MODULES_MAX: usize = 1024;

/// Each module as one part: its few written pages come along.
pub(super) fn modules() -> Vec<Module> {
    let mut handles: Vec<HMODULE> = vec![std::ptr::null_mut(); MODULES_MAX];
    let room = u32::try_from(size_of_val(handles.as_slice())).unwrap_or(u32::MAX);
    let mut used = 0;
    // SAFETY: the list has `room` bytes, and the call writes no more than that.
    let (listed, program) = unsafe {
        let process = GetCurrentProcess();
        let listed = K32EnumProcessModules(process, handles.as_mut_ptr(), room, &raw mut used);
        (listed, GetModuleHandleW(std::ptr::null()))
    };
    if listed == 0 {
        return Vec::new();
    }
    handles.truncate(used as usize / size_of::<HMODULE>());
    let part = |&handle: &HMODULE| {
        let mut info = MODULEINFO {
            lpBaseOfDll: std::ptr::null_mut(),
            SizeOfImage: 0,
            EntryPoint: std::ptr::null_mut(),
        };
        let size = u32::try_from(size_of::<MODULEINFO>()).unwrap_or(0);
        // SAFETY: `info` is as big as `size` says; a module that is gone by now is an error code.
        let known =
            unsafe { K32GetModuleInformation(GetCurrentProcess(), handle, &raw mut info, size) };
        let start = info.lpBaseOfDll.expose_provenance();
        (known != 0).then(|| Module {
            program: handle == program,
            parts: vec![Range {
                start,
                end: start + info.SizeOfImage as usize,
            }],
        })
    };
    handles.iter().filter_map(part).collect()
}

/// The pages come into the system's memory; the first touch still maps each one.
pub(super) fn ask(part: Range<usize>) -> std::io::Result<Answer> {
    let entry = WIN32_MEMORY_RANGE_ENTRY {
        VirtualAddress: std::ptr::with_exposed_provenance_mut(part.start),
        NumberOfBytes: part.len(),
    };
    // SAFETY: one entry is passed and one is announced; the call only reads pages in and changes
    // no byte, and an address that is not mapped is an error code.
    let done = unsafe { PrefetchVirtualMemory(GetCurrentProcess(), 1, &raw const entry, 0) };
    if done != 0 {
        Ok(Answer::Loaded)
    } else {
        Err(std::io::Error::last_os_error())
    }
}

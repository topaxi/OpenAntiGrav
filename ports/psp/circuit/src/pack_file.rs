//! `circuit.pack` read into memory the GE can use as it is.

use alloc::{vec, vec::Vec};

use psp::sys;

/// 16 bytes on a 16-byte address: what the packer's blocks are aligned against.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

pub struct PackFile {
    blocks: Vec<Block>,
    length: usize,
}

impl PackFile {
    /// Reads `path`, relative to the program's folder; `None` when it is missing or short.
    pub fn read(path: &core::ffi::CStr) -> Option<Self> {
        // SAFETY: the path ends in a nul; the handle is closed below; the read stays
        // inside the blocks, which hold `length` bytes.
        unsafe {
            let file = sys::sceIoOpen(path.as_ptr().cast(), sys::IoOpenFlags::RD_ONLY, 0);
            if file.0 < 0 {
                return None;
            }
            let length = sys::sceIoLseek(file, 0, sys::IoWhence::End);
            sys::sceIoLseek(file, 0, sys::IoWhence::Set);
            let length = usize::try_from(length).ok()?;
            let mut blocks = vec![Block([0; 16]); length.div_ceil(16)];
            let into = blocks.as_mut_ptr().cast::<u8>();
            let mut done = 0;
            while done < length {
                let got = sys::sceIoRead(file, into.add(done).cast(), (length - done) as u32);
                if got <= 0 {
                    break;
                }
                done += got as usize;
            }
            sys::sceIoClose(file);
            (done == length).then_some(Self { blocks, length })
        }
    }

    pub fn bytes(&self) -> &[u8] {
        // SAFETY: the blocks are contiguous bytes, at least `length` of them.
        unsafe { core::slice::from_raw_parts(self.blocks.as_ptr().cast(), self.length) }
    }
}

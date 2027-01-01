//! The device table, `devoptab_list`: a slot holds a device or the stand-in for none.

use core::ffi::{CStr, c_int};

use crate::abi::{Devoptab, STD_MAX, STD_STREAMS};
use crate::path::split_device;

/// The table as the C side sees it. `consoleInit` writes the two output slots directly.
pub type List = [*const Devoptab; STD_MAX];

/// The name `libctru`'s archive mount looks for to take the default device's place.
pub const NULL_NAME: &CStr = c"stdnull";

unsafe fn name_of<'a>(device: *const Devoptab) -> Option<&'a [u8]> {
    // SAFETY: a slot holds a device that outlives its place in the table.
    unsafe {
        let name = device.as_ref()?.name;
        (!name.is_null()).then(|| CStr::from_ptr(name).to_bytes())
    }
}

/// Whether a slot holds no device.
///
/// # Safety
/// `device` is null or points to a live device.
pub unsafe fn is_free(device: *const Devoptab) -> bool {
    // SAFETY: as the caller's.
    unsafe { name_of(device) }.is_none_or(|n| n == NULL_NAME.to_bytes())
}

/// The slot of the device a path names, or `default` when it names none.
///
/// # Safety
/// Every slot is null or points to a live device.
pub unsafe fn find(list: &List, default: usize, path: &[u8]) -> Result<usize, c_int> {
    let Some(wanted) = split_device(path).0 else {
        return Ok(default);
    };
    list.iter()
        // SAFETY: as the caller's.
        .position(|d| unsafe { name_of(*d) } == Some(wanted))
        .ok_or(libc::ENODEV)
}

/// Puts a device in the slot holding one of its name, else the first free slot past the
/// standard streams.
///
/// # Safety
/// `device` and every slot are null or point to live devices.
pub unsafe fn add(list: &mut List, device: *const Devoptab) -> Option<usize> {
    // SAFETY: as the caller's.
    let name = unsafe { name_of(device) }?;
    let same = (STD_STREAMS..STD_MAX)
        // SAFETY: as the caller's.
        .find(|&i| unsafe { name_of(list[i]) } == Some(name));
    let at = same.or_else(|| {
        // SAFETY: as the caller's.
        (STD_STREAMS..STD_MAX).find(|&i| unsafe { is_free(list[i]) })
    })?;
    list[at] = device;
    Some(at)
}

#[cfg(test)]
mod tests;

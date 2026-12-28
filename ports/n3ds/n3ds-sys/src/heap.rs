//! The program break for newlib's `malloc`.

use core::sync::atomic::{AtomicUsize, Ordering};

/// Moves the break by `increment` within `start..=end` and returns where it was. `None` with no
/// room, the break then unmoved. Taken on first use, `start` may have moved since the program
/// began.
pub fn sbrk(brk: &AtomicUsize, start: usize, end: usize, increment: isize) -> Option<usize> {
    let mut old = brk.load(Ordering::Acquire);
    loop {
        let at = if old == 0 { start } else { old };
        let new = at.checked_add_signed(increment)?;
        if new < start || new > end {
            return None;
        }
        match brk.compare_exchange(old, new, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Some(at),
            Err(now) => old = now,
        }
    }
}

#[cfg(test)]
mod tests;

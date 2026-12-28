//! A lock that needs no initialisation and no heap.

use core::cell::UnsafeCell;
use core::sync::atomic::AtomicI32;

pub struct Lock<T> {
    word: AtomicI32,
    data: UnsafeCell<T>,
}

// SAFETY: `data` is only reached between acquire and release of `word`.
unsafe impl<T> Sync for Lock<T> {}

impl<T> Lock<T> {
    pub const fn new(data: T) -> Self {
        Lock {
            word: AtomicI32::new(0),
            data: UnsafeCell::new(data),
        }
    }

    /// Runs `f` with the data. `f` must not call back into the lock or into a device.
    pub fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        acquire(&self.word);
        // SAFETY: the word is held, so this is the only reference.
        let out = f(unsafe { &mut *self.data.get() });
        release(&self.word);
        out
    }
}

#[cfg(target_os = "horizon")]
unsafe extern "C" {
    fn __syscall_lock_acquire(lock: *mut i32);
    fn __syscall_lock_release(lock: *mut i32);
}

#[cfg(target_os = "horizon")]
fn acquire(word: &AtomicI32) {
    // SAFETY: libctru's lock takes any zero-initialised word as open.
    unsafe { __syscall_lock_acquire(word.as_ptr()) }
}

#[cfg(target_os = "horizon")]
fn release(word: &AtomicI32) {
    // SAFETY: the word was acquired by this thread.
    unsafe { __syscall_lock_release(word.as_ptr()) }
}

#[cfg(not(target_os = "horizon"))]
fn acquire(word: &AtomicI32) {
    use core::sync::atomic::Ordering;
    while word
        .compare_exchange_weak(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        std::thread::yield_now();
    }
}

#[cfg(not(target_os = "horizon"))]
fn release(word: &AtomicI32) {
    word.store(0, core::sync::atomic::Ordering::Release);
}

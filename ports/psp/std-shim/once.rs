use core::cell::OnceCell;

/// `OnceCell` under the name shared statics use. The PSP prototype runs one thread.
#[stable(feature = "rust1", since = "1.0.0")]
pub struct OnceLock<T>(OnceCell<T>);

// SAFETY: a program built against this `std` cannot start a thread through it, and the
// prototype starts none through the kernel.
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Sync + Send> Sync for OnceLock<T> {}

impl<T> OnceLock<T> {
    /// An empty cell.
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "rust1", since = "1.0.0")]
    pub const fn new() -> Self {
        Self(OnceCell::new())
    }

    /// The value, if set.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn get(&self) -> Option<&T> {
        self.0.get()
    }

    /// Sets the value once.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn set(&self, value: T) -> Result<(), T> {
        self.0.set(value)
    }

    /// The value, made on first use.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn get_or_init(&self, make: impl FnOnce() -> T) -> &T {
        self.0.get_or_init(make)
    }
}

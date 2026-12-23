//! Paths as strings, for error types that name one. No file is opened through them.

/// A path.
#[stable(feature = "rust1", since = "1.0.0")]
#[repr(transparent)]
#[derive(Debug)]
pub struct Path(str);

impl Path {
    /// The path as text.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn display(&self) -> Display<'_> {
        Display(&self.0)
    }
}

/// A path being printed.
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
pub struct Display<'a>(&'a str);

#[stable(feature = "rust1", since = "1.0.0")]
impl core::fmt::Display for Display<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.0)
    }
}

/// An owned path.
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
pub struct PathBuf(crate::string::String);

#[stable(feature = "rust1", since = "1.0.0")]
impl core::ops::Deref for PathBuf {
    type Target = Path;
    fn deref(&self) -> &Path {
        // SAFETY: `Path` is a transparent wrapper of `str`.
        unsafe { &*(self.0.as_str() as *const str as *const Path) }
    }
}

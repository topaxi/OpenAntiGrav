//! Where a mod's files come from, and what tells one read of them from another.

/// Which kind of place a mod is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A directory.
    Folder,
    /// A `.zip`.
    Zip,
    /// A `.oagmod`.
    OagMod,
    /// Embedded in the binary.
    Builtin,
}

impl Origin {
    /// A word for the load report.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Zip => "zip",
            Self::OagMod => "oagmod",
            Self::Builtin => "built in",
        }
    }
}

/// What the file system says of a mod's files, `(path, length, modification time)`: equal
/// stamps of one label mean unchanged files, for a cache of what was read from them.
pub type Stamp = Vec<(String, u64, std::time::SystemTime)>;

/// What joins a zip's path to a place inside it in a [`Container::open`] path.
pub const NESTED: &str = "!/";

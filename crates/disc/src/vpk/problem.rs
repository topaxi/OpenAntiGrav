//! Why a `.vpk` is refused, by kind, so the chooser can say it in plain words.

use std::fmt;

/// What stops a `.vpk` from being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Not a readable ZIP: cut short, corrupt, or unreadable on disk.
    Damaged(String),
    /// A ZIP with a password on it.
    Encrypted {
        /// The first encrypted entry.
        entry: String,
    },
    /// A compression method other than stored and deflate.
    Method {
        /// The entry.
        entry: String,
        /// The ZIP method number.
        method: u16,
    },
    /// A game archive that does not start as one, in a package that still
    /// carries its `sce_pfs/` folder: the dump was copied without the Vita
    /// decrypting it, and the key is the console's.
    LockedFiles {
        /// The entry.
        entry: String,
    },
    /// A deflated entry past the in-memory limit that is not yet unpacked.
    NeedsUnpack {
        /// The entry.
        entry: String,
        /// Its unpacked size.
        bytes: u64,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Damaged(why) => write!(f, "damaged or incomplete: {why}"),
            Self::Encrypted { entry } => write!(f, "{entry} is encrypted; a .vpk is plain"),
            Self::Method { entry, method } => write!(
                f,
                "{entry} uses ZIP method {method}; only stored and deflate are read"
            ),
            Self::LockedFiles { entry } => write!(
                f,
                "{entry} is still PFS-encrypted (not a game archive, and sce_pfs/ is present): \
                 copy the installed game off the Vita decrypted"
            ),
            Self::NeedsUnpack { entry, bytes } => write!(
                f,
                "{entry} is deflated and {bytes} bytes: it has to be unpacked to disk once \
                 (starting the file in the game does that), or re-packed stored"
            ),
        }
    }
}

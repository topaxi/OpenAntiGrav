//! Where a title does something and where that answer came from: the two halves of every entry of
//! [`super::Looks`].

use super::Origin;
use crate::Platform;

/// On which platforms a title does something, as its own archive's platform
/// reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platforms {
    /// Never: unread or not done.
    Never,
    /// Whichever platform the disc is.
    Any,
    /// Only these.
    Only(&'static [Platform]),
}

/// One yes-or-no behaviour of a title, where it applies, and where that came
/// from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    /// The platforms it applies on.
    pub on: Platforms,
    /// Where this entry came from.
    pub origin: Origin,
}

impl Rule {
    /// Not done by this title, because nothing of it has been read there. The
    /// absence is chosen, and says so.
    pub const UNREAD: Self = Self {
        on: Platforms::Never,
        origin: Origin::Chosen,
    };

    /// Whether the rule applies on every platform.
    #[must_use]
    pub fn applies_everywhere(&self) -> bool {
        self.on == Platforms::Any
    }

    /// Whether the rule applies to a disc of `platform`.
    #[must_use]
    pub fn applies(&self, platform: Platform) -> bool {
        self.on.applies(platform)
    }
}

impl Platforms {
    /// Whether a disc of `platform` is one of them.
    #[must_use]
    pub fn applies(self, platform: Platform) -> bool {
        match self {
            Self::Never => false,
            Self::Any => true,
            Self::Only(list) => list.contains(&platform),
        }
    }
}

//! Which of the disc's own string ids word the question about a failed save
//! (`docs/ui/save-notice.md`).

/// Ids tried in order, per source; an id the disc does not carry, or writes as `Not Used`, is
/// passed over, and an empty list leaves the engine's own word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveWords {
    /// The question asked when the profile was not saved.
    pub retry_profile: &'static [&'static str],
    /// The question asked when a ghost was not saved.
    pub retry_ghost: &'static [&'static str],
}

impl SaveWords {
    /// No disc wording.
    pub const NONE: Self = Self {
        retry_profile: &[],
        retry_ghost: &[],
    };

    /// The ids HD/Fury, 2048 and Omega share.
    pub const HD_LINEAGE: Self = Self {
        retry_profile: &["TRC_SAVE_PROF_AGAIN"],
        retry_ghost: &["TRC_SAVE_GHOST_AGAIN"],
    };
}

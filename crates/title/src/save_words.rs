//! Which of the disc's own string ids word the save notice (`docs/ui/save-notice.md`).

/// Ids tried in order, per state; an id the disc does not carry, or writes as `Not Used`, is
/// passed over, and an empty list leaves the engine's own word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveWords {
    /// The profile being saved.
    pub saving: &'static [&'static str],
    /// The settings being saved.
    pub saving_settings: &'static [&'static str],
    /// A ghost being saved.
    pub saving_ghost: &'static [&'static str],
    /// The profile or settings saved.
    pub saved: &'static [&'static str],
    /// A ghost saved.
    pub saved_ghost: &'static [&'static str],
    /// The question asked when the profile was not saved.
    pub retry_profile: &'static [&'static str],
    /// The question asked when a ghost was not saved.
    pub retry_ghost: &'static [&'static str],
}

impl SaveWords {
    /// No disc wording.
    pub const NONE: Self = Self {
        saving: &[],
        saving_settings: &[],
        saving_ghost: &[],
        saved: &[],
        saved_ghost: &[],
        retry_profile: &[],
        retry_ghost: &[],
    };

    /// The ids HD/Fury, 2048 and Omega share.
    pub const HD_LINEAGE: Self = Self {
        saving: &["MSC_PROFILE_AUTOSAVING"],
        saving_settings: &["MSC_PROFILE_AUTOSAVING"],
        saving_ghost: &["ER_GHOST_AUTOSAVING"],
        saved: &["MSC_PROFILE_AUTOSAVED"],
        saved_ghost: &["ER_GHOST_AUTOSAVED"],
        retry_profile: &["TRC_SAVE_PROF_AGAIN"],
        retry_ghost: &["TRC_SAVE_GHOST_AGAIN"],
    };
}

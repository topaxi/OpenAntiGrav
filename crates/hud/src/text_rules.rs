//! What the HUD's text rules read beyond a label and the readout.

use crate::Precision;

/// What [`super::draw::text_for`] cannot read off a label or the readout.
#[derive(Clone, Copy, Debug)]
pub(super) struct TextRules<'a> {
    /// Whether the clock is shown: false when the place owns its anchor
    /// ([`super::draw::place_owns_the_anchor`]) or the title's own mode rule hides it
    /// ([`super::time_trial_pace::mode_hides_total_time`]).
    pub place_shown: bool,
    /// [`super::draw::SPEED_UNIT_WIDGET`] is why this exists.
    pub speed_unit: bool,
    /// What this title calls each rung of its Zone ladder
    /// ([`oag_title::HudArt::zone_speed_classes`], `None` unread).
    pub classes: Option<&'a oag_title::ZoneSpeedClasses>,
    /// [`oag_title::HudArt::shield_percent`].
    pub shield_percent: bool,
    /// `speed_unit`'s own pattern applied to `Position`: `true` when the layout authors no
    /// `Position Outof` companion - 2048's shape, one widget carrying the whole `8/8`.
    pub position_combined: bool,
    /// Whether the layout authors a `GhostName`, 2048's ghost row: only then is its
    /// `GhostTime` filled (HD's layouts author a `GhostTime` of their own, unmeasured).
    pub ghost_rows: bool,
    /// The digits `TotalTime` carries ([`oag_title::HudArt::total_time_hundredths`]).
    pub total_precision: Precision,
}

impl Default for TextRules<'_> {
    fn default() -> Self {
        Self {
            place_shown: false,
            speed_unit: false,
            classes: None,
            shield_percent: false,
            position_combined: false,
            ghost_rows: false,
            total_precision: Precision::Tenths,
        }
    }
}

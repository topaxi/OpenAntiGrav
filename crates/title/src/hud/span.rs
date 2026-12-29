//! How far HUD WIDTH may pull a title's race HUD in (`docs/ui/hud.md`, "HUD WIDTH and HUD
//! HEIGHT").

/// A title's limits on HUD WIDTH, each a percent of the width of a screen of its grid's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanLimits {
    /// The lowest value the row offers.
    pub lowest_width: u8,
    /// The value past which the lap-line time gap box stops following its side of the screen,
    /// `None` where it follows all the way.
    pub gap_box_stops: Option<u8>,
}

impl SpanLimits {
    /// Below 68 Pulse's speed bar runs into the lap times.
    pub const PLAIN: Self = Self {
        lowest_width: 68,
        gap_box_stops: None,
    };
}

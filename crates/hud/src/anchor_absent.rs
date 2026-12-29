//! Stands in for `anchor.rs` on the console targets (`psp`, `horizon`), whose screens are
//! never taller than a title's grid and offer no HUD WIDTH or HUD HEIGHT: nothing is read and
//! nothing is held.

use oag_tables::fexml::Node;
use oag_title::hud::span::SpanLimits;

/// The tree a layout was read from, dropped here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Authored;

impl Authored {
    /// Drops `tree`.
    #[must_use]
    pub fn keep(_tree: Node) -> Self {
        Self
    }
}

/// The edges of a layout's widgets, of which these targets read none.
#[derive(Debug, Clone, Default)]
pub struct Anchors;

impl Anchors {
    /// Reads nothing.
    #[must_use]
    pub fn read(
        _authored: &Authored,
        _area: [f32; 4],
        _staying: Vec<&'static str>,
        _limits: SpanLimits,
    ) -> Self {
        Self
    }

    /// Nothing to take.
    pub fn inherit(&mut self, _whole: &Self) {}
}

/// No widget is held to the craft where none moves.
#[must_use]
pub fn around_craft(_art: &oag_title::HudArt) -> Vec<&'static str> {
    Vec::new()
}

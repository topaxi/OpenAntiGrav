//! `screen_shake_amount` and `screen_shake_time`: how a weapon's hit shakes the struck player's view.
//!
//! Only the `_2048` tables author them, on every weapon whose hit shakes the view there; a table
//! of the other titles authors none (`docs/ghidra/functions/ps4-omega-eu/weapon-tables.md`,
//! "The screen shake").

use super::{Node, Result, optional};

/// One weapon's camera shake.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitShake {
    /// `screen_shake_amount`: the camera shake's magnitude, before its envelope.
    pub amount: f32,
    /// `screen_shake_time`: how long it runs, in seconds.
    pub seconds: f32,
}

/// Reads the pair off a weapon's `<Stats>`, or `None` where it authors no whole pair.
pub(super) fn parse(block: &Node) -> Result<Option<HitShake>> {
    let amount = optional(block, "Stats", "screen_shake_amount")?;
    let seconds = optional(block, "Stats", "screen_shake_time")?;
    Ok(amount
        .zip(seconds)
        .map(|(amount, seconds)| HitShake { amount, seconds }))
}

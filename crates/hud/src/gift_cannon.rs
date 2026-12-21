//! The gift Cannon's ammo cluster, drawn in place of the pickup icon for a craft that is handed
//! heavy rounds on a timer: the layout's `GiftCannon` widget and its `GiftCannonBullet0`-`14`
//! segments (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`, "The HUD").
//!
//! Selected by the layout authoring `GiftCannon`, never by a title.

use super::{Layout, Readout, Sprite, dialect_2048};

/// What a gifted craft's HUD shows ([`Readout::gift_cannon`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GiftBar {
    /// The rounds in the slot's Cannon.
    pub rounds: u8,
    /// The `GiftCannon` block's full magazine.
    pub full: u8,
    /// Seconds the slot has held a weapon, `None` while it is empty.
    pub held_for: Option<f32>,
}

/// The layout's widget for the gifted Cannon.
const WIDGET: &str = "GiftCannon";

/// How many `GiftCannonBulletN` segments the bar has.
const SEGMENTS: u32 = 15;

/// `GiftCannon`'s alpha while the slot is empty, and on the dim half of the grant blink.
const DIM_ALPHA: f32 = 100.0 / 255.0;

/// The blink that follows a grant into an empty slot, and its rate.
const BLINK_SECONDS: f32 = 1.0;
const BLINK_HZ: f32 = 8.0;

/// The bar a readout asks this layout to draw, or `None` for an ungifted craft or a layout
/// without the widget.
pub(super) fn bar(layout: &Layout, readout: &Readout) -> Option<GiftBar> {
    readout
        .gift_cannon
        .filter(|_| layout.sprite(WIDGET).is_some())
}

/// How many segments `rounds` of a `full` magazine light: `rounds * 15 / full`, truncated
/// (`Hud_UpdatePickupIcon`'s unsigned divide).
fn lit(bar: GiftBar) -> u32 {
    u32::from(bar.rounds) * SEGMENTS / u32::from(bar.full.max(1))
}

/// The sprites that replace the pickup icon's, back to front, or `None` when this readout or
/// layout has no gift bar and the pickup draws as usual.
///
/// `PickupParent`, the container the widgets hang off, moves from the grant's top-centre rect to
/// the pickup slot when the HUD binds them, `PickupIcon` is hidden and `PickupBgFrame` draws at
/// its full width in its authored colour.
pub(super) fn sprites(layout: &Layout, readout: &Readout) -> Option<Vec<Sprite>> {
    let bar = bar(layout, readout)?;
    let (shift, frame) = dialect_2048::pickup_slot_shift(layout)?;
    let moved = |name: &str| {
        let mut sprite = layout.sprite(name)?.clone();
        sprite.rect[0] += shift[0];
        sprite.rect[1] += shift[1];
        Some(sprite)
    };
    let mut out = vec![frame.clone()];
    if let Some(mut widget) = moved(WIDGET) {
        let dim = bar
            .held_for
            .is_none_or(|held| held < BLINK_SECONDS && (held * BLINK_HZ) as u32 % 2 == 1);
        widget.color[3] = if dim { DIM_ALPHA } else { 1.0 };
        out.push(widget);
    }
    if bar.held_for.is_some() {
        out.extend(
            (0..lit(bar).min(SEGMENTS)).filter_map(|i| moved(&format!("{WIDGET}Bullet{i}"))),
        );
    }
    Some(out)
}

#[cfg(test)]
mod tests;

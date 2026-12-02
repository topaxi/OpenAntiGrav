//! The `DAMAGE` and `Absorb` numbers HD's pickup bar prints while a weapon is held.
//!
//! `Hud_UpdatePickupBar` (`0x0008df30`) formats two figures into `PickupDamage` and
//! `PickupAbsorb`: the first is the held weapon's authored `damage` truncated, the second is
//! `absorb * 100 / maximum shield` truncated, the held weapon's absorb as a share of the craft's
//! pool (`docs/formats/hd-hud.md`, "The DAMAGE and Absorb pills while a weapon is held").

use oag_title::HudArt;
use oag_ui::language::StringTable;

use crate::{Label, Readout};

/// What the held weapon's table row authors, as the pills' two figures are read from it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PickupFigures {
    /// The weapon's `damage`, `0` when none is authored.
    pub damage: f32,
    /// The weapon's `absorb`, in shield units.
    pub absorb: f32,
}

impl PickupFigures {
    /// The `Absorb` figure: the weapon's absorb as a whole percent of the craft's pool.
    #[must_use]
    pub fn absorb_percent(self, shield_max: f32) -> i32 {
        if shield_max > 0.0 {
            (self.absorb * 100.0 / shield_max) as i32
        } else {
            0
        }
    }
}

/// Whether this title lights the pills for a held weapon, and `readout` holds one.
pub(super) fn lit(art: &HudArt, readout: &Readout) -> Option<PickupFigures> {
    let idle = art.runtime?.pickup_idle?;
    readout.pickup_figures.filter(|_| idle.held_figures)
}

/// The text of `label` while a weapon is held, `None` when the pills are not lit or `label` is
/// not one of the four widgets.
pub(super) fn text(
    art: &HudArt,
    readout: &Readout,
    label: &Label,
    strings: &StringTable,
) -> Option<String> {
    let figures = lit(art, readout)?;
    match label.name.as_str() {
        "PickupDamageTxt" | "PickupAbsorbTxt" => crate::draw::caption(label, strings),
        "PickupDamage" => Some((figures.damage as i32).to_string()),
        "PickupAbsorb" => Some(figures.absorb_percent(readout.shield_max).to_string()),
        _ => None,
    }
}

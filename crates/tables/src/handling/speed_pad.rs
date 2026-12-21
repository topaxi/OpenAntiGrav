//! `<BespokeStats><SpeedPad/>`: how a craft counts the speed pads it crosses.
//!
//! Only 2048's and Omega's Feisar prototype authors it. A craft with a positive
//! `speed_pad_increase_engine_amount_range` flies the HUD's pad meter in place of the
//! thrust and speed bars (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`).

use super::{Result, optional_number};
use crate::fexml::Node;

/// The two attributes the HUD reads. The executable also reads the amount and time
/// multipliers of the pad's push, which nothing here consumes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpeedPad {
    /// `speed_pad_increase_engine_amount_range`, as written.
    pub engine_amount_range: Option<f32>,
    /// `number_of_pads_for_engine_amount`: the most pads the craft counts.
    pub pads: Option<f32>,
}

impl SpeedPad {
    pub(super) const ELEMENT: &'static str = "SpeedPad";

    pub(super) fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            engine_amount_range: optional_number(
                node,
                e,
                "speed_pad_increase_engine_amount_range",
            )?,
            pads: optional_number(node, e, "number_of_pads_for_engine_amount")?,
        })
    }
}

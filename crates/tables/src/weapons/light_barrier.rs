//! The `<Weapon type="LightBarrier">` block: Zone Battle's barrier.
//!
//! ```xml
//! <Weapon type="LightBarrier"><Stats damage slowdown_time trigger_radius/></Weapon>
//! ```
//!
//! Fury's `weaponstats_race.xml` authors it; base HD's copy has none.
//! `WeaponStats_ParseLightBarrier` (`0x0002ba28`) reads the three attributes, and
//! `LightBarrier_TestHits` hits a craft inside a sphere of `trigger_radius`
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`, "The barrier"). It authors
//! no `absorb`, so it is not a [`super::Weapon`].

use super::{Node, Result, number};

/// The barrier's three numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightBarrierStats {
    /// `damage`: queued on the victim before the mode replaces it with its own barrier damage.
    pub damage: f32,
    /// `slowdown_time`: seconds of slowdown a hit queues.
    pub slowdown_time: f32,
    /// `trigger_radius`: the hit sphere's radius around the barrier.
    pub trigger_radius: f32,
}

/// Reads the block, or `None` when the document authors none.
pub(super) fn parse(root: &Node) -> Result<Option<LightBarrierStats>> {
    let Some(block) = root
        .children_named("Weapon")
        .find(|w| w.value("type") == Some("LightBarrier"))
        .and_then(|w| w.children_named("Stats").next())
    else {
        return Ok(None);
    };
    Ok(Some(LightBarrierStats {
        damage: number(block, "Stats", "damage")?,
        slowdown_time: number(block, "Stats", "slowdown_time")?,
        trigger_radius: number(block, "Stats", "trigger_radius")?,
    }))
}

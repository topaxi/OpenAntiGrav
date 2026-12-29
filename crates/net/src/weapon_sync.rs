//! What a prediction gets wrong about weapons, and how a client notices.
//!
//! A craft's position is a continuous quantity the client tolerates being a little off
//! (ADR-0069). A weapon event is discrete: a missile exists or it does not, a pickup is held or
//! spent, a hit landed or it did not. The client's present predicts every other person on their
//! last held input, which carries no button edges, so **a remote person's fire is never
//! predicted**: it enters this client's present only when a correction replays the confirmed
//! tick. A correction triggered by craft position alone would wait for the missile to move
//! something by a unit, which it may never do. So the client also compares a [`digest`] of the
//! discrete weapon state, predicted against confirmed, at every confirmed tick.
//!
//! Chosen, not measured: [`SHIELD_STEP`], the coarseness at which a shield change counts as a
//! hit rather than as the small wear of contact.

use oag_gameplay::MAX_SHIPS;
use oag_raceplay::RaceSim;

/// A shield change smaller than this does not count as a hit. Chosen, not measured.
pub const SHIELD_STEP: f32 = 1.0;

/// A fingerprint of the discrete weapon state of `sim`, blind to where things are: the
/// projectiles in the air (kind, owner, target, as a set, so the slot a shot landed in does not
/// matter), the Quake, the LeachBeam, the Repulsers, which craft hold a lock, each craft's held pickup and its shield in
/// whole steps of [`SHIELD_STEP`]. Not the hash: a position never enters it.
///
/// Each shot carries the time it has left, which counts down from the same start on both
/// timelines and so names the tick the shot was fired on. Without it a shot the server has
/// and another the present has (same weapon, owner and target, fired on different ticks) pass
/// for one, and the server's is not shown until something else corrects the present
/// (`docs/networking/README.md`, "A shot's first appearance").
#[must_use]
pub fn digest(sim: &RaceSim) -> u64 {
    let world = &sim.world;
    let mut shots = 0_u64;
    for p in world.projectiles.slots.iter().filter(|p| p.kind.is_some()) {
        let mut h = oag_core::hash::StateHasher::new();
        h.write_u8(p.kind.map_or(0, |k| k.index() as u8 + 1));
        h.write_u8(p.owner);
        h.write_u8(p.target.unwrap_or(255));
        h.write_u32(p.lifetime.to_bits());
        shots = shots.wrapping_add(h.finish());
    }
    let mut h = oag_core::hash::StateHasher::new();
    h.write_u64(shots);
    h.write_u8(u8::from(world.quake.is_some()));
    for beam in world.leach_beams_iter() {
        h.write_u8(1 + beam.owner);
        h.write_u8(beam.target);
    }
    h.write_u8(sim.locked_mask());
    h.write_u8(u8::try_from(world.repulsers.iter().flatten().count()).unwrap_or(255));
    for ship in world
        .ships
        .iter()
        .take(usize::from(world.ship_count).min(MAX_SHIPS))
    {
        // A mod's pickup is told apart by kind, as the state hash does.
        h.write_u8(ship.pickup.weapon.map_or(0, |w| {
            w.index() as u8 + 1 + w.mod_kind().map_or(0, |kind| kind.index() as u8)
        }));
        h.write_i32((ship.physics.shield / SHIELD_STEP).floor() as i32);
    }
    // Which gate somebody has opened: it moves no craft until one is beside it.
    for start in sim.mover_starts() {
        h.write_u64(start.unwrap_or(0));
    }
    h.finish()
}

/// A shot in the air, as a pop-in measurement sees it: what, whose and which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shot {
    /// The weapon, by its index.
    pub kind: u8,
    /// The firing craft's slot.
    pub owner: u8,
    /// The tick its time runs out on, which is fixed when it is fired and so tells it from
    /// another shot of the same weapon and craft.
    pub expires: u32,
}

impl Shot {
    /// Whether `other` is this shot (a tick's slack for the rounding).
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.owner == other.owner
            && self.expires.abs_diff(other.expires) <= 1
    }
}

/// Every projectile in the air in `sim`. A Plasma still charging is left out: it rides its
/// craft and its clock has not started.
#[must_use]
pub fn shots(sim: &RaceSim) -> Vec<Shot> {
    let tick = u32::try_from(sim.world.tick).unwrap_or(u32::MAX);
    sim.world
        .projectiles
        .slots
        .iter()
        .filter(|p| p.charge <= 0.0)
        .filter_map(|p| {
            Some(Shot {
                kind: p.kind?.index() as u8,
                owner: p.owner,
                expires: tick.saturating_add((p.lifetime * 60.0).round().max(0.0) as u32),
            })
        })
        .collect()
}

/// What a correction changed about the weapons, between the present before it and after it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Change {
    /// Shots in the present after the correction that were not there before: one first
    /// shown, or one the prediction had ended and the server had not.
    pub appeared: u32,
    /// Shots in the present before that are not there after (a missile undone).
    pub vanished: u32,
    /// Whether the client's own craft lost shield in the correction (a dodge undone).
    pub own_hit_added: bool,
    /// Whether the client's own craft gained shield back (a predicted hit undone).
    pub own_hit_removed: bool,
}

/// Compares two presents, `before` a correction and `after` it, for the craft in `seat`.
#[must_use]
pub fn change(before: &RaceSim, after: &RaceSim, seat: usize) -> Change {
    let had = shots(before);
    let has = shots(after);
    let mut out = Change::default();
    let unmatched = |from: &[Shot], other: &[Shot]| -> Vec<Shot> {
        let mut pool: Vec<Shot> = other.to_vec();
        from.iter()
            .filter(|s| {
                if let Some(i) = pool.iter().position(|o| o.is(s)) {
                    pool.swap_remove(i);
                    false
                } else {
                    true
                }
            })
            .copied()
            .collect()
    };
    let appeared = unmatched(&has, &had);
    out.appeared = u32::try_from(appeared.len()).unwrap_or(u32::MAX);
    out.vanished = u32::try_from(unmatched(&had, &has).len()).unwrap_or(u32::MAX);
    let drop = before.world.ships[seat].physics.shield - after.world.ships[seat].physics.shield;
    out.own_hit_added = drop >= SHIELD_STEP;
    out.own_hit_removed = drop <= -SHIELD_STEP;
    out
}

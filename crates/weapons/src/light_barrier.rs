//! Zone Battle's light barriers: the wall a boost leaves behind its craft.
//!
//! Read off HD/Fury's `LightBarrierManager`
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`, "The barrier", 72-82):
//!
//! - **A pool of sixteen**, a swap-remove list: [`Pool::drop_at`] places the next entry and
//!   refuses while all sixteen are live; a finished entry is removed by moving the last live one
//!   into its place (`LightBarrier_Drop`, `LightBarrierManager_Update`).
//! - **A cap per owner**, `BarriersPerShip[field size]`: a drop past it retires the owner's
//!   oldest, which then plays out as a hit one does.
//! - **No age limit**: an unhit barrier stays until its owner's cap retires it.
//! - **The hit**, [`Pool::test_hits`]: the first craft (slot order) inside a sphere of
//!   `trigger_radius` around the barrier consumes it; the owner is skipped while the barrier is
//!   younger than [`OWNER_IMMUNE_SECONDS`], and may hit it after. A shielded craft passes and the
//!   barrier stays (`LightBarrier_TestHits`).
//! - **The end**: a consumed barrier's shockwave runs [`BLAST_SECONDS`], then the entry is freed
//!   (`LightBarrier_Update`).
//!
//! - **Where it stands**, [`Pool::drop_behind`] and [`Pool::follow`]: [`DROP_BEHIND`] units behind
//!   its craft along the craft's forward, following the craft while younger than
//!   [`FOLLOW_SECONDS`], then standing where it was (`docs/reverse-engineering/rpcs3-capture.md`,
//!   Zone Battle, "Fresh barrier": 5.15 to 5.21 units on two drops, held while speed rose, 90).
//!
//! The spawn-in's look over the first half second (`0x0013f290`) is unread and not drawn.
//!
//! What a hit costs is the caller's (Zone Battle's rules); this module says only who hit what.

use oag_core::math::Vec3;

use crate::Craft;

/// Entries in the pool (`LightBarrierManager`, `+0x64`..`+0xa0`).
pub const POOL_SIZE: usize = 16;

/// Seconds a barrier ignores its own owner (`LightBarrier_IsOwnerImmune`, `0x008aaae4`).
pub const OWNER_IMMUNE_SECONDS: f32 = 0.5;

/// Seconds a consumed barrier's shockwave runs before its entry is freed
/// (`LightBarrier_Update`, `+0xec` against 0.95).
pub const BLAST_SECONDS: f32 = 0.95;

/// Units behind its craft a fresh barrier stands, along the craft's forward (measured 5.15 to
/// 5.21).
pub const DROP_BEHIND: f32 = 5.2;

/// Seconds a fresh barrier follows its craft before it stands where it is.
pub const FOLLOW_SECONDS: f32 = 0.5;

/// One barrier.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Barrier {
    /// Where it stands.
    pub position: Vec3,
    /// The dropping craft's forward at the drop.
    pub forward: Vec3,
    /// The dropping craft's up at the drop.
    pub up: Vec3,
    /// The slot that dropped it.
    pub owner: u8,
    /// Seconds since the drop.
    pub age: f32,
    /// Hit or retired (`+0x40 & 0x80`): no longer hits, its shockwave plays.
    pub consumed: bool,
    /// Seconds since it was consumed.
    pub blast_age: f32,
}

/// A craft meeting a barrier this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// The slot that hit it.
    pub victim: u8,
    /// The slot that dropped it.
    pub owner: u8,
}

/// The sixteen barriers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pool {
    /// The entries; the first [`Self::count`] are live.
    pub barriers: [Barrier; POOL_SIZE],
    /// How many entries are live.
    pub count: u8,
}

impl Pool {
    /// The live entries.
    #[must_use]
    pub fn live(&self) -> &[Barrier] {
        &self.barriers[..usize::from(self.count)]
    }

    /// Drops a barrier for `owner` at `position`, retiring the owner's oldest standing one when
    /// it already has `cap`. `false` when the pool is full and nothing was placed.
    pub fn drop_at(
        &mut self,
        owner: u8,
        position: Vec3,
        forward: Vec3,
        up: Vec3,
        cap: u32,
    ) -> bool {
        let count = usize::from(self.count);
        if count >= POOL_SIZE {
            return false;
        }
        let standing = self.barriers[..count]
            .iter()
            .filter(|b| b.owner == owner && !b.consumed)
            .count();
        if standing as u32 >= cap {
            let oldest = self.barriers[..count]
                .iter_mut()
                .filter(|b| b.owner == owner && !b.consumed)
                .max_by(|a, b| a.age.total_cmp(&b.age));
            if let Some(oldest) = oldest {
                oldest.consumed = true;
            }
        }
        self.barriers[count] = Barrier {
            position,
            forward,
            up,
            owner,
            ..Barrier::default()
        };
        self.count += 1;
        true
    }

    /// Drops a barrier for `owner` [`DROP_BEHIND`] units behind `ship`, facing its way
    /// ([`Self::drop_at`]).
    pub fn drop_behind<C: Craft>(&mut self, owner: u8, ship: &C, cap: u32) -> bool {
        let body = &ship.physics().body;
        let (forward, up) = (body.forward(), body.up());
        self.drop_at(
            owner,
            body.position - forward * DROP_BEHIND,
            forward,
            up,
            cap,
        )
    }

    /// Moves every barrier younger than [`FOLLOW_SECONDS`] to [`DROP_BEHIND`] behind its owner,
    /// as the original's does; an older one stands.
    pub fn follow<C: Craft>(&mut self, ships: &[C]) {
        let count = usize::from(self.count);
        for barrier in &mut self.barriers[..count] {
            if barrier.consumed || barrier.age >= FOLLOW_SECONDS {
                continue;
            }
            let Some(ship) = ships.get(usize::from(barrier.owner)) else {
                continue;
            };
            let body = &ship.physics().body;
            barrier.forward = body.forward();
            barrier.up = body.up();
            barrier.position = body.position - barrier.forward * DROP_BEHIND;
        }
    }

    /// Tests every standing barrier against every racing craft and consumes the ones hit.
    /// Returns the hits in pool order, at most one per barrier.
    pub fn test_hits<C: Craft>(&mut self, ships: &[C], radius: f32) -> [Option<Hit>; POOL_SIZE] {
        let mut hits = [None; POOL_SIZE];
        let count = usize::from(self.count);
        for (index, barrier) in self.barriers[..count].iter_mut().enumerate() {
            if barrier.consumed {
                continue;
            }
            for (slot, ship) in ships.iter().enumerate() {
                if !ship.active()
                    || ship.physics().craft_state != oag_physics::CraftState::Racing
                    || (slot == usize::from(barrier.owner) && barrier.age < OWNER_IMMUNE_SECONDS)
                {
                    continue;
                }
                let d = ship.physics().body.position - barrier.position;
                if d.x.abs() >= radius
                    || d.y.abs() >= radius
                    || d.z.abs() >= radius
                    || d.length() >= radius
                {
                    continue;
                }
                // A shield passes through and the barrier stands.
                if ship.physics().shield_pickup_timer > 0.0 {
                    continue;
                }
                barrier.consumed = true;
                hits[index] = Some(Hit {
                    victim: slot as u8,
                    owner: barrier.owner,
                });
                break;
            }
        }
        hits
    }

    /// Ages every entry and frees the consumed ones whose shockwave has run out.
    pub fn update(&mut self, dt: f32) {
        let mut index = 0;
        while index < usize::from(self.count) {
            let barrier = &mut self.barriers[index];
            barrier.age += dt;
            if barrier.consumed {
                barrier.blast_age += dt;
                if barrier.blast_age >= BLAST_SECONDS {
                    let last = usize::from(self.count) - 1;
                    self.barriers[index] = self.barriers[last];
                    self.barriers[last] = Barrier::default();
                    self.count -= 1;
                    // The entry swapped in has not aged this tick yet.
                    continue;
                }
            }
            index += 1;
        }
    }

    /// Drops the barriers a craft that has left the race owned.
    pub fn retire_owner(&mut self, owner: u8) {
        for barrier in &mut self.barriers[..usize::from(self.count)] {
            if barrier.owner == owner {
                barrier.consumed = true;
            }
        }
    }

    /// Feeds every number into a state hasher.
    pub fn write_state(&self, h: &mut oag_core::StateHasher) {
        h.write_u8(self.count);
        for barrier in self.live() {
            h.write_vec3(barrier.position);
            h.write_vec3(barrier.forward);
            h.write_vec3(barrier.up);
            h.write_u8(barrier.owner);
            h.write_f32(barrier.age);
            h.write_u8(u8::from(barrier.consumed));
            h.write_f32(barrier.blast_age);
        }
    }
}

#[cfg(test)]
mod tests;

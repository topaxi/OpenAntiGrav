//! Where a newborn particle goes.
//!
//! A [`System`] holds [`MAX_PARTICLES`] emitted particles of its own and replaces the one
//! nearest death when they are full. An effect with a shared pool ([`Effect::share_pool`]) draws
//! from one budget over every effect of a [`Stage`] instead: a particle that finds no room is not
//! emitted and nothing live is replaced, the original's block allocator
//! (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`). The original hands blocks of 32
//! slots to one emitter instance at a time; this counts particles, so it fills a little later.
//!
//! Storage grows [`GROWTH`] slots at a time and is given back when the instance finishes
//! ([`System::release_slots`]).
//!
//! Sprite templates sit outside both, in [`MAX_TEMPLATE_PARTICLES`] slots after the first
//! [`MAX_PARTICLES`].

use super::particle::{Particle, expendable_slot};
use super::{Effect, MAX_PARTICLES, MAX_TEMPLATE_PARTICLES, PARTICLE_SLOTS, Stage, System};

/// Slots a pooled effect's storage grows by.
const GROWTH: usize = 256;

impl Effect {
    /// Draws this effect's particles from a pool of `particles` shared with every other effect.
    pub fn share_pool(&mut self, particles: usize) {
        self.pool = Some(particles);
    }
}

impl System {
    /// The slots every pool starts with, allocated on the first ignition.
    pub(super) fn prepare_slots(&mut self) {
        if self.particles.len() < PARTICLE_SLOTS {
            self.particles.resize(PARTICLE_SLOTS, Particle::DEAD);
        }
    }

    /// Drops storage grown past the starting slots. Only for an instance with nothing alive.
    pub(super) fn release_slots(&mut self) {
        if self.particles.capacity() > PARTICLE_SLOTS {
            self.particles.truncate(PARTICLE_SLOTS);
            self.particles.shrink_to(PARTICLE_SLOTS);
        }
    }

    /// [`System::new`], keeping the particle storage's starting allocation.
    pub(super) fn reset(&mut self) {
        self.release_slots();
        let mut particles = std::mem::take(&mut self.particles);
        particles.clear();
        *self = Self::new();
        self.particles = particles;
    }

    /// Writes a newborn into `slot`, which a full unpooled instance still holds a particle in.
    pub(super) fn put(&mut self, slot: usize, particle: Particle) {
        self.live -= usize::from(self.particles[slot].alive());
        self.live += usize::from(particle.alive());
        self.particles[slot] = particle;
    }

    /// The slot a newborn takes, or `None` where a shared pool has no room for it.
    pub(super) fn slot_for(&mut self, effect: &Effect, template: bool) -> Option<usize> {
        if template {
            let reserve = &self.particles[MAX_PARTICLES..PARTICLE_SLOTS];
            return Some(MAX_PARTICLES + expendable_slot(reserve));
        }
        let Some(capacity) = effect.pool else {
            return Some(expendable_slot(&self.particles[..MAX_PARTICLES]));
        };
        if self.room == 0 {
            return None;
        }
        // Nothing dies while a tick emits, so every slot below the cursor stays taken.
        while self.cursor < self.particles.len() {
            if (MAX_PARTICLES..PARTICLE_SLOTS).contains(&self.cursor) {
                self.cursor = PARTICLE_SLOTS;
                continue;
            }
            if !self.particles[self.cursor].alive() {
                break;
            }
            self.cursor += 1;
        }
        if self.cursor == self.particles.len() {
            if self.particles.len() - MAX_TEMPLATE_PARTICLES >= capacity {
                return None;
            }
            if self.particles.len() == self.particles.capacity() {
                let most = capacity + MAX_TEMPLATE_PARTICLES - self.particles.len();
                self.particles.reserve_exact(GROWTH.min(most));
            }
            self.particles.push(Particle::DEAD);
        }
        self.room -= 1;
        Some(self.cursor)
    }
}

impl Stage {
    /// The particles a shared pool still has room for, over the instances that draw from one;
    /// `None` when none does.
    pub(super) fn pool_room(&self) -> Option<usize> {
        let mut capacity = None;
        let mut used = 0;
        for instance in &self.instances {
            let Some(pool) = instance.effect.as_deref().and_then(|effect| effect.pool) else {
                continue;
            };
            capacity = Some(pool);
            debug_assert_eq!(instance.system.live, instance.system.alive_count());
            used += instance.system.live;
        }
        capacity.map(|capacity| capacity.saturating_sub(used))
    }
}

#[cfg(test)]
mod tests;

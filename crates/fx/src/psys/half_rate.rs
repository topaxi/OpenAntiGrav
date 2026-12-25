//! A title whose particles are updated 30 times a second, at this engine's 60 ticks.
//!
//! Wipeout 2048 emits, updates and draws once per 30 Hz frame, in that order, and a streak's tail
//! is where its head was **drawn** last
//! (`docs/ghidra/functions/vita-2048-eu-v104/particle-bars.md`). Three things follow that no
//! 60 Hz title shows:
//!
//! - a particle is never drawn at its spawn point: the update that follows its emission ages and
//!   moves it, so [`super::Particle::fresh`] does not hold it for a tick;
//! - its streak has no length over the first frame it is drawn (an upright bar, the direction a
//!   zero length falls back to), and from then on reaches one frame back, two ticks;
//! - it is freed by the first update that finds its life spent, so it is drawn for every frame it
//!   begins alive, and one born with no life left is never drawn.

use super::{EmitterSpec, Particle, Render};

/// Ticks of this engine one of the title's frames covers.
const FRAME_TICKS: u8 = 2;

/// Counts the update that has just moved `particle` and puts its streak's tail where its head was
/// drawn a frame ago. [`Particle::origin`] holds the previous tick's position as this is called.
pub(super) fn after_move(spec: &EmitterSpec, particle: &mut Particle) {
    // Held at the top of its range two at a time, so that the parity `grace_ticks` reads survives.
    particle.updates = particle.updates.checked_add(1).unwrap_or(u8::MAX - 1);
    if matches!(spec.render, Render::Streak { from_spawn: true }) {
        return;
    }
    let last_tick = particle.origin;
    particle.origin = if particle.updates <= FRAME_TICKS {
        particle.position
    } else {
        particle.two_ticks_ago
    };
    particle.two_ticks_ago = last_tick;
}

/// How many ticks past the end of its life a particle is still drawn: up to the end of the frame
/// it began alive.
pub(super) fn grace_ticks(particle: &Particle) -> f32 {
    if particle.updates.is_multiple_of(FRAME_TICKS) {
        2.0
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests;

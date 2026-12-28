//! One tick of a pool's live particles: their age, their motion and where they end up.

use oag_core::Rng;
use oag_core::math::Vec3;

use super::bounds::{Bounds, size_place};
use super::{Effect, EmitterSpec, LIFE_EPSILON, Particle, Render, System, TICK_HZ};
use super::{half_rate, template, turbulence};

/// What a tick's particles of one emitter share.
#[derive(Clone, Copy)]
struct OfEmitter {
    spec: Option<u16>,
    /// `pow(k, dt_ticks)` per axis, as `ParticleSystem_Update` precomputes it.
    drag: Vec3,
}

/// [`OfEmitter`] of the emitters last asked for, each worked out once unless two of an
/// effect's fall on one place. Eight, as an effect seldom has more.
struct Tick {
    dt_ticks: f32,
    known: [OfEmitter; 8],
}

impl Tick {
    fn new(dt_ticks: f32) -> Self {
        let none = OfEmitter {
            spec: None,
            drag: Vec3::ONE,
        };
        Self {
            dt_ticks,
            known: [none; 8],
        }
    }

    fn of(&mut self, index: u16, spec: &EmitterSpec) -> OfEmitter {
        let known = &mut self.known[usize::from(index % 8)];
        if known.spec != Some(index) {
            let ticks = self.dt_ticks * spec.playback.rate;
            *known = OfEmitter {
                spec: Some(index),
                drag: Vec3::new(
                    spec.drag_per_tick.x.powf(ticks),
                    spec.drag_per_tick.y.powf(ticks),
                    spec.drag_per_tick.z.powf(ticks),
                ),
            };
        }
        *known
    }
}

impl System {
    /// Ages and moves every live particle.
    pub(super) fn integrate(&mut self, effect: &Effect, dt: f32, dt_ticks: f32, rng: &mut Rng) {
        // Deaths are collected first: spawning a death child inside the
        // loop would borrow the pool twice, and a child spawned this tick
        // must not also be advanced by it.
        let mut deaths: Vec<(usize, Vec3, Vec3)> = Vec::new();
        let mut tick = Tick::new(dt_ticks);
        let (severity, live_severity) = (self.scale, self.live_severity);
        let largest = self.largest;
        let mut bounds = Bounds::Nothing;
        let mut walk = self.live_walk();
        while let Some(slot) = walk.next(&self.particles) {
            let particle = &mut self.particles[slot];
            let spec = &effect.emitters[usize::from(particle.spec)];
            // `+0xc` and `DAT_08b6207c`: every consumer runs on the emitter's own rate.
            let (dt, dt_ticks) = (dt * spec.playback.rate, dt_ticks * spec.playback.rate);
            let of = tick.of(particle.spec, spec);
            let reach = |particle: &Particle| {
                let severity = if spec.template || live_severity {
                    severity
                } else {
                    particle.scale
                };
                let half = match &spec.size_steps {
                    Some(_) => particle.stepped_size,
                    None => largest[size_place(particle.spec)],
                };
                half * severity * particle.ramp
            };
            template::ride(spec, particle, self.anchor);
            if std::mem::take(&mut particle.fresh) && !effect.half_rate {
                if let Some(rotation) = &spec.rotation {
                    particle.roll = rotation.advance(particle, 0.0, 0.0, dt_ticks);
                }
                bounds.take(particle, reach(particle));
                continue;
            }
            if !matches!(spec.render, Render::Streak { from_spawn: true }) {
                particle.origin = particle.position;
            }
            particle.velocity *= of.drag;
            particle.velocity.y += spec.gravity_per_tick2 * TICK_HZ * TICK_HZ * dt;
            turbulence::apply(spec, particle, self.clock, dt_ticks);
            particle.position += particle.velocity * dt;
            if effect.half_rate {
                half_rate::after_move(spec, particle);
            }
            let before = 1.0 - (particle.life / particle.max_life).clamp(0.0, 1.0);
            particle.life -= dt;
            let after = 1.0 - (particle.life / particle.max_life).clamp(0.0, 1.0);
            if let Some(rotation) = &spec.rotation {
                particle.roll = rotation.advance(particle, before, after, dt_ticks);
            }
            if let Some(steps) = &spec.size_steps {
                let step = dt / particle.max_life;
                steps.advance(particle, (before, after), step, effect.half_rate);
            }
            let frames = spec.atlas.frames();
            let hold = spec.frame_range.map(|range| range.hold);
            spec.frames
                .step(particle, before, after, dt_ticks, frames, hold);
            let last_tick = match (spec.template, spec.short_run, effect.half_rate) {
                (true, true, _) => dt,
                (false, _, true) => -half_rate::grace_ticks(particle) * dt,
                _ => 0.0,
            };
            if particle.life <= LIFE_EPSILON + last_tick {
                let (position, velocity) = (particle.position, particle.velocity);
                *particle = Particle::DEAD;
                self.live -= 1;
                if let Some(child) = spec.death_child {
                    deaths.push((child, position, velocity));
                }
            } else {
                bounds.take(particle, reach(particle));
            }
        }
        self.bounds = bounds;
        self.moved = self.live > 0;

        for (child, position, velocity) in deaths {
            self.start_child(effect, child, position, velocity, rng);
        }
    }
}

//! The sprite templates an emitter starts with, played as one-shot emitters.
//!
//! `oag_pob::Emitter::initial_particles` reads what
//! `FUN_088f58a4` (the emitter instance's initialiser) makes a particle from
//! the moment an instance exists: a white `shazam` flash on the collision
//! sparks, a `glow` on nearly every effect, the Quake's 100-unit `shazzam`,
//! the Plasma's `PLASMA_GLOW`. The record is an emitter reduced to its
//! particle: a size channel, an alpha channel, a colour table walked over the
//! particle's life, a lifetime, a blend and a draw class. So it is translated
//! by the same [`EmitterSpec::from_record`] every emitter is, into a spec that
//! emits once, at the first update, with no speed - and started with the root
//! that owns it.
//!
//! **A template on an emitter that is itself a child is not played**: it would
//! have to start with that child's own instances, and no consumer here carries
//! that. [`Effect::skipped_templates`] counts them.
//!
//! **Pulse on the PSP, and the effects a title lists**
//! (`oag_title::Effects::templates`): every other source calls
//! [`Effect::without_pulse_psp_draw`], which mutes the templates it added, and
//! [`Effect::without_pulse_psp_draw_but`] keeps them for a listed effect with the
//! roll and stretch they author. Pure's absorb burst is listed; its draw, sampler
//! and instance initialiser are Pulse's
//! (`docs/ghidra/functions/psp-pure-usa/particle-bars.md`, "The template draw").
//!
//! Where the file embeds none (Wipeout HD), a listed effect's template takes the sprite its
//! record names at `+0x87c` (`oag_pob::texture::TEMPLATE_TEXTURE_PATH_FIELD`) from the
//! caller, as an emitter takes its own.
//!
//! The sprite is the template record's own, at `+0x890`
//! (`FUN_08928b10` binds it for a template particle): on the collision sparks it is
//! the pool the parent shares, on the explosion's `Glow` a 32x32 radial glow
//! where its parent `SHIP_DEBRIS` is a 128x64 debris atlas. Severity multiplies a template's size as it does any
//! particle's - the live capture's `shazam` reads `3.9 * 2.4 = 9.36`.
//!
//! **A looping size channel is unrolled.** A record's channel authors a
//! `period` in ticks (the `glow`'s is ten, over a forty-tick life): the live
//! particle's size peaked twice in sixteen frames, `v` at `fract(age / 10)`.
//! [`unroll`] repeats the keys over the normalised life, which is the same
//! curve without giving the pool a second notion of age. A template that lives as long as its
//! rocket authors a life of 65,535 ticks, so only the first [`WRITTEN_TICKS`] are written out
//! and a later age is taken back into the last cycle of them ([`Repeat`]).

use oag_core::math::Vec3;
use oag_pob::{self as pob, Channel, ChannelMode};

use super::bounds::Bounds;
use super::roll::Rotation;
use super::{ColourScale, Effect, EmitterSpec, Particle, System};

impl Effect {
    /// Appends a one-shot spec for every template on a root emitter, and
    /// starts each with the effect.
    pub(super) fn add_templates(
        &mut self,
        system: &pob::ParticleSystem,
        data: &[u8],
        records: &[pob::Emitter],
        scale: ColourScale,
        template_paths: bool,
        external: &mut dyn FnMut(&str) -> Option<super::Sprite>,
    ) {
        let parents: Vec<usize> = self.roots.clone();
        for parent in parents {
            for template in &records[parent].initial_particles {
                if self.emitters.len() >= super::MAX_EMITTER_STATES {
                    return;
                }
                // The template's own sprite, not its parent's: none is a stand-in.
                let Some(sprite) =
                    super::Sprite::from_template(system, data, template).or_else(|| {
                        let path = system.texture_path(data, template).or_else(|| {
                            template_paths
                                .then(|| system.template_texture_path(data, template))
                                .flatten()
                        })?;
                        external(path)
                    })
                else {
                    continue;
                };
                let Ok(mut spec) = EmitterSpec::from_record(template, scale, Some(sprite)) else {
                    continue;
                };
                let life = spec.lifetime_ticks.0.max(1.0);
                spec.template = true;
                // A template of colour mode 2 is never given a colour by the original: it draws
                // the one its pool slot's last occupant left, which no file holds. Its own table
                // is played instead (`docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md`,
                // "Templates of mode 2").
                spec.colour_mode = super::ColourMode::OverLife;
                spec.streak = spec.streak.for_template();
                spec.rotation = Rotation::of_template(template);
                (spec.size, spec.size_repeat) = unroll(&spec.size, life);
                (spec.alpha, spec.alpha_repeat) = unroll(&spec.alpha, life);
                spec.atlas = super::Atlas::SINGLE;
                // `ParticleSystem_Update` hands the template list its own instance's
                // rate-scaled `+0xc`: a template ages at its parent's rate, not its own.
                spec.playback.rate = self.emitters[parent].playback.rate;
                self.roots.push(self.emitters.len());
                self.emitters.push(spec);
            }
        }
        self.skipped_templates = records
            .iter()
            .enumerate()
            .filter(|(index, _)| !self.roots.contains(index))
            .map(|(_, record)| record.initial_particles.len())
            .sum();
    }

    /// Templates on child emitters, which are not played - see
    /// [this module](self).
    #[must_use]
    pub fn skipped_templates(&self) -> usize {
        self.skipped_templates
    }

    /// Mutes the templates, with everything else
    /// [`Self::without_pulse_psp_draw`] takes back.
    pub(super) fn mute_templates(&mut self) {
        for spec in self.emitters.iter_mut().filter(|spec| spec.template) {
            spec.per_emission = (0, 0);
        }
    }
}

impl System {
    /// Makes every particle of this instance, not only a template, draw at the
    /// instance's current severity: `ParticleSystem_UpdateParticleFields` multiplies the
    /// size channel by `instance + 0x34` every update
    /// (`docs/ghidra/functions/psp-pulse-usa/particle-system.md`, "Channel animation").
    /// Off unless a caller turns it on: only the Plasma's head, whose severity is
    /// re-written every charging tick, has been measured against it
    /// (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the arcs' size follows the charge").
    pub fn set_draws_live_severity(&mut self, live: bool) {
        self.live_severity = live;
        self.bounds = Bounds::Unknown;
    }

    /// The severity a particle's drawn size is multiplied by: a sprite
    /// template reads the instance's current one every frame (the Plasma's
    /// charging head grows with the charge it is rescaled to, and its
    /// templates are born once, at the press, when the charge is zero), every
    /// other particle keeps the one it spawned with, unless the caller turned on
    /// [`Self::set_draws_live_severity`]. `docs/ghidra/functions/psp-pulse-usa/plasma.md`,
    /// "the head's template playback".
    pub(super) fn drawn_scale(&self, spec: &EmitterSpec, particle: &Particle) -> f32 {
        let severity = if spec.template || self.live_severity {
            self.scale
        } else {
            particle.scale
        };
        severity * particle.ramp
    }

    /// Frees every template particle, at once - `ParticleSystem_StopAndClear`'s
    /// `FUN_088f48c0`, which empties the instance's template list.
    pub(super) fn clear_templates(&mut self, effect: &Effect) {
        for particle in &mut self.particles {
            if particle.alive() && effect.emitters[usize::from(particle.spec)].template {
                *particle = Particle::DEAD;
                self.live -= 1;
            }
        }
    }
}

/// A template follows its instance: `ParticleSystem_UpdateParticleFields`
/// copies the owning instance's node position (`instance + 0x120`) into the
/// particle every update, for as long as the handle resolves. So an attached
/// flare's `glow` rides the rocket, where an emitter's own particles stay
/// where they were born.
pub(super) fn ride(spec: &EmitterSpec, particle: &mut Particle, anchor: Vec3) {
    if spec.template {
        particle.position = anchor;
    }
}

/// How much of a looping channel [`unroll`] writes out, in ticks: longer than a rocket flies,
/// short enough that a start reads the keys in a fraction of a millisecond on a console.
const WRITTEN_TICKS: f32 = 600.0;

/// Where in a channel's keys an age past the written ones is found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Repeat {
    /// The normalised age the written keys end at.
    end: f32,
    /// One cycle's length in normalised age.
    cycle: f32,
}

impl Repeat {
    /// A channel whose keys cover the whole life.
    pub(super) const NONE: Self = Self {
        end: f32::INFINITY,
        cycle: 0.0,
    };

    /// `age`, or the same place in the last written cycle.
    pub(super) fn fold(self, age: f32) -> f32 {
        if age <= self.end {
            return age;
        }
        age - ((age - self.end) / self.cycle).ceil() * self.cycle
    }
}

/// `channel`, repeated over a particle life of `life_ticks`, when it authors a
/// period, and how an age past the written keys is read; `channel` unchanged otherwise.
///
/// Equal-time keys survive when their values differ: that pair is a jump,
/// which [`Channel::value_at`] plays as one (the left value up to the time,
/// the right one after it).
pub(super) fn unroll(channel: &Channel, life_ticks: f32) -> (Channel, Repeat) {
    let period = channel.period;
    if period <= 0.0 || channel.mode != ChannelMode::Keyframed || channel.keys.len() < 2 {
        return (channel.clone(), Repeat::NONE);
    }
    let cycles = life_ticks / period;
    let written = (WRITTEN_TICKS / period).ceil();
    let repeat = if written < cycles {
        Repeat {
            end: written / cycles,
            cycle: 1.0 / cycles,
        }
    } else {
        Repeat::NONE
    };
    let mut keys: Vec<(f32, f32)> = Vec::new();
    let mut cycle = 0.0_f32;
    'cycles: while cycle < cycles {
        for &(t, v) in &channel.keys {
            let at = (cycle + t) / cycles;
            // The key past the end closes the last written cycle.
            if keys.last().is_some_and(|&(last, _)| last >= repeat.end) {
                break 'cycles;
            }
            if at >= 1.0 {
                let end = (cycles - cycle) / 1.0;
                keys.push((1.0, channel.value_at(end.min(1.0))));
                break 'cycles;
            }
            // Two keys at one time are how the format authors a jump - the
            // welder's `GLOW` flashes four times a cycle that way - so only a
            // key repeating both time and value is redundant. Dropping every
            // equal-time key erased the jumps, and the flashes with them.
            match keys.last() {
                Some(&(last, _)) if at < last - 1.0e-6 => {}
                Some(&(last, lv)) if (at - last).abs() <= 1.0e-6 && lv == v => {}
                _ => keys.push((at, v)),
            }
        }
        cycle += 1.0;
    }
    if repeat == Repeat::NONE && keys.last().is_none_or(|&(t, _)| t < 1.0) {
        let last = keys.last().map_or(0.0, |&(_, v)| v);
        keys.push((1.0, last));
    }
    keys.shrink_to_fit();
    let unrolled = Channel {
        period: 0.0,
        keys,
        ..channel.clone()
    };
    (unrolled, repeat)
}

#[cfg(test)]
mod tests;

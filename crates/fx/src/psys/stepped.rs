//! The size channel stepped one baked segment per update, as every measured title's particle
//! update runs it.
//!
//! Read off HD's PS3 `EBOOT.elf` (`docs/ghidra/functions/ps3-hdfury-eu/particle-channels.md`):
//!
//! - **The bake** (`Psys_BakeChannels`, `0x0028e958`, once per record at load) merges the key
//!   times of the alpha, size, roll and frame-rate blocks into one sorted timeline, dropping a
//!   time within `0.01` of the one kept before it. It evaluates each channel at every kept
//!   time, writes the rate between neighbours (`(v1 - v0) / (t1 - t0)`, per unit of age),
//!   a zero rate after the last time and `FLT_MAX` as the time after it. A keyframed block
//!   with a period makes it give up.
//! - **The update** (`Psys_UpdateParticles`, `0x0028cc10`, and its SPU twin) adds `d = dt /
//!   life` to the age, moves to the next segment **once** when the age has passed the
//!   segment's end, draws the value it holds, then adds `rate * d` to it. A segment shorter
//!   than one update is therefore never caught up on, and the first segment's rate is
//!   skipped when the first update already passes its end: a fast early shrink comes out
//!   shallower than the keys.
//!
//! Omega's CPU update, Pulse PSP's, Pure's and 2048's are the same step
//! (`docs/ghidra/functions/vita-2048-eu-v104/particle-bars.md`,
//! `docs/ghidra/functions/ps4-omega-eu/particle-channels.md`,
//! `docs/ghidra/functions/psp-pulse-usa/particle-channels.md`,
//! `docs/ghidra/functions/psp-pure-usa/particle-channels.md`).
//!
//! Played only on an effect loaded with [`super::streak::Kept::stepped_size`], for a
//! keyframed size block; every other block keeps [`super::channel_sample`].

use oag_pob::{self as pob, Channel, ChannelMode};

use super::{EmitterSpec, Particle, channel_sample};

/// Two key times closer than this are one time of the merged timeline: the bake's
/// `*0x008b2ad0`.
const MERGE_EPSILON: f32 = 0.01;

/// A record's size block baked onto the merged timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct SizeSteps {
    /// The value at the timeline's first time, which a newborn holds.
    start: f32,
    /// The merged times, then `f32::MAX`.
    times: Vec<f32>,
    /// The rate from each time to the next, per unit of age; zero after the last.
    rates: Vec<f32>,
}

impl SizeSteps {
    /// `record`'s size block baked, or `None` where the update does not step it: a size
    /// block that is not keyframed, a bake that gives up, or no key at all.
    #[must_use]
    pub fn bake(record: &pob::Emitter) -> Option<Self> {
        Self::from_blocks([
            &record.alpha,
            &record.size,
            &record.rotation_speed,
            &record.frame_rate,
        ])
    }

    /// [`Self::bake`] over the alpha, size, roll and frame-rate blocks, in that order.
    #[must_use]
    pub fn from_blocks(blocks: [&Channel; 4]) -> Option<Self> {
        let size = blocks[1];
        if size.mode != ChannelMode::Keyframed
            || blocks
                .iter()
                .any(|block| block.mode == ChannelMode::Keyframed && block.period > 0.0)
        {
            return None;
        }
        let mut all: Vec<f32> = blocks
            .iter()
            .flat_map(|block| block.keys.iter().map(|&(t, _)| t))
            .collect();
        all.sort_by(f32::total_cmp);
        let mut times: Vec<f32> = Vec::with_capacity(all.len() + 1);
        for t in all {
            match times.last() {
                Some(&kept) if (kept - t).abs() <= MERGE_EPSILON => {}
                _ => times.push(t),
            }
        }
        let values: Vec<f32> = times.iter().map(|&t| value(size, t)).collect();
        let start = *values.first()?;
        let mut rates: Vec<f32> = times
            .windows(2)
            .zip(values.windows(2))
            .map(|(t, v)| (v[1] - v[0]) * (1.0 / (t[1] - t[0])))
            .collect();
        rates.push(0.0);
        times.push(f32::MAX);
        Some(Self {
            start,
            times,
            rates,
        })
    }

    /// A newborn's stepped size and segment.
    pub(super) fn seed(&self, particle: &mut Particle) {
        particle.stepped_size = self.start;
        particle.size_segment = 0;
    }

    /// One tick of `particle`, its age going over `ages` by `d_age`. A half-rate title's update
    /// covers two ticks and draws the value it holds before it adds to it, so the update's own
    /// step falls on the first tick of the next frame ([`super::half_rate`]).
    pub(super) fn advance(
        &self,
        particle: &mut Particle,
        (before, after): (f32, f32),
        d_age: f32,
        half_rate: bool,
    ) {
        if !half_rate {
            self.step(particle, after, d_age);
        } else if particle.updates > 1 && !particle.updates.is_multiple_of(2) {
            self.step(particle, before, 2.0 * d_age);
        }
    }

    /// One update of `particle`, whose age is now `age` after growing by `d_age`.
    pub(super) fn step(&self, particle: &mut Particle, age: f32, d_age: f32) {
        let segment = usize::from(particle.size_segment);
        if self.times.get(segment + 1).is_some_and(|&end| age > end) {
            particle.size_segment = particle.size_segment.saturating_add(1);
        }
        let rate = self.rates[usize::from(particle.size_segment)];
        particle.stepped_size += rate * d_age;
    }
}

impl EmitterSpec {
    /// `particle`'s size block at normalised `age`: the stepped value where [`Self::size_steps`]
    /// plays, the block itself otherwise.
    pub(super) fn size_now(&self, particle: &Particle, age: f32) -> f32 {
        match &self.size_steps {
            Some(_) => particle.stepped_size,
            None => channel_sample(&self.size, self.size_repeat.fold(age), particle.size_sample),
        }
    }
}

/// The bake's evaluation of a keyframed block at `t`: the bracketing pair's line, scaled into
/// `lo..=hi`. Unlike [`Channel::value_at`] it is not clamped: past the last key, or with
/// fewer than two keys, the value is `0`, and before the first key the line extends.
fn value(channel: &Channel, t: f32) -> f32 {
    let keys = &channel.keys;
    if keys.len() < 2 {
        return 0.0;
    }
    let mut upper = 1;
    while keys[upper].0 < t {
        upper += 1;
        if upper == keys.len() {
            return 0.0;
        }
    }
    let ((t0, v0), (t1, v1)) = (keys[upper - 1], keys[upper]);
    let span = t1 - t0;
    let frac = if span == 0.0 { 0.0 } else { (t - t0) / span };
    (channel.hi - channel.lo) * (frac * (v1 - v0) + v0) + channel.lo
}

#[cfg(test)]
mod tests;

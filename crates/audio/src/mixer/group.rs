//! Voices summed apart and limited together: a cue that keys several hot voices at once cannot
//! pull the rest of the mix down further than one voice would.

use super::{Bus, GROUPS, Limiter, Mixer, Sound, VoiceId};

/// How many voice groups sum and limit at once; a group a full pool refuses plays ungrouped.
pub(super) const LIMIT_GROUPS: usize = 8;

/// The loudest a group of voices may sum to before it joins the mix, in the mix's own units
/// (after the voice, bus, trim and master gains). Chosen, not measured: the lowest that keeps every
/// walked 2048 weapon cue's RMS within 1 dB of its ungrouped sum (`docs/formats/2048-audio.md`,
/// "Weapon cues' voices").
pub(super) const GROUP_CEILING: f32 = 0.85;

/// A cue's voices summed apart and limited together, so a cue that keys several hot voices at once
/// cannot pull the rest of the mix down further than one voice would.
#[derive(Debug, Clone)]
pub(super) struct Group {
    /// Whether a voice may be tagged with this group.
    pub(super) open: bool,
    /// Output frames since a voice of the group last sounded; the group lives on until its
    /// limiter's delay line has drained.
    pub(super) idle: u32,
    pub(super) limiter: Limiter,
    pub(super) sum: Vec<f32>,
}

impl Group {
    pub(super) fn new(sample_rate: u32) -> Self {
        Self {
            open: false,
            idle: 0,
            limiter: Limiter::new(sample_rate),
            sum: Vec::new(),
        }
    }
}

impl Mixer {
    /// Sums the voices `ids` into one group and limits that sum to [`GROUP_CEILING`] before it
    /// joins the mix. Does nothing for fewer than two voices, or when every group is taken.
    pub fn group(&mut self, ids: &[VoiceId]) {
        if ids.len() < 2 {
            return;
        }
        let Some(index) = self.groups.iter().position(|g| !g.open) else {
            return;
        };
        let group = &mut self.groups[index];
        group.open = true;
        group.idle = 0;
        group.limiter.reset();
        for &id in ids {
            if let Some(voice) = self.voice_mut(id) {
                voice.group = Some(index as u8);
            }
        }
    }

    /// Closes every group no voice holds once its limiter has drained.
    pub(super) fn retire_groups(&mut self, frames: usize) {
        for (index, group) in self.groups.iter_mut().enumerate() {
            if !group.open {
                continue;
            }
            if self.voices.iter().any(|v| v.group == Some(index as u8)) {
                group.idle = 0;
            } else {
                group.idle = group.idle.saturating_add(frames as u32);
                if group.idle as usize >= 2 * (group.limiter.latency() + 1) {
                    group.open = false;
                }
            }
        }
    }

    /// Limits each open group's sum and adds it to `out`.
    pub(super) fn sum_groups(&mut self, out: &mut [f32]) {
        let to_unit = crate::limiter::CEILING / GROUP_CEILING;
        for group in self.groups.iter_mut().filter(|g| g.open) {
            for sample in &mut group.sum {
                *sample *= to_unit;
            }
            group.limiter.process(&mut group.sum);
            for (mixed, sample) in out.iter_mut().zip(&group.sum) {
                *mixed += sample / to_unit;
            }
        }
    }
}

impl Sound {
    /// Tags this sound with its cue record's volume group byte. It changes nothing until
    /// [`Mixer::set_volume_group_routing`] is on.
    #[must_use]
    pub fn with_volume_group(mut self, group: u8) -> Self {
        self.volume_group = group;
        self
    }

    /// The byte [`Self::with_volume_group`] set, `0` for none.
    #[must_use]
    pub fn volume_group(&self) -> u8 {
        self.volume_group
    }
}

impl Mixer {
    /// Whether a sound plays on its cue's authored group, whatever bus the caller named: byte
    /// `N + 2` is [`Bus::Group`] `N`. Bytes `0` to `2` keep the caller's bus. Wipeout 2048's
    /// law, `docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`.
    /// Whether a sound's group byte picks its bus (see [`Mixer::set_volume_group_routing`]).
    #[must_use]
    pub fn volume_group_routing(&self) -> bool {
        self.route_volume_groups
    }

    pub fn set_volume_group_routing(&mut self, on: bool) {
        self.route_volume_groups = on;
    }

    pub(super) fn routed(&self, sound: &Sound, bus: Bus) -> Bus {
        match sound.volume_group.checked_sub(2) {
            Some(n) if self.route_volume_groups && n >= 1 && usize::from(n) <= GROUPS => {
                Bus::Group(n)
            }
            _ => bus,
        }
    }
}

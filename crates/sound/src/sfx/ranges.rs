//! How far a cue is heard: an authored range where the title has them
//! ([`oag_title::EmitterRanges`]), else the radius and curve of [`oag_audio::Emitter`].
//!
//! The law of an authored range is 2048's
//! (`docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md`, "The level"): full level up to the
//! inner distance, straight down to nothing at the outer one, then the title's volume curve.

use std::collections::BTreeMap;

use oag_audio::{Emitter, Listener};
use oag_core::math::Vec3;
use oag_tables::audio_config;
use oag_title::{CueEmitter, EmitterRange, EmitterRanges};

use super::layers::Where;
use super::{Banks, Cue, CueTables};

/// One authored range and the curve over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    inner: f32,
    outer: f32,
    /// One over the authored `<Gamma>`.
    exponent: f32,
}

impl Range {
    /// `range` under the authored `gamma`.
    #[must_use]
    pub fn new(range: EmitterRange, gamma: f32) -> Self {
        Self {
            inner: range.inner,
            outer: range.outer,
            exponent: 1.0 / gamma,
        }
    }

    /// The inner and the outer distance, world units.
    #[must_use]
    pub fn distances(&self) -> (f32, f32) {
        (self.inner, self.outer)
    }

    /// The level a request posted at `volume` has `distance` away, [`None`] out of range.
    ///
    /// The product goes through the manager's table of 256 steps (`0x81260bc4`).
    #[must_use]
    pub fn level(&self, distance: f32, volume: f32) -> Option<f32> {
        if distance.is_nan() || distance >= self.outer {
            return None;
        }
        let fade = if distance <= self.inner {
            0.0
        } else {
            (distance - self.inner) / (self.outer - self.inner)
        };
        let step = ((volume * (1.0 - fade)).clamp(0.0, 1.0) * 255.0).floor();
        Some((step / 255.0).powf(self.exponent))
    }

    /// Where a request posted at `volume` is heard from at `at`, [`None`] out of range.
    #[must_use]
    pub fn heard(&self, at: Vec3, volume: f32, listener: &Listener) -> Option<Where> {
        let placed = Emitter {
            position: at.to_array(),
            radius: f32::MAX,
            cone: None,
        }
        .place(listener, 1.0)?;
        Some(Where {
            gain: self.level(placed.distance, volume)?,
            pan: Some(placed.pan),
            front: placed.front,
        })
    }
}

/// How far a held cue is heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Reach {
    /// The radius of an [`Emitter`], with its curve.
    Radius(f32),
    /// An authored range.
    Authored(Range),
}

impl Reach {
    /// Where a voice at `at` is heard from: no gain and no pan out of range.
    pub(super) fn heard(self, at: Vec3, listener: &Listener) -> Where {
        match self {
            Self::Radius(radius) => super::travel::heard(at, radius, listener),
            Self::Authored(range) => range.heard(at, 1.0, listener).unwrap_or(Where {
                gain: 0.0,
                pan: None,
                front: 1.0,
            }),
        }
    }

    /// Whether the cue stops out of range and starts over on the way back, as against playing on
    /// unheard.
    pub(super) fn stops_out_of_range(self) -> bool {
        matches!(self, Self::Authored(_))
    }
}

/// What carries a one-shot and how far it is heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Carrier {
    /// The emitter of the craft that raised it.
    Craft(Range),
    /// An emitter that stands where the cue was raised.
    Point(Range),
    /// The emitter of another craft that raised it; the local player's has none.
    CraftUnlessPlayer(Range),
    /// No emitter: posted straight to the manager, full level and centred.
    Manager,
    /// [`Self::Manager`] for the local player's craft; another craft's is not posted.
    PlayerManager,
    /// The projectile the cue launches.
    Shot(ShotRanges),
}

/// A launched projectile's ranges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ShotRanges {
    pub(super) charging: Range,
    pub(super) flying: Range,
    pub(super) ended: Range,
}

/// A title's emitter ranges, read from its own file.
#[derive(Debug, Clone)]
pub struct Ranges {
    cues: BTreeMap<Cue, Carrier>,
    engine: Range,
}

impl Ranges {
    /// `table` resolved against the text of its file.
    #[must_use]
    pub fn read(table: &EmitterRanges, xml: &str) -> Self {
        let radii = audio_config::emitter_radii(xml);
        let gamma = audio_config::global_gamma(xml).unwrap_or(1.0);
        let fixed = |range| Range::new(range, gamma);
        let named = |name: &str| {
            let row = radii.iter().rev().find(|row| row.name == name);
            fixed(row.map_or(table.compiled, |row| EmitterRange {
                inner: row.inner,
                outer: row.outer,
            }))
        };
        let cues = (Cue::ALL.into_iter())
            .chain(Cue::HD_CONTACT)
            .chain(Cue::HD_DESTROYED)
            .chain(Cue::DETONATOR)
            .chain([
                Cue::CannonHeavy,
                Cue::SpeedupPadTeam,
                Cue::WeaponPadActivate,
                Cue::WeaponPadOffensive,
                Cue::WeaponPadDefensive,
            ]);
        let cues = cues.filter_map(|cue| {
            let (_, emitter) = table.cues.iter().find(|(name, _)| *name == cue.name())?;
            let carrier = match *emitter {
                CueEmitter::Craft => Carrier::Craft(named(table.craft)),
                CueEmitter::CraftUnlessPlayer => Carrier::CraftUnlessPlayer(named(table.craft)),
                CueEmitter::Own(name) => Carrier::Point(named(name)),
                CueEmitter::CraftOwn(name) => Carrier::Craft(named(name)),
                CueEmitter::Manager => Carrier::Manager,
                CueEmitter::PlayerManager => Carrier::PlayerManager,
                CueEmitter::Shot(shot) => Carrier::Shot(ShotRanges {
                    charging: shot.charging.map_or_else(|| named(shot.flying), fixed),
                    flying: named(shot.flying),
                    ended: named(shot.ended),
                }),
            };
            Some((cue, carrier))
        });
        Self {
            cues: cues.collect(),
            engine: named(table.engine),
        }
    }
}

impl Banks {
    /// Takes `table`'s rows from `xml`, the text of its file. Without this call every cue keeps
    /// [`Cue::radius`](CueTables::radius).
    pub fn set_emitter_ranges(&mut self, table: &EmitterRanges, xml: &str) {
        self.ranges = Some(std::sync::Arc::new(Ranges::read(table, xml)));
    }

    /// What carries `cue` and how far it is heard, where the title authors it.
    pub(super) fn carrier(&self, cue: Cue) -> Option<Carrier> {
        self.ranges.as_ref()?.cues.get(&cue).copied()
    }

    /// The range of `cue` while what carries it is under way; [`None`] where the title authors
    /// none or this port does not know which.
    #[must_use]
    pub fn range(&self, cue: Cue) -> Option<Range> {
        Some(match self.carrier(cue)? {
            Carrier::Manager | Carrier::PlayerManager => return None,
            Carrier::Craft(range) | Carrier::Point(range) | Carrier::CraftUnlessPlayer(range) => {
                range
            }
            Carrier::Shot(shot) => shot.flying,
        })
    }

    /// The range of the emitter a craft's engine cues are posted on.
    #[must_use]
    pub fn engine_range(&self) -> Option<Range> {
        Some(self.ranges.as_ref()?.engine)
    }

    /// How far held `cue` is heard.
    pub(super) fn reach(&self, cue: Cue) -> Reach {
        self.range(cue)
            .map_or_else(|| Reach::Radius(cue.radius()), Reach::Authored)
    }
}

#[cfg(test)]
mod tests;

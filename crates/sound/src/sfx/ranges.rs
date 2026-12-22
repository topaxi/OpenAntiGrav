//! How far a cue is heard: an authored range where the title has them
//! ([`oag_title::EmitterRanges`]), else the radius and curve of [`oag_audio::Emitter`].
//!
//! A title with `<Gamma>` `<Ship>` bends the curve of the craft's emitter by how many craft are
//! audible (`docs/ghidra/functions/ps3-hdfury-eu/emitter-range.md`, "The level").
//!
//! The law of an authored range is 2048's
//! (`docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md`, "The level"): full level up to the
//! inner distance, straight down to nothing at the outer one, then the title's volume curve.

use std::collections::BTreeMap;

use oag_audio::{Emitter, Listener};
use oag_core::math::Vec3;
use oag_tables::audio_config;
use oag_title::{CueEmitter, EmitterRange, EmitterRanges, RangeSource};

use super::layers::Where;
use super::{Banks, Cue, CueTables};

/// One authored range and the curve over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    inner: f32,
    outer: f32,
    /// One over the authored `<Gamma>`.
    exponent: f32,
    /// Whether it is the craft's emitter, whose curve [`ShipGamma`] replaces.
    ship: bool,
}

/// The title's `<Gamma>` `<Ship>` pair over the ships' own emitter range.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ShipGamma {
    alone: f32,
    crowded: f32,
    craft: EmitterRange,
}

impl ShipGamma {
    /// The exponent with `craft` heard from `listener`: the sum of every craft's share of its own
    /// range, less one, over the seven others (`0x003008c8`).
    fn exponent(&self, listener: &Listener, craft: &[Option<(Vec3, f32)>]) -> f32 {
        let EmitterRange { inner, outer } = self.craft;
        let sum: f32 = craft
            .iter()
            .flatten()
            .filter_map(|&(at, _)| {
                let placed = Emitter {
                    position: at.to_array(),
                    radius: f32::MAX,
                    cone: None,
                }
                .place(listener, 1.0)?;
                Some(1.0 - ((placed.distance - inner) / (outer - inner)).clamp(0.0, 1.0))
            })
            .sum();
        let audible = (sum - 1.0).clamp(0.0, 7.0);
        1.0 / (self.alone + (self.crowded - self.alone) * audible / 7.0)
    }
}

impl Range {
    /// `range` under the authored `gamma`.
    #[must_use]
    pub fn new(range: EmitterRange, gamma: f32) -> Self {
        Self {
            inner: range.inner,
            outer: range.outer,
            exponent: 1.0 / gamma,
            ship: false,
        }
    }

    /// This range on the craft's emitter.
    fn on_a_craft(self) -> Self {
        Self { ship: true, ..self }
    }

    /// This range under the ships' own curve, `exponent` of this tick.
    #[must_use]
    pub(super) fn under(self, exponent: Option<f32>) -> Self {
        match exponent {
            Some(exponent) if self.ship => Self { exponent, ..self },
            _ => self,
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

    /// [`Range::under`] for an authored one.
    pub(super) fn under(self, exponent: Option<f32>) -> Self {
        match self {
            Self::Authored(range) => Self::Authored(range.under(exponent)),
            radius => radius,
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
    ship_gamma: Option<ShipGamma>,
}

impl Ranges {
    /// `table` resolved against the text of its file, which is not read for one whose ranges
    /// are the executable's.
    #[must_use]
    pub fn read(table: &EmitterRanges, xml: &str) -> Self {
        let radii = audio_config::emitter_radii(xml);
        let gamma = match table.source {
            RangeSource::File(_) => audio_config::global_gamma(xml).unwrap_or(1.0),
            RangeSource::Executable { gamma } => gamma,
        };
        let fixed = |range| Range::new(range, gamma);
        let pair = |name: &str| {
            let own = || {
                let entry = table.fixed.iter().find(|(entry, _)| *entry == name);
                entry.map_or(table.compiled, |&(_, range)| range)
            };
            let row = radii.iter().rev().find(|row| row.name == name);
            row.map_or_else(own, |row| EmitterRange {
                inner: row.inner,
                outer: row.outer,
            })
        };
        let named = |name: &str| fixed(pair(name));
        let ship_gamma = table
            .ship_gamma
            .then(|| audio_config::ship_gamma(xml))
            .flatten()
            .map(|(alone, crowded)| ShipGamma {
                alone,
                crowded,
                craft: pair(table.craft),
            });
        let cues = (Cue::ALL.into_iter())
            .chain(Cue::HD_CONTACT)
            .chain(Cue::HD_DESTROYED)
            .chain(Cue::DETONATOR)
            .chain([
                Cue::CannonHeavy,
                Cue::ShipExplosionSmall,
                Cue::ShipExplosionSmallPlayer,
                Cue::ShipDestroyedLine,
                Cue::SpeedupPadTeam,
                Cue::WeaponPadActivate,
                Cue::WeaponPadOffensive,
                Cue::WeaponPadDefensive,
            ]);
        let cues = cues.filter_map(|cue| {
            let (_, emitter) = table.cues.iter().find(|(name, _)| *name == cue.name())?;
            let carrier = match *emitter {
                CueEmitter::Craft => Carrier::Craft(named(table.craft).on_a_craft()),
                CueEmitter::CraftUnlessPlayer => {
                    Carrier::CraftUnlessPlayer(named(table.craft).on_a_craft())
                }
                CueEmitter::Own(name) => Carrier::Point(named(name)),
                CueEmitter::CraftOwn(name) => Carrier::Craft(named(name).on_a_craft()),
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
            engine: named(table.engine).on_a_craft(),
            ship_gamma,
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

    /// The exponent of the ships' own curve this tick; [`None`] where the title has none.
    pub(super) fn ship_exponent(
        &self,
        listener: &Listener,
        craft: &[Option<(Vec3, f32)>],
    ) -> Option<f32> {
        let gamma = self.ranges.as_ref()?.ship_gamma?;
        Some(gamma.exponent(listener, craft))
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

//! [`Shots`]: the one-shots that follow their emitter, on a title with authored emitter ranges.
//!
//! 2048 levels and places every request of an emitter once a frame from where the emitter is
//! then, and stops a one-shot for good the frame its emitter is out of range
//! (`docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md`, "One frame of an emitter"). The
//! test and the level are of the present positions and not of elapsed time, so they are asked
//! once a tick here, at twice the original's rate, with nothing to convert.

use oag_audio::mixer::Bus;
use oag_audio::{Listener, Mixer, VoiceId};
use oag_core::math::Vec3;
use oag_weapons::projectile::{MAX_PROJECTILES, Projectile};

use super::layers::{self, CueVoice, RearPan, Where};
use super::ranges::{Carrier, Range, ShotRanges};
use super::{Cue, CueEvent};

/// Where everything a one-shot can ride is this tick.
#[derive(Debug, Clone, Copy)]
pub(super) struct Scene<'a> {
    pub(super) listener: &'a Listener,
    pub(super) craft: &'a [Option<(Vec3, f32)>],
    pub(super) projectiles: &'a [Projectile; MAX_PROJECTILES],
    /// The exponent of the ships' own curve this tick, where the title has one.
    pub(super) ship_exponent: Option<f32>,
}

/// What a one-shot's emitter is fixed to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum On {
    Craft(usize),
    Point(Vec3),
    Projectile(Ride),
}

/// The projectile a launch cue rides, told apart from a later one in the same slot.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ride {
    slot: usize,
    owner: u8,
    weapon: oag_tables::weapons::Weapon,
    /// Its time left when last seen, which only falls.
    lifetime: f32,
    /// Where it was last seen.
    at: Vec3,
    ranges: ShotRanges,
}

impl Ride {
    /// The shot this one launched, if it still flies.
    fn seen(self, projectiles: &[Projectile; MAX_PROJECTILES]) -> Option<(Self, Range)> {
        let shot = &projectiles[self.slot];
        let same = shot.kind == Some(self.weapon)
            && shot.owner == self.owner
            && shot.lifetime <= self.lifetime;
        same.then(|| {
            let range = if shot.charge > 0.0 {
                self.ranges.charging
            } else {
                self.ranges.flying
            };
            let now = Self {
                lifetime: shot.lifetime,
                at: shot.position,
                ..self
            };
            (now, range)
        })
    }
}

/// One voice and the authored angle it keeps around the emitter.
#[derive(Debug, Clone, Copy)]
struct Voice {
    id: VoiceId,
    angle: i32,
    rear: RearPan,
}

/// The voices of one play, to be placed again while they sound.
#[derive(Debug)]
pub(super) struct Ringing {
    voices: Vec<Voice>,
    panned: bool,
}

impl Ringing {
    /// Plays `voices` at `at`; [`None`] where none of them started.
    pub(super) fn start(
        mixer: &mut Mixer,
        voices: &[CueVoice],
        bus: Bus,
        at: Where,
    ) -> Option<Self> {
        let panned = voices.iter().any(|v| v.angle != 0);
        let started = layers::start_each(mixer, voices, bus, at, panned);
        let grouped = voices.iter().filter(|v| v.sound.group_limited()).count() > 1;
        let voices: Vec<Voice> = (started.ids.iter().zip(voices))
            .filter_map(|(id, voice)| {
                Some(Voice {
                    id: (*id)?,
                    angle: voice.angle,
                    rear: voice.rear,
                })
            })
            .collect();
        if grouped {
            let ids: Vec<VoiceId> = voices.iter().map(|v| v.id).collect();
            mixer.group(&ids);
        }
        (!voices.is_empty()).then_some(Self { voices, panned })
    }

    /// Places every voice that still sounds at `at`, or ends them all where that is nowhere.
    /// Whether any is left.
    pub(super) fn place(&mut self, mixer: &mut Mixer, at: Option<Where>) -> bool {
        self.voices.retain(|voice| mixer.is_playing(voice.id));
        let Some(at) = at else {
            for voice in self.voices.drain(..) {
                mixer.stop(voice.id);
            }
            return false;
        };
        for voice in &self.voices {
            mixer.set_gain(voice.id, at.gain);
            let pan = layers::pan_for(at, voice.angle, self.panned, voice.rear);
            mixer.set_pan(voice.id, pan);
            mixer.set_front(voice.id, at.front);
        }
        !self.voices.is_empty()
    }
}

/// One play of a cue.
#[derive(Debug)]
struct Shot {
    ringing: Ringing,
    on: On,
    range: Range,
    /// The level its game posted it at.
    volume: f32,
}

/// What a cue is started with.
pub(super) struct Start<'a> {
    pub(super) event: CueEvent,
    pub(super) voices: &'a [CueVoice],
    pub(super) bus: Bus,
    pub(super) volume: f32,
}

/// Every one-shot that follows its emitter.
#[derive(Debug, Default)]
pub(super) struct Shots {
    live: Vec<Shot>,
}

impl Shots {
    /// Plays `start` on `carrier`'s emitter. Nothing starts out of range: the original starts one
    /// on an emitter it has not looked at yet and ends it the same frame.
    pub(super) fn start(
        &mut self,
        mixer: &mut Mixer,
        start: &Start<'_>,
        carrier: Carrier,
        scene: &Scene<'_>,
    ) {
        let Some((on, range)) = self.emitter(start.event, carrier, scene) else {
            return;
        };
        let heard = range.under(scene.ship_exponent);
        let Some(at) =
            position(on, scene).and_then(|at| heard.heard(at, start.volume, scene.listener))
        else {
            return;
        };
        if let Some(ringing) = Ringing::start(mixer, start.voices, start.bus, at) {
            self.live.push(Shot {
                ringing,
                on,
                range,
                volume: start.volume,
            });
        }
    }

    /// The emitter `event` is posted on and its range now; [`None`] for a craft that is not there
    /// or a point cue with no point.
    fn emitter(&self, event: CueEvent, carrier: Carrier, scene: &Scene<'_>) -> Option<(On, Range)> {
        let slot = usize::from(event.slot);
        match carrier {
            Carrier::Craft(range) | Carrier::CraftUnlessPlayer(range) => {
                Some((On::Craft(slot), range))
            }
            Carrier::Point(range) => Some((On::Point(event.point?), range)),
            Carrier::Manager | Carrier::PlayerManager => None,
            Carrier::Shot(ranges) => {
                let weapon = launched(event.cue)?;
                let ridden = |at: usize, shot: &Projectile| {
                    self.live.iter().any(|live| match live.on {
                        On::Projectile(ride) => ride.slot == at && shot.lifetime <= ride.lifetime,
                        _ => false,
                    })
                };
                let newest = scene
                    .projectiles
                    .iter()
                    .enumerate()
                    .filter(|(at, shot)| {
                        shot.kind == Some(weapon) && shot.owner == event.slot && !ridden(*at, shot)
                    })
                    .reduce(|best, next| {
                        if next.1.lifetime > best.1.lifetime {
                            next
                        } else {
                            best
                        }
                    });
                let Some((at, shot)) = newest else {
                    // Gone in the tick it was fired: it ended where it started, off the craft.
                    let (at, _) = (*scene.craft.get(slot)?)?;
                    return Some((On::Point(at), ranges.ended));
                };
                let ride = Ride {
                    slot: at,
                    owner: shot.owner,
                    weapon,
                    lifetime: shot.lifetime,
                    at: shot.position,
                    ranges,
                };
                ride.seen(scene.projectiles)
                    .map(|(ride, range)| (On::Projectile(ride), range))
            }
        }
    }

    /// One tick: levels and places every one-shot from where its emitter is now, and ends the
    /// ones whose emitter is out of range.
    pub(super) fn follow(&mut self, mixer: &mut Mixer, scene: &Scene<'_>) {
        self.live.retain_mut(|shot| {
            if let On::Projectile(ride) = shot.on {
                (shot.on, shot.range) = match ride.seen(scene.projectiles) {
                    Some((ride, range)) => (On::Projectile(ride), range),
                    None => (On::Point(ride.at), ride.ranges.ended),
                };
            }
            // A craft that has left the grid: what becomes of its emitter is unread, so its
            // sounds ring out as they were last heard.
            let Some(at) = position(shot.on, scene) else {
                return false;
            };
            let range = shot.range.under(scene.ship_exponent);
            let place = range.heard(at, shot.volume, scene.listener);
            shot.ringing.place(mixer, place)
        });
    }
}

fn position(on: On, scene: &Scene<'_>) -> Option<Vec3> {
    match on {
        On::Craft(slot) => Some((*scene.craft.get(slot)?)?.0),
        On::Point(at) => Some(at),
        On::Projectile(ride) => Some(ride.at),
    }
}

/// The weapon whose projectile a launch cue rides.
fn launched(cue: Cue) -> Option<oag_tables::weapons::Weapon> {
    use oag_tables::weapons::Weapon;
    match cue {
        Cue::Rocket => Some(Weapon::Rocket),
        Cue::Missile => Some(Weapon::Missile),
        Cue::Plasma => Some(Weapon::Plasma),
        _ => None,
    }
}

#[cfg(test)]
mod tests;

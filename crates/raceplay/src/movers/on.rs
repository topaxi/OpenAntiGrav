//! The parts, their starts, and what a race does with a craft one of them has caught.

use std::sync::Arc;

use oag_core::math::{Quat, Vec3};
use oag_physics::collide::moving::{Keys, Part, Path, Start};
use oag_physics::collide::{Aabb, Raycaster};
use oag_physics::{CollisionWorld, CraftState, Ray, WallResponse};
use oag_trackfile::moving::{Mover as Authored, Trapped};
use oag_trackfile::{Track, art::motion::Repeat};

use super::gates::{Gates, Held};
use crate::{Race, RaceSim, respawn::RespawnCause};

/// How far outside the whole way of a part a place still counts as in it, in world units: about
/// a craft's length. **Chosen.**
const ROOM: f32 = 12.0;

/// How far under a craft a floor still carries it, in world units: well over the height any craft
/// hovers at. **Chosen.**
const UNDER: f32 = 20.0;

/// One animation.
#[derive(Debug, Clone, PartialEq)]
struct Mover {
    /// `channel_key` of its name.
    name: u32,
    /// The motion its first part has; every part of it has the same length.
    clock: Path,
    /// Its length in the seconds of the file.
    seconds: f32,
    on: Option<Trigger>,
}

/// What starts an animation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Trigger {
    /// Its place in [`Movers::starts`].
    index: usize,
    channel: u32,
    value: Option<f32>,
    /// Whether it plays again once it has ended.
    again: bool,
}

/// What moves on the circuit.
#[derive(Debug, Clone, Default)]
pub struct Movers {
    movers: Arc<[Mover]>,
    trapped: Trapped,
    /// A box round everywhere each part gets to.
    ways: Arc<[Aabb]>,
    /// The tick each triggered animation started at.
    starts: Vec<Option<u64>>,
    pub(crate) gates: Arc<Gates>,
    /// Which craft a gate holds up this tick. Written before anything reads it in every tick.
    pub(crate) held: Held,
}

impl Movers {
    /// The collision world of `track` with everything that moves on it, and what moves it. The
    /// track is left with its colliders standing where they start, for whoever draws or measures
    /// them.
    #[must_use]
    pub fn take(track: &mut Track) -> (CollisionWorld, Self) {
        let authored = track.movers.clone();
        let moving: Vec<usize> = authored
            .iter()
            .flat_map(|mover| mover.parts.iter().map(|part| part.node))
            .collect();
        let still: Vec<_> = track
            .nodes
            .iter()
            .enumerate()
            .filter(|(index, _)| !moving.contains(index))
            .map(|(_, node)| node.clone())
            .collect();
        let world = oag_gameplay::collision::collision_world(&still);
        let (mut parts, mut movers, mut triggers) = (Vec::new(), Vec::new(), 0);
        for mover in &authored {
            let seconds = track.mover_seconds(mover);
            let on = mover.on.as_deref().map(|channel| {
                triggers += 1;
                Trigger {
                    index: triggers - 1,
                    channel: oag_ext_abi::channel_key(channel),
                    value: mover.on_value,
                    again: mover.plays_again(&track.nodes),
                }
            });
            let start = on.map_or(Start::Clock, |on| Start::Trigger(on.index));
            for (path, part) in mover
                .parts
                .iter()
                .map(|part| (path(mover, part, seconds), part))
            {
                let node = &track.nodes[part.node];
                for soup in
                    oag_gameplay::collision::collision_world(std::slice::from_ref(node)).colliders()
                {
                    parts.push(Part::new(soup.clone(), path.clone(), start).carrying(part.carries));
                }
            }
            let Some(first) = mover.parts.first() else {
                continue;
            };
            movers.push(Mover {
                name: oag_ext_abi::channel_key(&mover.name),
                clock: path(mover, first, seconds),
                seconds,
                on,
            });
        }
        let ways = parts.iter().map(way).collect();
        let taken = Self {
            movers: movers.into(),
            trapped: track.trapped,
            ways,
            starts: vec![None; triggers],
            ..Self::default()
        };
        track.stand_still();
        (world.with_parts(parts), taken)
    }

    /// The tick each triggered animation started at, `None` for one nobody has started.
    #[must_use]
    pub fn starts(&self) -> &[Option<u64>] {
        &self.starts
    }

    #[cfg(test)]
    pub(crate) fn forget_starts(&mut self) {
        self.starts.fill(None);
    }

    #[cfg(test)]
    pub(crate) fn first_name(&self) -> u32 {
        self.movers[0].name
    }

    /// Whether what never changes is the very allocation `other` holds.
    #[cfg(test)]
    pub(crate) fn shares_constant_half_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.movers, &other.movers)
            && Arc::ptr_eq(&self.ways, &other.ways)
            && Arc::ptr_eq(&self.gates, &other.gates)
    }

    /// Whether anything on the circuit waits for a trigger.
    pub(crate) fn any_triggered(&self) -> bool {
        !self.starts.is_empty()
    }

    /// Where the lines the drivers follow meet something that moves.
    pub(crate) fn see_the_gates(
        &mut self,
        collision: &CollisionWorld,
        ring: &oag_ai::Line,
        routes: &[crate::routes::RouteLine],
    ) {
        self.gates = Arc::new(Gates::on(collision, &self.ways, ring, routes));
    }

    /// What of the moving parts belongs in the circuit's fingerprint: their shapes, their paths
    /// and what starts them, and not where they are. Nothing for a circuit without any.
    pub(crate) fn hash_circuit(&self, world: &CollisionWorld, text: &mut impl std::fmt::Write) {
        if !self.movers.is_empty() {
            let _ = write!(text, "{:?}{:?}", world.parts(), self.movers);
        }
    }

    /// The rule for a craft that is caught, for the fingerprint of the race's rules.
    pub(crate) fn hash_rules(&self, text: &mut impl std::fmt::Write) {
        if !self.movers.is_empty() {
            let _ = write!(text, "{:?}", self.trapped);
        }
    }

    /// The starts, for the state's hash. Nothing for a circuit without a trigger.
    pub(crate) fn hash_starts(&self, hasher: &mut oag_core::hash::StateHasher) {
        for start in &self.starts {
            // A start is never at tick 0: a trigger is heard in the tick before it.
            hasher.write_u64(start.unwrap_or(0));
        }
    }

    /// How many seconds into itself the animation called `name` (its key) is in a draw `share` of
    /// the way from the tick before `tick` to it; `None` for one that moves no collision.
    #[cfg(feature = "view")]
    pub(crate) fn seconds_into(&self, name: u32, tick: u64, share: f32) -> Option<f32> {
        let mover = self.movers.iter().find(|mover| mover.name == name)?;
        let elapsed = match mover.on {
            None => tick,
            Some(on) => match self.starts[on.index] {
                Some(start) => tick.saturating_sub(start),
                None => 0,
            },
        };
        // From the tick before to this one, never back over the end of a loop.
        let before = mover.clock.phase(elapsed.saturating_sub(1)) as f32;
        let into = before + if elapsed > 0 { share } else { 0.0 };
        let ticks = mover.clock.ticks() as f32;
        Some(into.min(ticks) / ticks * mover.seconds)
    }
}

/// The physics' form of a part's motion.
fn path(mover: &Authored, part: &oag_trackfile::moving::Part, seconds: f32) -> Path {
    Path::new(Keys {
        at: Vec3::from_array(part.translation),
        turn: Quat::from_array(part.rotation),
        moves: (part.moves.iter())
            .map(|&(at, to)| (at, Vec3::from_array(to)))
            .collect(),
        turns: (part.turns.iter())
            .map(|&(at, to)| (at, Quat::from_array(to)))
            .collect(),
        seconds,
        repeats: mover.repeat == Repeat::Loop,
    })
}

/// A box round everywhere `part` gets to.
fn way(part: &Part) -> Aabb {
    let mut way = Aabb::EMPTY;
    for tick in 0..=part.path().ticks() {
        let round = part.bounds_at(tick.min(part.path().ticks()));
        way.expand(round.min);
        way.expand(round.max);
    }
    way
}

/// `bounds` with [`ROOM`] on every side.
pub(super) fn with_room(bounds: &Aabb) -> Aabb {
    Aabb {
        min: bounds.min - Vec3::splat(ROOM),
        max: bounds.max + Vec3::splat(ROOM),
    }
}

impl RaceSim {
    /// Moves everything on by the tick that is about to run: a craft ends that tick beside the
    /// parts as they stand then.
    pub(crate) fn move_parts(&mut self) {
        self.place_parts(self.world.tick + 1);
    }

    /// Puts everything where it stands at the race's tick, for a race that was given a state.
    pub(crate) fn settle_parts(&mut self) {
        self.place_parts(self.world.tick);
    }

    fn place_parts(&mut self, tick: u64) {
        if !self.movers.movers.is_empty() {
            self.collision.move_parts_to(tick, &self.movers.starts);
        }
    }

    /// Starts what this tick's events start, at the end of the tick, when the last of them is in.
    /// An animation that is running, or that has ended and plays once, hears nothing.
    pub(crate) fn start_movers(&mut self) {
        let tick = self.world.tick;
        let Movers { movers, starts, .. } = &mut self.movers;
        for mover in movers.iter() {
            let Some(on) = mover.on else {
                continue;
            };
            if self.extensions.last_fired(on.channel, on.value) != Some(tick) {
                continue;
            }
            let free = starts[on.index]
                .is_none_or(|start| on.again && tick + 1 >= start + mover.clock.ticks());
            if free {
                starts[on.index] = Some(tick + 1);
            }
        }
    }

    /// Takes another machine's starts, for the state it sent.
    pub(crate) fn adopt_starts(&mut self, starts: Vec<Option<u64>>) {
        self.movers.starts = starts;
        self.settle_parts();
    }

    /// Whether something that moves gets to `position`, now or later.
    pub(crate) fn in_the_way(&self, position: Vec3) -> bool {
        let here = Aabb::from_segment(position, position);
        (self.movers.ways.iter()).any(|way| with_room(way).overlaps(&here))
    }

    /// Whether craft `slot` may lay no crumb where it is: something moves there, or where a reset
    /// to the crumb would put it.
    pub(crate) fn no_place_for_a_crumb(&self, slot: usize) -> bool {
        if self.movers.ways.is_empty() {
            return false;
        }
        let position = self.world.ships[slot].physics.body.position;
        self.breadcrumbs[slot].due(position)
            && (self.in_the_way(position)
                || crate::breadcrumbs::relocate(&self.spline, position, 0.0)
                    .is_some_and(|put| self.in_the_way(put.pose.position)))
    }

    /// Whether craft `slot` hovers over a floor that moves.
    pub(crate) fn on_a_moving_floor(&self, slot: usize) -> bool {
        if self.movers.ways.is_empty() {
            return false;
        }
        let body = &self.world.ships[slot].physics.body;
        let down = body.orientation * Vec3::NEG_Y;
        self.collision
            .raycast(Ray::new(body.position, down, UNDER), None, false)
            .is_some_and(|floor| self.collision.motion(floor.collider, floor.point).is_some())
    }
}

impl Race {
    /// Takes craft `slot` away in the tick a part has left it no room (`wall`), as the track's
    /// author chose: put back on the road, or destroyed with nobody to credit. No cooldown holds
    /// this back, since the part goes on through where the craft was. Whether it was caught.
    pub(crate) fn take_the_caught_away(
        &mut self,
        slot: usize,
        wall: &WallResponse,
        sample_index: Option<usize>,
    ) -> bool {
        let sim = &mut self.core.sim;
        let physics = &mut sim.world.ships[slot].physics;
        if !wall.caught || physics.craft_state != CraftState::Racing {
            return false;
        }
        if sim.movers.trapped == Trapped::Destroyed && sim.damage_rules().damage {
            sim.last_damager[slot] = None;
            oag_physics::damage::destroy(&mut sim.world.ships[slot].physics);
        } else {
            sim.last_respawn_cause[slot] = Some(RespawnCause::Caught);
            self.reset(slot, sample_index);
        }
        true
    }
}

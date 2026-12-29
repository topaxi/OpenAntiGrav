//! The parts, their starts, and what a race does with a craft one of them has caught.

use std::sync::Arc;

use oag_core::math::{Quat, Vec3};
use oag_gameplay::{Controller, MAX_SHIPS};
use oag_physics::collide::moving::{Keys, Part, Path, Run, Start, Way};
use oag_physics::collide::{Aabb, Raycaster};
use oag_physics::{CollisionWorld, CraftState, Ray, WallResponse};
use oag_trackfile::Track;
use oag_trackfile::art::motion::Repeat;
use oag_trackfile::moving::{Mover as Authored, Trapped};

use super::gates::{Gates, Held, Order};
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
    /// Its place in [`Movers::runs`] and [`Movers::backs`].
    index: usize,
    channel: u32,
    value: Option<f32>,
    /// Whether it plays again once it has ended.
    again: bool,
}

/// What sends an animation back.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Back {
    channel: u32,
    value: Option<f32>,
    /// How many ticks a craft waits at it before it opens by itself; `None` for never.
    gives_way: Option<u32>,
}

/// How far each triggered animation has got.
pub(crate) type Runs = Vec<Run>;

/// What moves on the circuit.
#[derive(Debug, Clone, Default)]
pub struct Movers {
    movers: Arc<[Mover]>,
    trapped: Trapped,
    /// A box round everywhere each part gets to.
    ways: Arc<[Aabb]>,
    /// How far each triggered animation has got.
    runs: Runs,
    /// What sends each of them back.
    backs: Arc<[Option<Back>]>,
    /// What the race sends on the track's channels by itself.
    pub(super) sends: Arc<[super::sends::Row]>,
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
        let (mut parts, mut movers, mut backs) = (Vec::new(), Vec::new(), Vec::new());
        for mover in &authored {
            let seconds = track.mover_seconds(mover);
            let on = mover.on.as_deref().map(|channel| {
                backs.push(mover.back.as_ref().map(|back| Back {
                    channel: oag_ext_abi::channel_key(&back.on),
                    value: back.value,
                    gives_way:
                        (back.gives_way > 0.0).then(|| {
                            (back.gives_way * oag_core::TickRate::DEFAULT.hz() as f32) as u32
                        }),
                }));
                Trigger {
                    index: backs.len() - 1,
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
            runs: vec![Run::default(); backs.len()],
            backs: backs.into(),
            sends: track.sends.iter().map(super::sends::Row::of).collect(),
            ..Self::default()
        };
        track.stand_still();
        (world.with_parts(parts), taken)
    }

    /// How far each triggered animation has got.
    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// The runs as words, for a hash and for another machine: the tick of the last order (0 for
    /// none), and for one that can go back how far it was then and which way it went.
    pub(crate) fn words(&self) -> impl Iterator<Item = u64> + '_ {
        self.runs.iter().zip(&*self.backs).flat_map(|(run, back)| {
            let turned = back.is_some().then(|| run.turned_words());
            std::iter::once(run.started_word()).chain(turned.into_iter().flatten())
        })
    }

    /// The runs of another machine's [`Self::words`] at `tick`; `None` for words no race here has.
    pub(crate) fn runs_of(&self, words: &[u64], tick: u64) -> Option<Runs> {
        let mut words = words.iter().copied();
        let mut runs = Vec::with_capacity(self.runs.len());
        for mover in &*self.movers {
            let Some(on) = mover.on else { continue };
            let since = words.next().filter(|&since| since <= tick + 1)?;
            runs.push(if self.backs[on.index].is_some() {
                let turned = [words.next()?, words.next()?];
                Run::from_words(since, turned, mover.clock.ticks())?
            } else if since == 0 {
                Run::default()
            } else {
                Run::started(since)
            });
        }
        words.next().is_none().then_some(runs)
    }

    #[cfg(test)]
    pub(crate) fn forget_runs(&mut self) {
        self.runs.fill(Run::default());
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
            && Arc::ptr_eq(&self.backs, &other.backs)
            && Arc::ptr_eq(&self.sends, &other.sends)
            && Arc::ptr_eq(&self.gates, &other.gates)
    }

    /// How many ticks a craft waits before the animation follows `order` by itself; `None` for
    /// never.
    pub(super) fn gives_way(&self, order: Order) -> Option<u32> {
        self.backs[order.run]?.gives_way
    }

    /// Whether anything gives way at all.
    pub(super) fn any_gives_way(&self) -> bool {
        (self.backs.iter().flatten()).any(|back| back.gives_way.is_some())
    }

    /// Whether anything on the circuit waits for a trigger.
    pub(crate) fn any_triggered(&self) -> bool {
        !self.runs.is_empty()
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
    /// and what starts them, and not where they are; and what the race sends by itself. Nothing for a
    /// circuit without either.
    pub(crate) fn hash_circuit(&self, world: &CollisionWorld, text: &mut impl std::fmt::Write) {
        if !self.movers.is_empty() {
            let _ = write!(text, "{:?}{:?}", world.parts(), self.movers);
        }
        // Apart, so that a circuit where nothing goes back has the fingerprint it had.
        if self.backs.iter().any(Option::is_some) {
            let _ = write!(text, "{:?}", self.backs);
        }
        if !self.sends.is_empty() {
            let _ = write!(text, "{:?}", self.sends);
        }
    }

    /// The rule for a craft that is caught, for the fingerprint of the race's rules.
    pub(crate) fn hash_rules(&self, text: &mut impl std::fmt::Write) {
        if !self.movers.is_empty() {
            let _ = write!(text, "{:?}", self.trapped);
        }
    }

    /// The runs, for the state's hash. Nothing for a circuit without a trigger.
    pub(crate) fn hash_runs(&self, hasher: &mut oag_core::hash::StateHasher) {
        // An order is never at tick 0: a trigger is heard in the tick before it.
        for word in self.words() {
            hasher.write_u64(word);
        }
    }

    /// How many seconds into itself the animation called `name` (its key) is in a draw `share` of
    /// the way from the tick before `tick` to it; `None` for one that moves no collision.
    #[cfg(feature = "view")]
    pub(crate) fn seconds_into(&self, name: u32, tick: u64, share: f32) -> Option<f32> {
        let mover = self.movers.iter().find(|mover| mover.name == name)?;
        let elapsed = |tick| {
            mover
                .on
                .map_or(tick, |on| self.runs[on.index].elapsed(tick))
        };
        let (before, now) = (elapsed(tick.saturating_sub(1)), elapsed(tick));
        let into = mover.clock.phase(before) as f32;
        let into = match now.cmp(&before) {
            std::cmp::Ordering::Less => into - share,
            std::cmp::Ordering::Equal => into,
            // On past the end of a loop, and not back over it to its beginning.
            std::cmp::Ordering::Greater => into + share,
        };
        let ticks = mover.clock.ticks() as f32;
        Some(into.clamp(0.0, ticks) / ticks * mover.seconds)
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
    fn settle_parts(&mut self) {
        self.place_parts(self.world.tick);
    }

    fn place_parts(&mut self, tick: u64) {
        if !self.movers.movers.is_empty() {
            self.collision.move_parts_to(tick, &self.movers.runs);
        }
    }

    /// Starts and turns round what this tick's events do, at the end of the tick, when the last of
    /// them is in. An animation that something sends back goes where it is told from wherever it
    /// is, on where both are told in one tick. Any other hears nothing while it is running, nor
    /// where it has ended and plays once.
    /// Last, a gate that has kept a craft waiting for too long opens by itself, unless this tick
    /// had an order for it.
    pub(crate) fn start_movers(&mut self) {
        let waited = self.who_waited_too_long();
        self.order_movers(self.world.tick, &waited);
    }

    /// Has every triggered animation follow what `tick`, the one that has just run, had for it,
    /// from the next tick on. Asked a second time in that tick, with more sent in between, it comes
    /// to what it would have with all of it at once.
    pub(super) fn order_movers(&mut self, tick: u64, waited: &[Option<Order>; MAX_SHIPS]) {
        let Movers {
            movers,
            runs,
            backs,
            held,
            ..
        } = &mut self.movers;
        for mover in movers.iter() {
            let Some(on) = mover.on else {
                continue;
            };
            let heard = |channel, value| self.extensions.last_fired(channel, value) == Some(tick);
            let (run, starts) = (&mut runs[on.index], heard(on.channel, on.value));
            // Whoever waited at it is not stuck once it moves.
            let mut stuck_no_more = |way| {
                for (slot, stalled) in self.stalled_ticks.iter_mut().enumerate() {
                    if held.order(slot) == Some(Order { run: on.index, way }) {
                        *stalled = 0;
                    }
                }
            };
            if let Some(back) = &backs[on.index] {
                let way = if starts {
                    Some(Way::On)
                } else if heard(back.channel, back.value) {
                    Some(Way::Back)
                } else {
                    let mut waited = waited.iter().flatten();
                    waited
                        .find(|order| order.run == on.index)
                        .map(|order| order.way)
                };
                if let Some(way) = way {
                    run.turn(way, tick + 1, mover.clock.ticks());
                    stuck_no_more(way);
                }
                continue;
            }
            let free = (run.since())
                .is_none_or(|start| on.again && tick + 1 >= start + mover.clock.ticks());
            if starts && free {
                *run = Run::started(tick + 1);
                stuck_no_more(Way::On);
            }
        }
    }

    /// Takes another machine's runs, for the state it sent.
    pub(crate) fn adopt_runs(&mut self, runs: Runs) {
        self.movers.runs = runs;
        self.settle_parts();
    }

    /// Whether craft `slot`, caught by a part, is wrecked: where the author says so, except that an
    /// opponent is put back once half the field is wreckage. A person always gets what the author
    /// wrote, at this machine and at any other.
    fn wrecks_the_caught(&self, slot: usize) -> bool {
        if self.movers.trapped != Trapped::Destroyed || !self.damage_rules().damage {
            return false;
        }
        let opponent = matches!(
            self.world.controllers[slot],
            Controller::Ai | Controller::Watched
        );
        let field = usize::from(self.world.ship_count);
        let wrecks = (self.world.ships[..field].iter())
            .filter(|ship| ship.physics.craft_state != CraftState::Racing)
            .count();
        !opponent || wrecks * 2 < field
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
        if !wall.caught || sim.world.ships[slot].physics.craft_state != CraftState::Racing {
            return false;
        }
        if sim.wrecks_the_caught(slot) {
            sim.last_damager[slot] = None;
            oag_physics::damage::destroy(&mut sim.world.ships[slot].physics);
        } else {
            sim.last_respawn_cause[slot] = Some(RespawnCause::Caught);
            self.reset(slot, sample_index);
        }
        true
    }
}

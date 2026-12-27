//! The shockwave rings of a title that draws them ([`oag_title::shockwave`]): the pool, what
//! raises each ring and what it rides, and what one view draws. The pass is
//! [`oag_post::wo_composite::rings`]'s.
//!
//! View state alone: nothing here reaches the simulation or its hash.

use crate::{Race, RaceView, SimRace, model_matrix_of};
use oag_core::Rng;
use oag_core::math::{Mat4, Vec3};
use oag_post::omega_tonemap::Ripple as DrawnRipple;
use oag_post::wo_composite::Ring;
use oag_post::wo_composite::rings::MAX_RINGS;
use oag_race::Mode;
use oag_tables::weapons::Weapon;
use oag_title::shockwave::{Ripple, Ripples, Shockwave, Shockwaves};
use oag_weapons::projectile::{MAX_PROJECTILES, Projectile};

/// Seed for where along the road a Quake's rings stand, apart from every other effect's.
const QUAKE_SEED: u64 = 0x5_0c_4a_7e;

/// What a ring's place follows. A ring whose subject is gone stays where it last was, as the
/// original's keeps reading the same slot of a pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rides {
    Nothing,
    /// The projectile in this slot.
    Bolt(usize),
    /// The craft's own origin.
    Craft(usize),
    /// One of a craft's absorb locators.
    Absorb {
        slot: usize,
        node: usize,
    },
}

/// Which views draw a ring: the original keeps one alpha for all, set by the one camera there is.
/// Here it is each view's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SeenFrom {
    Anywhere,
    /// Every view but the one from inside this craft.
    Outside(usize),
    Inside(usize),
}

/// What a title's events raise: rings that show the scene displaced, or rings that bend it.
#[derive(Debug, Clone, Copy)]
pub(super) enum Laws {
    Rings(&'static Shockwaves),
    Ripples(&'static Ripples),
}

/// One ring's parameter block.
#[derive(Debug, Clone, Copy)]
enum Law {
    Ring(&'static Shockwave),
    Ripple(&'static Ripple),
}

impl Law {
    /// The ring `elapsed` seconds after its event as it is drawn, centred on `centre` in view
    /// space; `None` outside its life.
    fn drawn(self, elapsed: f32, centre: [f32; 3]) -> Option<Ring> {
        match self {
            Self::Ring(law) => {
                let moment = law.at(elapsed)?;
                Some(Ring {
                    centre,
                    depth_bias: law.depth_bias,
                    radii: moment.shape.radii,
                    colour: moment.shape.colour,
                    alpha: moment.alpha,
                    dist: moment.shape.dist,
                    ..Ring::default()
                })
            }
            Self::Ripple(law) => {
                let moment = law.at(elapsed)?;
                let ripple = DrawnRipple {
                    centre,
                    depth_bias: law.depth_bias,
                    radii: moment.radii,
                    strength: moment.strength,
                    alpha: moment.alpha,
                    phase: moment.phase,
                    wave: law.wave,
                    damping: law.damping,
                };
                Some(ripple.ring())
            }
        }
    }

    /// Seconds from the event to the ring's end.
    fn ends(self) -> f32 {
        match self {
            Self::Ring(law) => law.delay + law.life,
            Self::Ripple(law) => law.delay + law.life,
        }
    }
}

/// One live ring.
#[derive(Debug, Clone, Copy)]
struct Live {
    law: Law,
    /// Seconds since its event.
    elapsed: f32,
    /// Where it is on this tick and was on the last.
    at: Vec3,
    was: Vec3,
    rides: Rides,
    seen_from: SeenFrom,
}

/// A race's rings.
#[derive(Debug, Clone)]
pub(super) struct Pool {
    laws: Laws,
    live: Vec<Live>,
    /// Which projectile slots held a Plasma on the last tick.
    bolts: [bool; MAX_PROJECTILES],
    /// Seconds to the Quake's next ring.
    quake_in: [f32; 2],
    /// Seconds since the player's craft left a race that ends with it coming apart.
    end: Option<f32>,
    rng: Rng,
}

impl Pool {
    /// The pool for whichever rings a title raises, `None` for one with neither.
    pub(super) fn for_title(
        rings: Option<&'static Shockwaves>,
        ripples: Option<&'static Ripples>,
    ) -> Option<Self> {
        let laws = rings
            .map(Laws::Rings)
            .or_else(|| ripples.map(Laws::Ripples))?;
        Some(Self::new(laws))
    }

    fn new(laws: Laws) -> Self {
        Self {
            laws,
            live: Vec::with_capacity(MAX_RINGS),
            bolts: [false; MAX_PROJECTILES],
            quake_in: [0.0; 2],
            end: None,
            rng: Rng::new(QUAKE_SEED),
        }
    }

    /// Raises a ring whose event was `age` seconds ago; a full pool raises none.
    fn raise(&mut self, law: Law, at: Vec3, age: f32, rides: Rides, seen_from: SeenFrom) {
        if self.live.len() < MAX_RINGS {
            self.live.push(Live {
                law,
                elapsed: age,
                at,
                was: at,
                rides,
                seen_from,
            });
        }
    }

    /// The burst of a craft's absorb `node` starting at `at`.
    pub(super) fn raise_absorb(&mut self, slot: usize, node: usize, at: Vec3) {
        let law = match self.laws {
            Laws::Rings(rings) => rings.absorb.as_ref().map(Law::Ring),
            Laws::Ripples(ripples) => ripples.absorb.as_ref().map(Law::Ripple),
        };
        if let Some(law) = law {
            self.raise(
                law,
                at,
                0.0,
                Rides::Absorb { slot, node },
                SeenFrom::Outside(slot),
            );
        }
    }

    /// A weapon's detonation at `at`, `age` seconds ago.
    pub(super) fn raise_blast(&mut self, kind: Weapon, at: Vec3, age: f32) {
        match self.laws {
            Laws::Rings(rings) => {
                let laws = match kind {
                    Weapon::Bomb => rings.bomb,
                    Weapon::Plasma => rings.plasma_hit,
                    _ => &[],
                };
                for law in laws {
                    self.raise(Law::Ring(law), at, age, Rides::Nothing, SeenFrom::Anywhere);
                }
            }
            Laws::Ripples(ripples) => {
                let laws = match kind {
                    Weapon::Bomb => ripples.bomb,
                    Weapon::Plasma => ripples.plasma_hit,
                    Weapon::Mine => ripples.mine,
                    Weapon::Rocket => ripples.rocket,
                    Weapon::Missile => ripples.missile,
                    _ => &[],
                };
                for law in laws {
                    self.raise(
                        Law::Ripple(law),
                        at,
                        age,
                        Rides::Nothing,
                        SeenFrom::Anywhere,
                    );
                }
            }
        }
    }

    /// A Missile glancing off a wall at `at`.
    pub(super) fn raise_bounce(&mut self, at: Vec3) {
        if let Laws::Ripples(ripples) = self.laws {
            for law in ripples.missile_bounce {
                self.raise(
                    Law::Ripple(law),
                    at,
                    0.0,
                    Rides::Nothing,
                    SeenFrom::Anywhere,
                );
            }
        }
    }

    /// One tick of the Quake whose wave stands between `left` and `right`.
    pub(super) fn advance_quake(
        &mut self,
        front: usize,
        left: Vec3,
        right: Vec3,
        up: Vec3,
        dt: f32,
    ) {
        let Laws::Rings(Shockwaves {
            quake: Some(quake), ..
        }) = self.laws
        else {
            return;
        };
        self.quake_in[front] -= dt;
        // Six ticks are a tenth of a second, less what the six subtractions round off.
        if self.quake_in[front] > 1e-4 {
            return;
        }
        let at = left + (right - left) * self.rng.next_f32() + up * quake.height;
        self.raise(
            Law::Ring(&quake.ring),
            at,
            0.0,
            Rides::Nothing,
            SeenFrom::Anywhere,
        );
        self.quake_in[front] = quake.every;
    }
}

impl RaceView {
    /// Raises what a detonation at `at`, `age_ticks` ago, raises on this title.
    pub(super) fn raise_blast_rings(
        &mut self,
        core: &SimRace,
        kind: Weapon,
        at: Vec3,
        age_ticks: u32,
    ) {
        if let Some(pool) = &mut self.shockwaves {
            pool.raise_blast(kind, at, age_ticks as f32 * core.sim.dt);
        }
    }

    /// Raises what `projectile` glancing off a wall raises: a Missile's ring alone.
    pub(super) fn raise_bounce_ring(&mut self, projectile: &Projectile) {
        if projectile.kind == Some(Weapon::Missile)
            && let Some(pool) = &mut self.shockwaves
        {
            pool.raise_bounce(projectile.position);
        }
    }

    /// Ages the rings that are live by a tick and drops those that are over.
    pub(super) fn age_shockwaves(&mut self, dt: f32) {
        if let Some(pool) = &mut self.shockwaves {
            pool.live.retain_mut(|ring| {
                ring.elapsed += dt;
                ring.was = ring.at;
                ring.elapsed < ring.law.ends()
            });
        }
    }

    /// Raises the rings that go by what a craft or a bolt became on this tick, and moves every
    /// ring to what it rides. After the projectiles and the craft have stepped.
    pub(super) fn advance_shockwaves(&mut self, core: &SimRace) {
        let Some(mut pool) = self.shockwaves.take() else {
            return;
        };
        for (slot, bolt) in core.sim.world.projectiles.slots.iter().enumerate() {
            let plasma = bolt.kind == Some(Weapon::Plasma);
            if plasma && !std::mem::replace(&mut pool.bolts[slot], plasma) {
                let at = self.bolt_ring_at(core, slot);
                let late = self.weapon_facts().late_flare(bolt, core.sim.dt);
                let age = late.map_or(0.0, |(ticks, _)| ticks as f32 * core.sim.dt);
                let owner = usize::from(bolt.owner);
                let [outside, inside] = match pool.laws {
                    Laws::Rings(rings) => {
                        let [outside, inside] = &rings.plasma_launch;
                        [Law::Ring(outside), Law::Ring(inside)]
                    }
                    Laws::Ripples(ripples) => {
                        let [outside, inside] = &ripples.plasma_launch;
                        [Law::Ripple(outside), Law::Ripple(inside)]
                    }
                };
                pool.raise(
                    outside,
                    at,
                    age,
                    Rides::Bolt(slot),
                    SeenFrom::Outside(owner),
                );
                pool.raise(inside, at, age, Rides::Bolt(slot), SeenFrom::Inside(owner));
            }
            pool.bolts[slot] = plasma;
        }
        self.raise_craft_end(core, &mut pool);
        for ring in &mut pool.live {
            match ring.rides {
                Rides::Nothing => {}
                Rides::Bolt(slot) => {
                    if pool.bolts[slot] {
                        ring.at = self.bolt_ring_at(core, slot);
                    }
                }
                Rides::Craft(slot) => ring.at = self.drawn_position(core, slot),
                Rides::Absorb { slot, node } => {
                    if let Some(&local) = self.absorb_anchors.get(slot).and_then(|a| a.get(node)) {
                        let craft = model_matrix_of(&core.sim.world.ships[slot]);
                        ring.at = craft.transform_point3(local);
                    }
                }
            }
        }
        self.shockwaves = Some(pool);
    }

    /// Where a Plasma's launch rings are: on the owner's muzzle while it charges and on the bolt
    /// from then on, as the bolt's own matrix goes.
    fn bolt_ring_at(&self, core: &SimRace, slot: usize) -> Vec3 {
        let bolt = &core.sim.world.projectiles.slots[slot];
        (bolt.charge > 0.0)
            .then(|| self.muzzle_of(core, usize::from(bolt.owner)))
            .flatten()
            .unwrap_or(bolt.position)
    }

    /// `Ship_SetState`'s state 6 in a Zone or a Detonator race (`0x811c7c2a`): the state 5 timer
    /// after the player's craft left the race, its hull comes apart inside a ring.
    fn raise_craft_end(&self, core: &SimRace, pool: &mut Pool) {
        let mode = core.sim.world.mode();
        let (Mode::Zone | Mode::Detonator, Some(end)) = (mode, core.sim.destroyed.zone_end) else {
            return;
        };
        let slot = core.player_slot();
        let ship = &core.sim.world.ships[slot].physics;
        if ship.craft_state == oag_physics::damage::CraftState::Racing {
            pool.end = None;
            return;
        }
        let was = pool
            .end
            .replace(pool.end.map_or(0.0, |age| age + core.sim.dt));
        let due = |age: f32| age >= end.shell_secs;
        let law = match pool.laws {
            Laws::Rings(rings) => rings.craft_end.as_ref().map(Law::Ring),
            Laws::Ripples(ripples) => ripples.craft_end.as_ref().map(Law::Ripple),
        };
        if let Some(law) = law
            && pool.end.is_some_and(due)
            && !was.is_some_and(due)
        {
            pool.raise(
                law,
                self.drawn_position(core, slot),
                0.0,
                Rides::Craft(slot),
                SeenFrom::Anywhere,
            );
        }
    }
}

impl Race {
    /// Whether this race can raise a ring, so a scene for it needs the pass.
    #[must_use]
    pub fn raises_shockwaves(&self) -> bool {
        self.view.shockwaves.is_some()
    }

    /// The rings as the view being drawn sees them, with the projection they are seen through;
    /// `None` where there is none.
    pub(crate) fn shockwave_rings(&self, projection: Mat4) -> Option<(Vec<Ring>, Mat4)> {
        let pool = self.view.shockwaves.as_ref()?;
        if pool.live.is_empty() {
            return None;
        }
        let eye = self.view.view(&self.core);
        let alpha = self.world_alpha().unwrap_or(1.0);
        let behind = (1.0 - alpha) * self.core.sim.dt;
        let rings: Vec<Ring> = pool
            .live
            .iter()
            .filter(|ring| match ring.seen_from {
                SeenFrom::Anywhere => true,
                SeenFrom::Outside(slot) => !self.view.hides_hull_of(&self.core, slot),
                SeenFrom::Inside(slot) => self.view.hides_hull_of(&self.core, slot),
            })
            .filter_map(|ring| {
                let centre = eye
                    .transform_point3(ring.was.lerp(ring.at, alpha))
                    .to_array();
                ring.law.drawn(ring.elapsed - behind, centre)
            })
            .collect();
        (!rings.is_empty()).then_some((rings, projection))
    }

    /// Every live ring, for tests: its law, the seconds since its event and where it is.
    #[doc(hidden)]
    #[must_use]
    pub fn shockwaves_for_tests(&self) -> Vec<(Shockwave, f32, Vec3)> {
        self.live_for_tests(|law| match law {
            Law::Ring(law) => Some(*law),
            Law::Ripple(_) => None,
        })
    }

    /// The same for the rings that bend the picture.
    #[doc(hidden)]
    #[must_use]
    pub fn ripples_for_tests(&self) -> Vec<(Ripple, f32, Vec3)> {
        self.live_for_tests(|law| match law {
            Law::Ripple(law) => Some(*law),
            Law::Ring(_) => None,
        })
    }

    fn live_for_tests<T>(&self, of: impl Fn(Law) -> Option<T>) -> Vec<(T, f32, Vec3)> {
        let live = self.view.shockwaves.iter().flat_map(|pool| &pool.live);
        live.filter_map(|ring| Some((of(ring.law)?, ring.elapsed, ring.at)))
            .collect()
    }
}

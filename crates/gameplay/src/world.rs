//! The whole of gameplay state, in one struct of plain data.
//!
//! Fixed-size arrays and no allocation, so a snapshot is one `memcpy`-shaped
//! operation and a replay or a golden test needs no traversal. See
//! `docs/architecture/adr/0003-no-ecs.md` for why this is not an ECS.

use oag_core::Rng;
use oag_core::math::Vec3;
use oag_physics::{DamageRules, Handling, ShipState};
use oag_race::{Mode, RaceState};

/// The most ships a race can hold.
///
/// Eight, which is what Pulse grids. A hard array bound rather than a `Vec`
/// capacity: the limit is real, and making it visible is what keeps the world
/// snapshot a fixed size. Defined once, in `oag-weapons`, which is the lowest crate
/// that needs it; this is that constant, not a second eight.
pub const MAX_SHIPS: usize = oag_weapons::MAX_SHIPS;

/// The most players a race can hold, which is the whole grid.
///
/// **Equal to [`MAX_SHIPS`] on purpose, not by coincidence.** A player occupies
/// a grid slot, so the player cap can never usefully exceed the grid and there
/// is no case that wants it smaller: split screen, multiple windows and network
/// play all target a full eight, which is exactly a race with no AI in it. Two
/// constants that are always the same number would be two things to keep in
/// step and one place for them to drift, so this is defined *as* [`MAX_SHIPS`]
/// rather than written out again - `race[i]` and `ships[i]` are the same racer,
/// and that has to stay true by construction.
pub const MAX_PLAYERS: usize = MAX_SHIPS;

/// Who flies a grid slot.
///
/// **Alongside [`World::race`], not instead of it.** A slot's *timing* and a
/// slot's *pilot* are two different questions: every slot is timed - that is
/// what widening `race` to an array buys - but only some are flown by a person,
/// and the rest are flown by [`oag_ai`] exactly as they are today. Collapsing
/// the two would mean "has a `RaceState`" implied "is human", which would make
/// the array useless for the thing it is for, namely ranking eight timed craft
/// against each other.
///
/// **Local and remote are distinguished here rather than left to the caller**,
/// because they differ in what the simulation is handed, not in what it does
/// with it: a local slot's [`crate::InputSnapshot`] comes off a device this
/// frame, a remote slot's comes off the wire and may be a prediction that gets
/// replayed. The tick treats both as "a human's input arrived for this slot",
/// which is why the distinction is a variant and not a second array - but a
/// reconciliation pass has to know which slots it is allowed to re-derive, and
/// it cannot ask the input layer, which the simulation may not depend on.
///
/// Hashed, for the reason [`Ship::autopilot_timer`] gives about itself: a slot
/// being flown by a person is a different race from one being flown by a
/// driver, and a replay that lost which was which would diverge the moment the
/// two disagreed about a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Controller {
    /// Flown by [`oag_ai::Driver`]. Every slot but slot 0 today.
    ///
    /// The default, so a freshly defaulted array is a grid of opponents and a
    /// human slot has to be asked for rather than assumed.
    #[default]
    Ai,
    /// Flown by a person at this machine, off a device this process polls.
    Local,
    /// Flown by a person somewhere else, off inputs that arrive as data.
    Remote,
    /// A person's seat whose link has dropped, flown by the opponent driver in their place.
    ///
    /// Not [`Self::is_human`], so the race does not wait on it, and unlike [`Self::Ai`] it
    /// is a person's craft: the pickup it holds is kept for them, the driver collects and
    /// fires nothing, and it flies below racing pace (`Race::set_away`). The person's return
    /// is `Race::hand_back`.
    Away,
    /// The seat a view follows in a race with nobody in it: [`World::primary_slot`] names it
    /// when no person flies and no seat is away, and the opponent driver flies it as it flies
    /// any other opponent (collecting pads, firing under the race's fire law). Unlike
    /// [`Self::Ai`] on that slot, which the player step flies for the camera's sake
    /// ([`World::person_flown`]).
    Watched,
}

impl Controller {
    /// Whether a person flies this slot, wherever they are sitting.
    ///
    /// The question nearly every caller actually has - "does this slot take an
    /// [`crate::InputSnapshot`] rather than a driver's output" - and the one
    /// that must be asked instead of comparing against slot 0.
    #[must_use]
    pub fn is_human(self) -> bool {
        matches!(self, Self::Local | Self::Remote)
    }
}

/// One racer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ship {
    /// Body and suspension state.
    pub physics: ShipState,
    /// The tunables for this ship in the race's speed class, read from the
    /// player's own disc.
    pub handling: Handling,
    /// Which spline segment the ship was last nearest to.
    ///
    /// Carried between ticks so the search for the nearest segment is local
    /// rather than over the whole track. Lap counting is **not** built on this:
    /// where the original counts laps is an open question, and `gate` has no
    /// runtime class at all. See `docs/formats/track.md`.
    ///
    /// **Not the same index as [`Self::driver`]**, which is a position in the
    /// racing line's own point table and is what an opponent actually steers by.
    /// This one is a per-path control-point segment and is still read by nothing.
    pub segment: u16,
    /// What this craft is carrying, if anything.
    ///
    /// Filled by crossing a `Weapon Pad` and emptied by firing or absorbing;
    /// see [`oag_weapons::pickup`], which carries the recovered-versus-ours split for
    /// the whole system. Always empty in a mode that races with weapons off,
    /// because such a race has no armed pads at all - the original does not
    /// merely ignore a crossing, it empties the trigger list.
    ///
    /// **Here rather than on `ShipState`**, because it is an
    /// `oag_tables::weapons::Weapon` and `oag-physics` depends on nothing but
    /// `oag-core`. The consequence is that it is *not* covered by
    /// `oag_physics::probe::hash_state`'s compile-time enforcement - what a held
    /// pickup does to the simulation reaches the hash through
    /// `ShipState::turbo_timer` instead, and the inventory itself changes no
    /// force.
    pub pickup: oag_weapons::pickup::Held,
    /// How many rockets a press fires and how many mines a drop lays, from this craft's own
    /// `handlingstats.xml` (`oag_weapons::armament`). Load-time data like [`Self::handling`]:
    /// no tick writes it.
    pub armament: oag_weapons::armament::CraftArmament,
    /// Seconds a gifted craft's timer has run towards its next Cannon rounds
    /// ([`oag_weapons::armament::CraftArmament::gift_cannon_time`]); `0` for any other craft.
    pub gift_timer: f32,
    /// The speed pads a craft with a pad meter has counted ([`crate::pad_meter`]).
    pub pad_meter: crate::pad_meter::PadMeter,
    /// Where this craft's driver last found itself on the racing line.
    ///
    /// Only an opponent uses it - slot 0 is flown by the player - and it is the
    /// seed for the next windowed search rather than a lap-counting index.
    ///
    /// **Here rather than beside the world**, because a driver whose state lived
    /// in the composition root would be invisible to a snapshot, and two replays
    /// of one race would not be the same race. It is one `u32` and stays `Copy`,
    /// so the array is still a `memcpy`. The line it indexes into is *track*
    /// data and is not in the world at all; see [`oag_ai::Line`].
    pub driver: oag_ai::Driver,
    /// This craft's weapon-AI clocks: how long it has held its pickup and the
    /// window an aimed weapon opened, for the original's fire law
    /// (`oag_ai::weapon_ai`).
    ///
    /// Beside [`Self::driver`] for that field's reason: it decides what the
    /// craft does next tick, so a snapshot without it is not the same race.
    /// Every craft carries one; only an opponent's is advanced.
    pub weapon_ai: oag_ai::weapon_ai::WeaponAi,
    /// Where this craft is in the race: its lap, its place on the circuit and
    /// whether it has finished.
    ///
    /// **Every craft, the player included**, and it was the *only* per-craft
    /// race tracking there was until [`World::race`] widened to an array on
    /// 2026-09-16: this is the smaller thing the whole field needs so that
    /// eight of them can be ordered against each other, and it is deliberately
    /// still that. `race[i]` is slot `i`'s clock, its Zone counters and its
    /// best lap; this is slot `i`'s place in the field. A human slot's `lap` is
    /// assigned from here into its `race[i].lap` rather than counted twice, so
    /// there is one lap rule and not two.
    ///
    /// [`World::race`]: World::race
    pub standing: oag_race::Standing,
    /// Seconds left on an Autopilot pickup, or zero.
    ///
    /// `Autopilot_Fire` (`0x088613bc`) writes
    /// `<Weapon type="Autopilot"><Stats time>` into `craft+0x148` and sets a
    /// running bit; `Autopilot_Update` (`0x08861404`) counts it down and clears
    /// the bit at zero. See
    /// `docs/ghidra/functions/psp-pulse-usa/autopilot.md`.
    ///
    /// **Here rather than on [`ShipState`]**, for the reason [`Self::pickup`]
    /// gives about itself: `oag-physics` depends on nothing but `oag-core`, and
    /// no force reads this. What it changes is *which controls the craft is
    /// handed*, which the composition root decides - so it belongs beside the
    /// pickup that arms it and the driver that flies it, not beside the body.
    ///
    /// Hashed all the same: a craft being driven for is a different race from
    /// one being driven, and a replay that lost this would diverge.
    pub autopilot_timer: f32,
    /// Whether the running [`Self::autopilot_timer`] is a returning person's hand-back
    /// (`Race::hand_back`) rather than an Autopilot pickup: the pickup held is kept, no
    /// engine boost comes with it, and the HUD shows the Autopilot pickup over whatever is held.
    ///
    /// Hashed only while set, so a race with no reconnection hashes as before.
    pub handback: bool,
    /// The running Shield, where a weapon raised it and not a pickup
    /// ([`crate::weapon_shield::WeaponShield`]). Hashed only while one runs.
    pub weapon_shield: crate::weapon_shield::WeaponShield,
    /// Seconds of weapon slowdown owed to this craft but not yet applied.
    ///
    /// The original's `entity+0x130`. A weapon impact adds its
    /// `<Stats slowdown_time>` here - nine writers, all in the weapon
    /// subsystems - and exactly one consumer drains it, once a tick, into
    /// [`oag_physics::ShipState::slowdown_timer`]. That is
    /// [`oag_weapons::slowdown::drain`], and it carries the shield gate: a shielded
    /// craft takes no slowdown, **and this slot is cleared anyway** rather than
    /// banked, so a hit landed one tick before a shield expires is simply lost.
    ///
    /// **Here rather than on [`oag_physics::ShipState`]**, for the reason
    /// [`Self::pickup`] and [`Self::autopilot_timer`] both give about
    /// themselves: what fills it is a figure out of `<WeaponStats>`, and
    /// `oag-physics` depends on `oag-core` and nothing else. It is also where
    /// the original puts it - on the *entity*, not on the craft, which is the
    /// one field of this mechanic that is not a `craft+` offset.
    ///
    /// Hashed: a craft owing slowdown is about to be a craft that has lost its
    /// engine, and a replay that dropped this would diverge one tick later.
    ///
    /// See `oag_physics::slowdown` for the whole law and
    /// `docs/ghidra/functions/psp-pulse-usa/engine.md` for the evidence.
    pub pending_slowdown: f32,
    /// The one-shot thrust scale a LeachBeam armed, `craft+0x31c`, until the
    /// next step consumes it.
    ///
    /// `Ship_ApplyPendingWeaponDamage` (`0x0883f13c`) writes the beam's
    /// `slowShipFactor` here on every tick the beam drains an unshielded,
    /// racing victim, and `Ship_UpdateEngine` reads it once and writes `1.0`
    /// back. The composition root hands it to
    /// `oag_physics::Environment::thrust_scale` at the top of the next step and
    /// resets it in the same move - the drain runs after the step, so a beam
    /// throttles from the tick after it connects to the tick after it breaks,
    /// the same ordering [`Self::pending_slowdown`] has. `1.0` is the neutral
    /// value, not `0.0`.
    ///
    /// Hashed, for [`Self::pending_slowdown`]'s reason: a craft about to lose a
    /// fifth of its thrust is a different craft one tick later. See
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
    pub pending_thrust_scale: f32,
    /// The height of a Quake's wave at this craft, moved every tick for every
    /// craft, wave in flight or not, by the title's law
    /// (`oag_weapons::projectile::quake::LiftLaw`). It gates the Quake's hit and
    /// lifts the cockpit eye, and where the title rides the wave the drawn hull
    /// and chase cameras too. **Here and not on the wave** because Pulse's keeps
    /// decaying after `Race::advance_quake` drops an expired wave.
    /// Hashed: it decides whether a hit lands.
    pub quake_lift: f32,
    /// The Disruptor effect this craft is under, if any.
    ///
    /// Pure's `craft+0x134`/`+0x138`/`+0x13c` - a flag, a kind and the seconds
    /// left - as one [`oag_weapons::disruption::Disruption`]. **Here rather than on
    /// [`ShipState`]**, for [`Self::autopilot_timer`]'s reason exactly: what
    /// it changes is which controls the craft is handed, and the composition
    /// root decides that. Hashed, because a craft that cannot thrust is a
    /// different race from one that can.
    pub disruption: oag_weapons::disruption::Disruption,
    /// The hull's `Ship Muzzle` locator in the hull's own model space: the weapon
    /// node a Plasma bolt charges on and is released from
    /// (`oag_weapons::projectile::plasma::muzzle`). `None` where the hull authors
    /// none or its class id is unread, which keeps the measured hold point.
    ///
    /// Set by the composition root from the slot's hull, per team, and read-only
    /// through the race like [`Self::handling`]; not hashed, for that field's
    /// reason.
    pub muzzle: Option<Vec3>,
    /// The up of the track sample the craft is located on: `-down` of the sample
    /// the tick's step fed the hover and magstrip probes, the original's
    /// `-(craft+0xb10)`. A Rocket, Missile, Shuriken or Plasma bolt is born
    /// carrying it ([`oag_weapons::Craft::launch_normal`]).
    ///
    /// `None` before the first step, on a track with no samples, and on a title
    /// whose `Weapons::launch_normal_is_track_up` is `false`; the weapons then
    /// take the craft's up. Written once a step, by the composition root, so a
    /// weapon spent before the step reads the previous tick's, as the original's
    /// does. Not hashed: it is re-derived from the pose every step, and the
    /// projectile it seeds is hashed.
    pub track_up: Option<Vec3>,
    /// Whether this slot holds a ship at all.
    pub active: bool,
    /// A jump along the circuit in progress (a simulation mod's `transit`): while it
    /// runs the craft is out of the world ([`Self::in_world`]). `None` in every vanilla
    /// race, and hashed only while it is `Some`.
    pub transit: Option<Transit>,
}

/// A craft out of the world on its way to a point further round the circuit: frozen
/// where it entered, not stepped, not drawn, collided with or hit, its reset triggers
/// held. When [`Self::ticks_left`] runs out it is put at course point [`Self::to`],
/// forward of where it went in, at [`Self::exit_speed`] (`oag_raceplay`'s `transit`
/// module).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transit {
    /// Ticks still to spend out of the world.
    pub ticks_left: u16,
    /// The course ring point it comes out at, resolved when it entered.
    pub to: u32,
    /// The fork route it comes out on, as its index in the course's routes plus one; `0`
    /// for the ring.
    pub route: u16,
    /// Its speed coming out, track units a second.
    pub exit_speed: f32,
}

impl Ship {
    /// Whether the craft is in play in the world: a slot holding a ship that is not in
    /// a [`Transit`]. What drawing, craft-to-craft contact and weapon targeting ask.
    #[must_use]
    pub fn in_world(&self) -> bool {
        self.active && self.transit.is_none()
    }
}

impl Default for Ship {
    fn default() -> Self {
        Self {
            physics: ShipState::default(),
            handling: Handling::ZERO,
            segment: 0,
            pickup: oag_weapons::pickup::Held::empty(),
            armament: oag_weapons::armament::CraftArmament::default(),
            gift_timer: 0.0,
            pad_meter: crate::pad_meter::PadMeter::default(),
            driver: oag_ai::Driver::default(),
            weapon_ai: oag_ai::weapon_ai::WeaponAi::default(),
            standing: oag_race::Standing::default(),
            autopilot_timer: 0.0,
            handback: false,
            weapon_shield: crate::weapon_shield::WeaponShield::default(),
            pending_slowdown: 0.0,
            pending_thrust_scale: 1.0,
            quake_lift: 0.0,
            disruption: oag_weapons::disruption::Disruption::default(),
            muzzle: None,
            track_up: None,
            active: false,
            transit: None,
        }
    }
}

/// The `Weapons` and `Damage` race options a mode runs with.
///
/// **Recovered, not chosen.** `Race_ReadSetupOptions` (`0x08896b84`) takes a
/// per-mode default before consulting the setup strings: `g_weapons_enabled` is
/// cleared for game modes `{5, 9, 10, 0xf, 0x11}` and `g_damage_enabled` for
/// `{5, 7, 10}`. Modes **5 and 10** are in both sets *and* share one constructor
/// in `Race_CreateModeObject` (`0x0882112c`), which is exactly the relationship
/// this project's time trial and speed lap have - speed lap is the time trial
/// without the lap target.
///
/// The disc's own manual text closes it independently: `MAN_P3_PG1_ENER` reads
/// *"The Time Trial and Speed Lap events will recover your ship energy
/// automatically"*, and recovering energy automatically is precisely what
/// clearing `g_damage_enabled` does - `oag_physics::damage::regenerate`, 4 a
/// second with a floor of 20. A shipped string table and a switch statement
/// agreeing is what puts this at confidence **85** rather than the 84 a
/// decompile alone caps at.
///
/// Zone is game mode 6 and is in neither set, so its *damage* default stands
/// and its shield depletes - which is what its unimplemented "destroyed" ending
/// depends on. See `docs/ghidra/functions/psp-pulse-usa/shield.md`. Its
/// **weapons** default does not stand: mode 6 defaults `g_weapons_enabled` to
/// `1` and the front end then always supplies an explicit
/// `<Weapons>Off</Weapons>` for it, which is why selecting ZONE greys the
/// `WEAPONS` row to `OFF` on the running original (confirmed live 2026-08-10,
/// PPSSPP v1.20.4). That is the measurement [`Mode::weapons_enabled`] carries.
///
/// A single race is in neither set either, and unlike Zone the front end does
/// not override it: `MSC_EVENT_SR` calls weapons "optional" and the Custom Race
/// screen leaves both rows selectable, so both defaults stand. That makes it the
/// only mode here whose contact damage is *not* halved - see
/// [`oag_physics::damage::NO_WEAPONS_DAMAGE_SCALE`], which a time trial does get.
///
/// **The weapons flag is read from [`Mode::weapons_enabled`] rather than
/// restated here.** Restating it is how the two disagreed about Zone until the
/// 2026-08-18 review (finding D2): this function said weapons on, `mode.rs`
/// said off with the stronger evidence, and because the flag halves *all*
/// damage rather than only weapon damage, Zone was taking roughly twice the
/// original's contact damage. Survival time is the whole of Zone's score, so
/// that is a scoreboard divergence and not a detail. One source of truth
/// cannot drift from itself.
///
/// **Here rather than on [`oag_race::Mode`]**, because `oag-race` deliberately
/// does not depend on `oag-physics` (see that crate's `Cargo.toml`) and this
/// returns a physics type. This crate is the bridge between the two, which is
/// what it is for.
#[must_use]
pub fn damage_rules(mode: Mode) -> DamageRules {
    DamageRules {
        weapons: mode.weapons_enabled(),
        // `g_damage_enabled` is cleared for modes `{5, 7, 10}`: time trial and
        // speed lap, of the four this engine runs.
        damage: !matches!(mode, Mode::TimeTrial | Mode::SpeedLap),
        // Zone Battle's own figures are its tuning file's, which the race adds.
        fixed: None,
        recovery: oag_physics::Recovery::PULSE,
    }
}

/// Everything the simulation carries from one tick to the next.
#[derive(Debug, Clone)]
pub struct World {
    /// Ticks elapsed since the race began.
    pub tick: u64,
    /// The seeded generator. Every random draw in the simulation comes from
    /// here; nothing reads OS entropy. See `oag_core::rng`.
    pub rng: Rng,
    /// The grid. Slots past [`Self::ship_count`] are inactive, not absent, so
    /// the array's size never depends on the race.
    pub ships: [Ship; MAX_SHIPS],
    /// How many of [`Self::ships`] are in play.
    pub ship_count: u8,
    /// Lap, timing and mode state, one per grid slot.
    ///
    /// [ADR-0003] sketched this field when the world was first laid out, and
    /// this is it. It was a *single* `RaceState` until 2026-09-16, on the
    /// reasoning that the modes which need a clock - time trial, speed lap,
    /// Zone - have one ship on the track, so per-opponent timing could arrive
    /// with the grid rather than before it. It arrives now, because three
    /// separate features need it at once: split screen, multiple windows and
    /// network play are all "N people racing in one simulation", and every one
    /// of them needs N clocks before it needs anything else.
    ///
    /// **A fixed array and not a `Vec`**, for [ADR-0003]'s own reason rather
    /// than a new one: a world snapshot is one `memcpy`-shaped operation, and a
    /// heap pointer in it would make a replay's frames uncomparable by memory
    /// layout. Eight `RaceState`s is the cost of a field that never changes
    /// size, paid once, against a race that could change the size of its own
    /// snapshot.
    ///
    /// **Per *slot*, not per human.** Index `i` is the racer in `ships[i]`,
    /// including the AI ones, so the two arrays are read with the same index
    /// and there is no mapping table to keep in step. An AI slot's clock is
    /// simply not read by a HUD; it costs nothing to advance and it is what
    /// makes ranking eight timed craft against each other a lookup rather than
    /// a search. Which slots a *person* flies is [`Self::controllers`], a
    /// separate question with a separate array.
    ///
    /// **[`RaceState::mode`] and [`RaceState::laps_target`] are replicated
    /// eight times and only slot 0's is authoritative.** They describe the
    /// race, not a racer, and every slot carries the same value - a known
    /// redundancy, kept rather than hoisted out because splitting `RaceState`
    /// into a per-race half and a per-racer half is a change to `oag-race`'s
    /// own recovered type, which this widening deliberately does not touch.
    /// Read them through [`Self::mode`] rather than indexing, so the day a mode
    /// genuinely differs per player there is one place to fix.
    ///
    /// [ADR-0003]: ../../../docs/architecture/adr/0003-no-ecs.md
    /// [`RaceState::mode`]: oag_race::RaceState::mode
    /// [`RaceState::laps_target`]: oag_race::RaceState::laps_target
    pub race: [RaceState; MAX_PLAYERS],
    /// Who flies each grid slot: a person here, a person elsewhere, or the AI.
    ///
    /// **Alongside [`Self::race`] rather than folded into it** - see
    /// [`Controller`] for why the two questions are separate. One `Controller`
    /// is a byte and the array is `Copy`, so the world is still a `memcpy`.
    ///
    /// Slot 0 is [`Controller::Local`] and the rest are [`Controller::Ai`] in
    /// every race this engine currently starts, which is exactly the shape the
    /// field hard-coded before it existed. The point of writing it down is that
    /// the hard-coding is now *data*: a caller that wants two local players
    /// marks slot 1 as well, and nothing in the tick has to learn a second rule
    /// to make that work.
    pub controllers: [Controller; MAX_PLAYERS],
    /// Everything a weapon has put in the air.
    ///
    /// **The field that grows the snapshot**, and it grows it by a constant:
    /// [`oag_weapons::projectile::MAX_PROJECTILES`] slots of plain `Copy` data, sized
    /// the same way `[Ship; MAX_SHIPS]` is and for the same reason. A race must
    /// not change the size of a snapshot, so the array holds free slots rather
    /// than shrinking - see [ADR-0003].
    ///
    /// Unlike [`Ship::pickup`] this **is** simulation state that moves every
    /// tick, so it is covered by [`crate::hash::hash_world`] rather than left to
    /// reach the determinism gate indirectly.
    pub projectiles: oag_weapons::projectile::Projectiles,
    /// The single travelling Quake wave, or `None` when none is in flight.
    ///
    /// Not part of [`Self::projectiles`] - see `oag_weapons::projectile::quake`'s
    /// module doc comment for why: the original's own pool is a single slot,
    /// not an array, and it carries a travelling *distance* rather than a
    /// position and a velocity. Simulation state all the same, so it is
    /// covered by [`crate::hash::hash_world`] exactly as [`Self::projectiles`]
    /// is.
    pub quake: Option<oag_weapons::projectile::quake::Wave>,
    /// The LeachBeam links in flight, `None` for a free entry.
    ///
    /// Beside [`Self::quake`]: a beam carries a link between two craft rather
    /// than a position and a velocity. A fire arms the first free entry while
    /// fewer than the title's limit are live
    /// (`oag_title::weapons::Weapons::leach_beams`, at most the pool's eight);
    /// a retired entry is left empty where it is, so a beam keeps its index (and
    /// the render-side state that follows it) for as long as it lives. Simulation
    /// state, so [`crate::hash::hash_world`] covers it.
    pub leach_beams: [Option<oag_weapons::projectile::leach_beam::Beam>;
        oag_weapons::projectile::leach_beam::POOL_SIZE],
    /// The live Repulsers, in pool order, `None` for a free slot.
    ///
    /// Sixteen, `Weapon_FireRepulser`'s own cap. Beside [`Self::quake`] rather
    /// than in [`Self::projectiles`] for the Quake's reason: a Repulser walks the
    /// track's own points and has no position or velocity of its own. See
    /// `oag_weapons::projectile::repulser`. Covered by [`crate::hash::hash_world`].
    pub repulsers: [Option<oag_weapons::projectile::repulser::Repulser>;
        oag_weapons::projectile::repulser::POOL_SIZE],
    /// Detonator's mines and bombs, empty in every other mode.
    ///
    /// Fixed arrays like [`Self::projectiles`]. Simulation state, so [`crate::hash::hash_world`]
    /// covers it, **only when something was laid**: a race that never lays one keeps its hash.
    /// See `oag_weapons::detonator`.
    pub detonator: oag_weapons::detonator::Field,
    /// Zone Battle's zones, bars, count-down and barriers; `None` in every other mode, which
    /// keeps them out of [`crate::hash::hash_world`].
    pub zone_battle: Option<ZoneBattleField>,
}

/// Zone Battle's simulation state: the rules' numbers per racer and the barrier pool.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ZoneBattleField {
    /// The zones, bars, standings and live target (`oag_race::zone_battle`).
    pub rules: oag_race::zone_battle::ZoneBattle,
    /// The light barriers (`oag_weapons::light_barrier`).
    pub barriers: oag_weapons::light_barrier::Pool,
    /// Each craft's energy at the end of the last tick: a drop means it took damage, which voids
    /// its zone and its lap.
    pub energy: [f32; MAX_SHIPS],
    /// Whether each craft's current lap has been spoiled by damage.
    pub lap_dirty: [bool; MAX_SHIPS],
    /// Each craft's lap at the end of the last tick, to see a lap completed.
    pub lap: [u32; MAX_SHIPS],
    /// Whether each craft was down at the end of the last tick, to see a death once.
    pub down: [bool; MAX_SHIPS],
    /// Each AI craft's wait and wanted fill, by slot; idle on a person's.
    pub ai: [oag_race::zone_battle::ai::AiBar; MAX_SHIPS],
}

impl World {
    /// How many LeachBeams are live.
    #[must_use]
    pub fn leach_beams_live(&self) -> usize {
        self.leach_beams.iter().flatten().count()
    }

    /// The live LeachBeams, in pool order.
    pub fn leach_beams_iter(
        &self,
    ) -> impl Iterator<Item = &oag_weapons::projectile::leach_beam::Beam> {
        self.leach_beams.iter().flatten()
    }

    /// An empty world with the given seed.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            tick: 0,
            rng: Rng::new(seed),
            ships: [Ship::default(); MAX_SHIPS],
            ship_count: 0,
            race: [RaceState::default(); MAX_PLAYERS],
            controllers: Self::SINGLE_PLAYER,
            projectiles: oag_weapons::projectile::Projectiles::new(),
            quake: None,
            leach_beams: [None; oag_weapons::projectile::leach_beam::POOL_SIZE],
            repulsers: [None; oag_weapons::projectile::repulser::POOL_SIZE],
            detonator: oag_weapons::detonator::Field::new(),
            zone_battle: None,
        }
    }

    /// One person in slot 0 and seven drivers behind them.
    ///
    /// The only grid this engine starts today, and named rather than spelled
    /// out at each of its uses so "the default is one local player" is a thing
    /// the reader can find, not a pattern they have to notice.
    pub const SINGLE_PLAYER: [Controller; MAX_PLAYERS] = {
        let mut controllers = [Controller::Ai; MAX_PLAYERS];
        controllers[0] = Controller::Local;
        controllers
    };

    /// The active ships, in slot order.
    ///
    /// Slot order, not race position: iteration order feeds simulation state, so
    /// it has to be something that cannot vary between runs.
    pub fn active_ships(&self) -> impl Iterator<Item = &Ship> {
        self.ships.iter().take(self.ship_count as usize)
    }

    /// The slots a person flies, in slot order.
    ///
    /// **Slot order, and over the whole array rather than the active prefix**,
    /// for the reason [`Self::active_ships`] gives about itself: this iteration
    /// reaches simulation state - it is what decides which slots consume an
    /// input snapshot - so it must not vary between runs. Whole array because a
    /// slot marked human but inactive is a caller's mistake to surface, not one
    /// to silently skip; nothing marks one today.
    ///
    /// This is what replaces `0` wherever the composition root used to mean
    /// "the player". With the default grid it yields exactly `0`, once, which
    /// is why that substitution is behaviour-preserving.
    pub fn human_slots(&self) -> impl Iterator<Item = usize> + '_ {
        (0..MAX_PLAYERS).filter(|&slot| self.controllers[slot].is_human())
    }

    /// The lowest slot a person flies, else the lowest [`Controller::Away`] seat (a one-person
    /// room whose person is away still has its view on their craft), or slot 0 when nobody does.
    ///
    /// The single view a full-screen HUD draws and a single-camera render
    /// follows, until a viewport per player exists to draw the rest into. Slot
    /// 0 as the fallback rather than `None`, because a race with no human in it
    /// is an attract-mode demo that still has to point a camera somewhere, and
    /// every caller here already had slot 0 written into it.
    #[must_use]
    pub fn primary_slot(&self) -> usize {
        self.human_slots()
            .next()
            .or_else(|| {
                (0..MAX_PLAYERS).find(|&slot| {
                    matches!(
                        self.controllers[slot],
                        Controller::Away | Controller::Watched
                    )
                })
            })
            .unwrap_or(0)
    }

    /// Whether a person flies `slot`, and so the player step runs for it.
    ///
    /// Every slot [`Self::human_slots`] names whose craft is on the grid, and
    /// [`Self::primary_slot`] unless its person is [`Controller::Away`] - the fallback slot
    /// is stepped as a player even when nobody is marked human, which is what a race with no human in
    /// it (an attract demo, a headless run that never touched the controllers)
    /// has always done. With the default grid this is `slot == 0`, so asking it
    /// where the code used to say "slot 0" or "not slot 0" changes nothing.
    ///
    /// **A human slot with no craft in it is not flown.** `ship_count` and
    /// `Ship::active` decide, because a slot marked human but never filled
    /// (`oag-headless-sim` marks three with one craft on the grid) has no body
    /// for a player step to move, and stepping its zeroed hull would spend
    /// pickups and respawns on a ghost. **The primary slot is exempt, whatever its
    /// flags say**, whether it is marked human or is only the fallback: the view
    /// every full-screen consumer follows has to resolve to a flown slot, and a
    /// world with no craft yet (`World::new`: slot 0 [`Controller::Local`],
    /// `ship_count` 0) answers `true` for slot 0. `Ship::active` is set at the grid
    /// and nothing in the gameplay, raceplay or physics crates clears it, so a
    /// started race has a craft in its primary slot.
    #[must_use]
    pub fn person_flown(&self, slot: usize) -> bool {
        if slot == self.primary_slot() {
            return !matches!(
                self.controllers.get(slot),
                Some(Controller::Away | Controller::Watched)
            );
        }
        slot < MAX_PLAYERS
            && self.controllers[slot].is_human()
            && slot < self.ship_count as usize
            && self.ships[slot].active
    }

    /// [`Self::primary_slot`]'s race: the clock a full-screen HUD draws.
    ///
    /// **Not `race[0]`, even though it resolves to `race[0]` today.** The two
    /// are the same value for as long as slot 0 is the only human, and the
    /// whole point of the widening is that this will stop being true - a reader
    /// that spelled the index out would keep working and keep showing the wrong
    /// player. Anything that means "the view being drawn" comes through here;
    /// anything that means "every racer" iterates [`Self::race`] directly.
    #[must_use]
    pub fn primary_race(&self) -> &RaceState {
        &self.race[self.primary_slot()]
    }

    /// [`Self::primary_race`], to write to.
    pub fn primary_race_mut(&mut self) -> &mut RaceState {
        let slot = self.primary_slot();
        &mut self.race[slot]
    }

    /// The race's own mode, which every slot carries a copy of.
    ///
    /// Read through here rather than by indexing [`Self::race`], so that the
    /// replication that field's doc comment records has one reader and not
    /// sixty. See that comment for why the copies exist at all.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.race[0].mode
    }

    /// The race's lap target, which every slot carries a copy of.
    ///
    /// [`Self::mode`]'s argument exactly, for the other race-wide field.
    #[must_use]
    pub fn laps_target(&self) -> Option<u32> {
        self.race[0].laps_target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ratchet on the snapshot's size: the whole `World` is copied for every
    /// replay frame and golden test, so it may shrink but not grow unnoticed.
    /// Lower the limit when it shrinks; raise it only on purpose, with the
    /// reason in the commit. `just type-sizes oag-gameplay` lists the fields'
    /// types. 64-bit only: pointer-sized fields change the layout elsewhere.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn the_world_snapshot_does_not_grow() {
        // +360 bytes: the LeachBeam pool of eight (was one Option<Beam>); +64: `Held::quake_armed`,
        // one byte per ship; +128: `Ship::muzzle`, the hull's weapon node, 16 bytes per ship;
        // +128: `Ship::transit`, a mod's jump along the circuit, 16 bytes per ship;
        // +192: `ShipState::flip`, the Eliminator flip, 24 bytes per craft;
        // +128: `Ship::track_up`, the located track's up a weapon is born carrying, 16 bytes per ship.
        // +816: `World::detonator`, Detonator's 200 mines and 2 bombs as a 4-byte address each (the
        // survey, not the world, holds where an entry is).
        // +2120: `Field::cannon` and `Field::bomb_hits`, Detonator's pulse cannon: thirty rounds,
        // the clip's hit ring, the score and the counters.
        // +8: `Cannon::{fives, tens, fifteens}`, three u16 of race-long streak award counts the end
        // screen prints, padded.
        // +32: `Field::emp` and `Field::ramp`, Detonator's EMP charge, gauge, cue latches and
        // wave, and the auto-speed ramp.
        // +8: `Wave::{forked, fork}`, the EMP wave's second front (a branch, a ring flag and an
        // entry), padded.
        // +64: `Handling::eliminator_flip_time`, the craft's authored flip time, 8 bytes per ship.
        // +128: the craft's `<WeaponSet>` and gift time on `Ship::armament`, and `Ship::gift_timer`,
        // 16 bytes per ship.
        // +64: `CraftArmament::{can_absorb, damage_multiplier, regenerate}`, 8 bytes per ship.
        // +64: `CraftArmament::{slow_down_multiplier, blast_force_multiplier}`, 8 bytes per ship.
        // +64: `Driver::{nose_contact, contact_push}`, this project's driver's craft contact,
        // 8 bytes per ship.
        // +2816: `Driver::contact_lane`, the original's 80-slot lane ring carrying that push to
        // the aim, 352 bytes per ship.
        // +1048: `World::zone_battle`, Zone Battle's eight racers' zones and bars, its standings
        // its count-down and boost stage clock, and the sixteen-barrier pool.
        // +96: `ZoneBattleField::ai`, when each AI craft next spends its bar, 12 bytes per ship.
        // +64: `Ship::pad_meter` and `CraftArmament::pad_engine_range`, the prototype's counted pads,
        // 8 bytes per ship.
        // +64: `CraftArmament::{auto_airbrakes, auto_thrust}`, a person's craft abilities, 8 bytes
        // per ship.
        // +16: `Wave::fronts`, the two cursors of a Quake split at a fork.
        // +64: `CraftArmament::shield_life_time`, 8 bytes per ship.
        // +64: `Ship::weapon_shield`, the Shield a weapon raised, 8 bytes per ship.
        // +64: `ShipState::clip`, what Omega's opening clip carries between steps, 8 bytes per ship.
        // +64: `WeaponAi::trigger`, how long a fire still holds an opponent's use button, 8 bytes
        // per ship.
        const LIMIT: usize = 28_120;
        let size = std::mem::size_of::<World>();
        assert!(
            size <= LIMIT,
            "World is {size} bytes, over the {LIMIT} limit"
        );
    }

    /// The recovered table, pinned per mode rather than per rule, because the
    /// two flags come from two different sets in `Race_ReadSetupOptions` and a
    /// test that only checked "weapons implies damage" would pass on a table
    /// that had them the wrong way round.
    #[test]
    fn each_mode_races_with_the_flags_the_original_gives_it() {
        for (mode, weapons, damage) in [
            (Mode::TimeTrial, false, false),
            (Mode::SpeedLap, false, false),
            (Mode::Zone, false, true),
            (Mode::SingleRace, true, true),
        ] {
            let rules = damage_rules(mode);
            assert_eq!(rules.weapons, weapons, "{mode:?} weapons");
            assert_eq!(rules.damage, damage, "{mode:?} damage");
        }
    }

    /// Finding D2's own guard: the weapons flag here is the one `oag-race`
    /// measured, not a second opinion about it. They contradicted each other
    /// about Zone for as long as both were written out by hand.
    #[test]
    fn the_weapons_flag_is_the_one_oag_race_measured() {
        for mode in Mode::ALL {
            assert_eq!(
                damage_rules(mode).weapons,
                mode.weapons_enabled(),
                "{mode:?} disagrees with Mode::weapons_enabled"
            );
        }
    }

    #[test]
    fn a_new_world_has_no_ships() {
        let world = World::new(1);
        assert_eq!(world.tick, 0);
        assert_eq!(world.ship_count, 0);
        assert_eq!(world.active_ships().count(), 0);
        assert!(world.ships.iter().all(|ship| !ship.active));
    }

    /// The primary slot is flown with no craft in it (the view must resolve), an
    /// away primary is not, and any other human slot needs a craft on the grid.
    #[test]
    fn a_human_slot_with_no_craft_is_flown_only_where_it_is_primary() {
        let mut world = World::new(1);
        assert_eq!(world.primary_slot(), 0);
        assert!(world.person_flown(0), "primary, no craft: exempt");

        world.controllers[3] = Controller::Remote;
        assert!(!world.person_flown(3), "non-primary human, no craft");
        world.ship_count = 4;
        assert!(!world.person_flown(3), "on the grid but not active");
        world.ships[3].active = true;
        assert!(world.person_flown(3), "on the grid and active");

        world.controllers[0] = Controller::Away;
        assert_eq!(world.primary_slot(), 3);
        assert!(!world.person_flown(0), "an away seat is not flown");
    }

    #[test]
    fn a_new_world_is_on_lap_one_of_a_time_trial() {
        let world = World::new(1);
        assert_eq!(world.mode(), oag_race::Mode::TimeTrial);
        for (slot, race) in world.race.iter().enumerate() {
            assert_eq!(race.mode, oag_race::Mode::TimeTrial, "slot {slot}");
            assert_eq!(race.lap, 1, "slot {slot}");
            assert!(!race.finished, "slot {slot}");
            assert_eq!(race.progress, None, "slot {slot}");
        }
    }

    /// The pool starts empty because nothing fills it yet. When collision damage
    /// lands this becomes the ship's maximum and this test changes with it - it
    /// is here so that change is deliberate rather than incidental.
    #[test]
    fn a_default_ship_carries_no_shield_yet() {
        assert_eq!(Ship::default().physics.shield, 0.0);
    }

    /// The array is the whole point: a race must not change the size of a
    /// snapshot, or a replay's frames stop being comparable by memory layout.
    #[test]
    fn the_grid_is_always_eight_slots_wide() {
        let mut world = World::new(1);
        world.ship_count = 3;
        assert_eq!(world.ships.len(), MAX_SHIPS);
        assert_eq!(world.active_ships().count(), 3);
    }
}

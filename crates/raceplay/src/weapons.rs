//! Pickups and what they fire: the free turbo, the one-slot inventory, and
//! the lock-on sight.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/weapons.rs`. What a fired weapon then *shows* - the blasts, the
//! flares, the sprites - is [`visuals`], split out under the same rule the day
//! the Mine's and the Missile's own effects were wired. The Quake's and the
//! LeachBeam's per-tick advances are [`single_instance`], split out under the
//! same rule again the day the LeachBeam landed.

use super::*;
use oag_weapons::Craft as _;

mod disruptor;
mod gift_cannon;
mod quake_fronts;
pub(crate) mod regeneration;
mod repulser;
mod reticle;
mod shields;
mod single_instance;
#[cfg(feature = "view")]
mod visuals;
#[cfg(all(test, feature = "view"))]
pub(super) use visuals::flash_for;
#[cfg(feature = "view")]
pub(crate) use visuals::{CannonAssets, CannonDraw, QuakeFx, camera_facing_matrix};

/// How far behind the body a title that lays from the craft's rear anchor
/// starts its Mine or Bomb, world units, `6.5` hull units at the `0.75` craft
/// scale. Pure's `Mine_Init` and `Bomb_Init` take the anchor matrix at
/// `holder+0xa0` (`docs/ghidra/functions/psp-pure-usa/weapons-gfx.md`); 2048 and Omega
/// build theirs the same `6.5` rows back off the scaled craft node
/// (`docs/ghidra/functions/vita-2048-eu-v104/quake-wave.md`, "Where the Mine and Bomb are
/// laid"). Pulse's
/// press points its record at the same offset and is not wired to this
/// (`docs/ghidra/functions/psp-pulse-usa/mine.md`, "A real press lays at the
/// rear anchor"). **One craft measured** (Pure's Feisar): the other hulls are
/// assumed alike, chosen, not measured.
pub(crate) const REAR_ANCHOR_BACK: f32 = 4.875;

/// How much longer a Mine lasts for each Mine live when it is laid, seconds, for a title whose
/// Mines do (HD: `Mine_PlaceAt` adds `0.6` by `MineManager`'s live count,
/// `docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`, "The life").
pub(crate) const MINE_LIFE_STEP: f32 = 0.6;

/// The far plane the reticle's own projection uses.
///
/// Not a visual range: [`sight::DRAW_RANGE`] is, and it is tested in eye space
/// before the projection runs. This only has to be far enough that no craft the
/// sight would draw is clipped by it, which at 250 units of draw range anything
/// past a few thousand is.
pub(super) const SIGHT_FAR: f32 = 10_000.0;

/// How long into a hand-back an input is not yet a deliberate cancel.
const HAND_BACK_GRACE_SECONDS: f32 = 0.25;

impl RaceSim {
    /// A beam locked from `owner` onto `target`, on this title's drain cadence
    /// (`oag_title::weapons::Weapons::leach_drain`): every tick on Pulse, once
    /// a ball trip on HD and the titles that inherit HD's law.
    pub(crate) fn locked_leach_beam(
        &self,
        owner: u8,
        target: u8,
        stats: &oag_tables::weapons::LeachBeamStats,
    ) -> oag_weapons::projectile::leach_beam::Beam {
        let beam = oag_weapons::projectile::leach_beam::Beam::locked(owner, target, stats);
        match self.leach_drain {
            oag_title::weapons::LeachDrain::PerTick => beam,
            oag_title::weapons::LeachDrain::PerTrip => beam.per_trip(),
        }
    }

    /// Hands a time trial or a speed lap its free Turbo.
    ///
    /// **Two shipped records say this happens, and they were found
    /// independently.** The disc's own event text is explicit -
    /// `MSC_EVENT_TT` and `MSC_EVENT_SL` each read *"You will be given a free
    /// turbo pickup once per lap"* - and `TimeTrial_HUD.xml` authors a
    /// `PickupBackground` and **exactly one** weapon icon, `TurboIcon`, where
    /// `Arcade_HUD.xml` authors all thirteen and `Zone_HUD.xml` authors none.
    /// A layout carrying one pickup widget for a mode whose `Weapon Pad`s are
    /// hidden is otherwise inexplicable. Confidence **85** on the rule; the
    /// second record was found by `every_weapon_has_an_icon_widget_named_after_it`
    /// failing against the assumption that these layouts carried none.
    ///
    /// **When, read from `BOOT.BIN` (confidence 85).** The original's
    /// racing-state handlers for these modes (`TimeTrial_UpdateRacing`,
    /// `0x0882ddd8`, and two siblings at `0x0882d578` and `0x08823270`) set the
    /// player's held weapon (`craft+0x4c -> +0x1bc`) to 4, the Turbo, on every
    /// tick the crossed-this-tick byte `craft+0x911` is set: the first line
    /// crossing, which starts lap 1, and every lap completed after it
    /// (`Craft_UpdateLapProgress`, `0x08842a18`). So a craft still behind the
    /// line holds nothing, however long after the release - the stationary
    /// capture shows no pickup icon in 21 s. This is called on
    /// `oag_race::Outcome::first_crossing` and `lap_completed`. The original
    /// writes the slot unconditionally; in these modes nothing else can fill
    /// it, so the empty-slot gate below changes nothing a player sees.
    ///
    /// Zone is excluded: it authors no pickup widgets at all, and its event text
    /// promises nothing. So is a race whose title gives none
    /// ([`oag_title::Title::free_lap_turbo`]).
    pub(super) fn grant_free_turbo(&mut self, slot: usize) {
        if !self.free_lap_turbo || !matches!(self.world.mode(), Mode::TimeTrial | Mode::SpeedLap) {
            return;
        }
        // The same "only into an empty slot" rule a pad follows, so a player who
        // has not spent last lap's turbo does not silently lose this one - they
        // keep the one they have.
        if !self.world.ships[slot].pickup.is_empty() {
            return;
        }
        // Gated on the table, so a disc whose weapon file did not load hands
        // out nothing rather than a Turbo with no duration to fire it for.
        if self
            .weapons
            .as_deref()
            .and_then(|w| w.simple(oag_tables::weapons::Weapon::Turbo))
            .is_none()
        {
            return;
        }
        self.world.ships[slot].pickup.weapon = Some(oag_tables::weapons::Weapon::Turbo);
    }
}

impl SimRace {
    /// Whether the craft may fire or absorb its pickup: only while racing.
    ///
    /// A craft in its destroyed sequence (`Destroyed`, then `Eliminated` until the
    /// Eliminator puts it back on the line) cannot fire, lay, absorb or hold a
    /// trigger, for a person and for the AI alike. The pickup is not touched: what
    /// it held stays in the slot for after the respawn (`docs/gameplay/pickups.md`,
    /// "A destroyed craft").
    ///
    /// Every use of a pickup asks this: the player's and the opponent's fire, the
    /// held Cannon trigger, and a mod's own pickup (`Weapon::Extension`), which
    /// reaches the mod only through those two fire paths. A mod adding a weapon
    /// handles nothing itself.
    pub(crate) fn may_use_pickup(&self, slot: usize) -> bool {
        self.sim.may_use_pickup(slot)
    }
}

impl RaceSim {
    /// A returning person's deliberate input takes the craft back at once: a thrust press, an
    /// airbrake pulled past half, or the stick past half either way. Absorb cancels too
    /// (`spend_pickup_under_autopilot`). Ignored for the first quarter second, so the input the
    /// person was already holding when the link came back does not end the countdown the same
    /// tick. The input is in the journal, so both ends and a replay cancel on the same tick.
    /// Thresholds **chosen, not measured**.
    fn cancel_hand_back_on_input(&mut self, slot: usize, snapshot: &InputSnapshot) {
        let ship = &mut self.world.ships[slot];
        if !ship.handback
            || ship.autopilot_timer <= 0.0
            || ship.autopilot_timer > crate::replay::HAND_BACK_SECONDS - HAND_BACK_GRACE_SECONDS
        {
            return;
        }
        let deliberate = snapshot
            .buttons
            .is_pressed(oag_gameplay::input::Button::Cross)
            || snapshot.airbrake_left > 0.5
            || snapshot.airbrake_right > 0.5
            || snapshot.stick_x.abs() > 0.5;
        if deliberate {
            ship.autopilot_timer = 0.0;
            ship.handback = false;
        }
    }

    /// Ends the use in progress of every craft that may not use its pickup: a mine
    /// cluster part laid, a Cannon magazine part fired, an armed Quake press.
    ///
    /// Cancelled, not paused: nothing resumes after the respawn. A started mine
    /// cluster or Cannon magazine is the pickup being used, so it is spent; an armed
    /// Quake was never fired, so its pickup stays like any unused one. Runs first in
    /// the weapon step, so the laying, Cannon and armed-Quake steps after it find
    /// nothing to continue.
    pub(super) fn cancel_pickup_use_of_downed_crafts(&mut self) {
        for slot in 0..self.world.ship_count as usize {
            if self.may_use_pickup(slot) {
                continue;
            }
            let held = &mut self.world.ships[slot].pickup;
            if held.is_dropping() || held.cannon_rounds > 0 {
                held.take();
            }
            held.quake_armed = false;
        }
    }
}

impl Race {
    /// What an absorb shows and sounds on `slot`, for the absorb itself and for
    /// [`Race::force_absorb`].
    pub(crate) fn absorb_feedback(&mut self, slot: usize) {
        // The absorb handler (`FUN_08844ec4`) ends on
        // `Ship_PlayAbsorbFeedback` (`0x08840640`) unless the mode is an
        // Eliminator, which the caller has ruled out: the `ABSORB` cue, then the
        // `WO_WEAPON_ABSORB` burst staggered over the hull's locators.
        // See `race::absorb` and `docs/ghidra/functions/psp-pulse-usa/shield.md`.
        self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
            oag_gameplay::cue::Cue::Absorb,
            slot,
        ));
        #[cfg(feature = "view")]
        self.view.play_absorb_feedback(slot, true);
        #[cfg(all(feature = "fx", not(feature = "view")))]
        if !self.quiet {
            self.fx.weapons.schedule_absorb(slot);
        }
        #[cfg(all(feature = "fx", not(feature = "view")))]
        if let Some(window) = self.fx.absorb.get_mut(slot).filter(|_| !self.quiet) {
            window.start();
        }
    }

    /// Hands `slot` a `weapon` and presses fire for it: a test harness's way to make a craft
    /// no one flies use one, under the rules a press has.
    pub fn fire_for(&mut self, slot: usize, weapon: oag_tables::weapons::Weapon) {
        self.core.sim.world.ships[slot].pickup.weapon = Some(weapon);
        let mut snapshot = InputSnapshot::new();
        snapshot
            .buttons
            .inject_press(oag_gameplay::input::Button::Square);
        self.spend_pickup(slot, &snapshot);
    }

    /// Fires or absorbs whatever the craft is holding.
    ///
    /// **The buttons are recovered and the actions are not.**
    /// `Options_LoadDefaultControlMapping` (`0x0883672c`) maps action 1, *fire*,
    /// to `SQUARE` and action 2, *absorb*, to `CIRCLE`, at confidence 90 - see
    /// `docs/ghidra/functions/psp-pulse-usa/input-bindings.md`, whose table is
    /// self-checking on the `accelerate`/`CROSS` row this project already knew.
    /// What each does with the pickup is this engine's, for the reason
    /// `oag_weapons::pickup` gives at length: no grant, fire or absorb call
    /// site has been found.
    ///
    /// Absorb *pays* the recovered `<Weapon><Stats absorb>` into the pool
    /// through the recovered clamp, so of the two it is the better evidenced.
    ///
    /// Edge-triggered on both, so holding a button spends one pickup rather than
    /// one a tick. Nothing happens with an empty slot, including no sound - the
    /// original's "nothing to fire" cue is not implemented.
    ///
    /// **While the craft's Autopilot runs, neither button reaches the pickup.**
    /// See [`Self::spend_pickup_under_autopilot`].
    pub(super) fn spend_pickup(&mut self, slot: usize, snapshot: &InputSnapshot) {
        self.core.sim.cancel_hand_back_on_input(slot, snapshot);
        let fire = snapshot
            .buttons
            .is_pressed(oag_gameplay::input::Button::Square);
        let absorb = snapshot
            .buttons
            .is_pressed(oag_gameplay::input::Button::Circle);
        if !fire && !absorb {
            return;
        }
        if !self.core.may_use_pickup(slot) {
            return;
        }
        if self.core.sim.world.ships[slot].autopilot_timer > 0.0 {
            self.spend_pickup_under_autopilot(slot, absorb);
            return;
        }
        let Some(weapon) = self.core.sim.world.ships[slot].pickup.weapon else {
            return;
        };
        // A simulation mod's own pickup (`Weapon::Extension`): the button is the mod's,
        // and an absorb takes the pickup away with no energy paid (`crate::extensions`).
        if let oag_tables::weapons::Weapon::Extension(kind) = weapon {
            if !fire {
                self.core.sim.world.ships[slot].pickup.take();
            }
            self.core.sim.extensions.pickup_used(slot, kind, !fire);
            return;
        }
        let Some(weapons) = self.core.sim.weapons.as_deref() else {
            return;
        };

        // Fire wins a same-tick tie. Arbitrary, and stated rather than left to
        // the order of two `if`s: a pad hands out one thing and both buttons
        // spend it, so the two can only race on a tick where the player pressed
        // both.
        if fire {
            match weapon {
                // Routed to its mod above, before any table is read.
                oag_tables::weapons::Weapon::Extension(_) => {}
                oag_tables::weapons::Weapon::Turbo => {
                    let Some(simple) = weapons.simple(weapon) else {
                        // The file authors no Turbo. Nothing to fire *with*, so
                        // the pickup is kept rather than spent on nothing.
                        return;
                    };
                    self.core.sim.world.ships[slot].physics.turbo_timer = simple.time;
                    // **Recovered.** `Turbo_Fire` (`0x088614c4`) ends
                    // in `FUN_0890514c`, which stores `0.8f` to the exhaust
                    // flare's `+0xb8` and plays `TURBO` - the speed pad's own
                    // `ExhaustFlare_OnSpeedupPad` (`0x08904f10`) body with another
                    // cue, and the one a perfect start calls. So the fired Turbo
                    // draws the pad's boost plume by the original's own path,
                    // not by a reuse of ours. See `perfect-start.md`.
                    self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                        oag_gameplay::cue::Cue::Turbo,
                        slot,
                    ));
                    #[cfg(feature = "fx")]
                    self.boost_plume(slot);
                    #[cfg(feature = "view")]
                    crate::stage::stage!(self).fire_zoom_boost(&self.core, slot);
                }
                oag_tables::weapons::Weapon::Shield => {
                    let Some(simple) = weapons.simple(weapon) else {
                        // As above: nothing to raise a shield *for*, so the
                        // pickup is kept rather than spent on nothing.
                        return;
                    };
                    // **A running shield cannot be refreshed**, and that is
                    // recovered: `Shield_Fire` (`0x08861568`) does its whole
                    // body inside `if ((craft->0x1b8 & 0x10) == 0)` and its
                    // `else` arm only drops the fire request. The pickup is
                    // still gone either way - the original clears `craft+0x1bc`
                    // in the grant, not in the handler - so firing a Shield into
                    // a running one wastes it, which is what happens here.
                    //
                    // Deliberately *not* the "keep the pickup" shape the arms
                    // around it use for a missing table: that shape is for
                    // nothing having happened, and here something did.
                    if self.core.sim.world.ships[slot].physics.shield_pickup_timer <= 0.0 {
                        let seconds = self.core.sim.shield_pickup_seconds(slot, simple.time);
                        self.core.sim.world.ships[slot].raise_shield(seconds);
                        #[cfg(feature = "fx")]
                        self.shield_activate(slot);
                    }
                }
                oag_tables::weapons::Weapon::Autopilot => {
                    let Some(simple) = weapons.simple(weapon) else {
                        // As the two arms above: nothing to hand the craft over
                        // *for*, so the pickup is kept rather than spent.
                        return;
                    };
                    // **Never reached with one already running**: a press under a
                    // running Autopilot is [`Self::spend_pickup_under_autopilot`]'s,
                    // which is where the original's refusal sits
                    // (`Ship_FireHeldWeapon` returns on held id `6` with
                    // `craft+0x1b8 & 0x800` set, `0x08844b44`, and leaves the
                    // pickup held). `Autopilot_Fire` itself has no such guard - it
                    // assigns the timer unconditionally - so the refusal is the
                    // caller's, as it is here.
                    self.core.sim.world.ships[slot].autopilot_timer = simple.time;
                    self.raise_weapon_shield(slot, simple.time);
                    // The driver has to be told where the craft is before it
                    // flies it, for the windowed-search reason
                    // `RaceSim::set_autopilot` records. A pickup is collected
                    // anywhere on the circuit, so this matters more here than
                    // it does for the operator's flag.
                    self.core.sim.locate_player_driver(slot);
                }
                oag_tables::weapons::Weapon::Rocket => {
                    let Some(stats) = weapons.rocket() else {
                        // No authored rocket, so nothing to put in the air.
                        return;
                    };
                    // `ROCKET`, on the press itself - see `Cue::Rocket`'s own
                    // doc comment for why this sits ahead of the spawn below:
                    // `Ship_FireHeldWeapon`'s own switch plays it
                    // unconditionally on a held-id-0 press, with no test of
                    // whether the volley actually gets anywhere.
                    self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                        oag_gameplay::cue::Cue::Rocket,
                        slot,
                    ));
                    let release = self.core.sim.rocket_release();
                    let ship = &self.core.sim.world.ships[slot];
                    // **Three, together, fanned by `<Rocket spread>`** - see
                    // `oag_weapons::projectile::launch` and
                    // `docs/ghidra/functions/psp-pulse-usa/weapon-fire.md`. The
                    // order is the original's, and it matters: it decides which
                    // slot each rocket lands in, and the slot is hashed state.
                    // `None` where the table authors a speed per class and
                    // this race's rung is outside them: no shot, rather than a
                    // shot at some other rung's speed. A partial volley is
                    // better than a pickup that survives having fired two of
                    // three, so any rocket getting away spends it.
                    let Some(fired) = oag_weapons::projectile::fire_rocket(
                        &mut self.core.sim.world.projectiles,
                        &ship.physics,
                        &stats,
                        &self.core.sim.class,
                        slot as u8,
                        ship.armament.rockets,
                        ship.launch_normal(),
                        release,
                    ) else {
                        return;
                    };
                    if fired == 0 {
                        // Every slot was taken. Keep the pickup rather than
                        // spend it on a volley that never left - the same rule
                        // the two arms above follow for a missing table.
                        return;
                    }
                }
                oag_tables::weapons::Weapon::Plasma => {
                    let Some(stats) = weapons.plasma() else {
                        // As the Rocket: nothing to put in the air.
                        return;
                    };
                    let ship = &self.core.sim.world.ships[slot];
                    // **One bolt, not three.** `Weapon_FirePlasma`
                    // (`0x0886a868`) spawns once and clears its own request
                    // bit; the `<Stats>` carry no `spread` to fan a volley
                    // with. See `oag_weapons::projectile::plasma::launch`.
                    let Some((position, velocity)) =
                        oag_weapons::projectile::plasma::launch(ship, &stats, &self.core.sim.class)
                    else {
                        return;
                    };
                    // **Held for a second before it flies.** `Plasma_Init`
                    // (`0x0885bd18`) marks the fresh pool entry charging and
                    // the pool walker holds it on the nose until the countdown
                    // runs out - see
                    // `oag_weapons::projectile::plasma::CHARGE_SECONDS`, which
                    // also records why the wind-up is one second and not the
                    // `charge_time="3"` the file authors.
                    if !self.core.sim.world.projectiles.charge_up(
                        position,
                        velocity,
                        slot as u8,
                        oag_weapons::projectile::plasma::CHARGE_SECONDS,
                    ) {
                        // Every slot was taken. Keep the pickup rather than
                        // spend it on a shot that never left - the same rule
                        // the Rocket's arm follows for an empty volley.
                        return;
                    }
                    // `Plasma_Init` plays `PLASMA` off the firing craft's own
                    // emitter in the same breath it marks the bolt charging -
                    // decompiled directly to confirm this runs before the
                    // bolt's own emitter even exists, so the cue belongs at
                    // the press rather than at release. See
                    // `oag_gameplay::cue::Cue::Plasma`'s own doc comment.
                    self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                        oag_gameplay::cue::Cue::Plasma,
                        slot,
                    ));
                }
                oag_tables::weapons::Weapon::Shuriken => {
                    let Some(stats) = weapons.shuriken() else {
                        // As the Rocket: nothing to put in the air.
                        return;
                    };
                    // **Nothing is drawn unless there is somewhere to put the
                    // blade**, which is the original's own order:
                    // `Weapon_FireShuriken` takes its `rand()` *inside* the
                    // pool-space check. Drawing first and discarding would
                    // advance the seeded generator on a tick the original does
                    // not, and the generator is hashed state.
                    if self.core.sim.world.projectiles.live()
                        >= oag_weapons::projectile::MAX_PROJECTILES
                    {
                        return;
                    }
                    // **One blade, twenty degrees off the nose, side chosen by
                    // a coin.** See `oag_weapons::projectile::shuriken::launch`
                    // and `docs/ghidra/functions/psp-pulse-usa/shuriken.md`.
                    let Some(thrown) = oag_weapons::projectile::shuriken::fire(
                        &mut self.core.sim.world.projectiles,
                        &self.core.sim.world.ships[slot],
                        &stats,
                        &self.core.sim.class,
                        &mut self.core.sim.world.rng,
                        slot as u8,
                    ) else {
                        return;
                    };
                    if !thrown {
                        // Unreachable given the check above, and kept as the
                        // same "keep the pickup rather than spend it on nothing"
                        // rule the Rocket's and the Plasma's arms follow -
                        // `throw` is the only thing that can answer the question
                        // authoritatively, and a silently dropped shot that also
                        // ate the pickup is the failure worth being paranoid
                        // about.
                        return;
                    }
                    // `Shuriken_Init` plays `SHURIKEN` on the firing craft's
                    // emitter before it builds the blade's own.
                    self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                        oag_gameplay::cue::Cue::ShurikenLaunch,
                        slot,
                    ));
                }
                oag_tables::weapons::Weapon::Missile => {
                    let Some(stats) = weapons.missile() else {
                        // As the Rocket: nothing to put in the air.
                        return;
                    };
                    // **Fired whether or not anything is lockable**, and the
                    // pickup is spent either way. `Ship_FireHeldWeapon`
                    // (`0x08844ae8`) branches on the lock and calls
                    // `Weapon_RequestFire` on both arms - a null target and an
                    // index of `-1` when there is none - and
                    // `Weapon_FireMissile` (`0x088685cc`) clears the held slot
                    // *before* it checks whether the pool has room. So even the
                    // full-pool case costs the player the pickup. The old
                    // "keep it, a missile at nobody is nothing" rule was ours
                    // and was wrong twice over: an unlocked missile flies
                    // ballistically and goes off on its own timer.
                    self.core.sim.fire_missile(slot, &stats);
                }
                oag_tables::weapons::Weapon::Disruptor => {
                    // Pure's bolt. Rolled, locked and spawned in one place
                    // for both paths - see `Race::fire_disruptor`. A full
                    // pool keeps the pickup, as the Rocket's arm does.
                    if !self.fire_disruptor(slot) {
                        return;
                    }
                }
                oag_tables::weapons::Weapon::Mine | oag_tables::weapons::Weapon::Bomb => {
                    let counts = self.core.sim.world.ships[slot].armament;
                    let Some(drop) =
                        oag_weapons::projectile::mine::Drop::for_weapon(weapon, weapons, counts)
                    else {
                        // As the Rocket: nothing to lay.
                        return;
                    };
                    // **The pickup is not spent here, and that is recovered.**
                    // `Weapon_DropMines` (`0x088675cc`) clears the craft's
                    // held-weapon slot only in the branch where its counter
                    // reaches zero, so a craft goes on holding the Mine for the
                    // whole half-second the cluster takes to come out. Starting
                    // the drop is the whole action; `RaceSim::lay_mines` does the
                    // rest, one mine at a time, and clears the slot when the
                    // last one is out.
                    //
                    // Returning early therefore skips the `weapon = None` at the
                    // bottom of this function on purpose - it is the one arm
                    // here that must not spend the slot.
                    //
                    // **Called on every press while held, with no
                    // `is_dropping()` guard here** - and none is needed, because
                    // `Held::begin_drop` is itself a no-op mid-cluster. A
                    // mash-fire capture used to log three times the authored
                    // rate (one mine per press-edge instead of one per
                    // `DROP_INTERVAL`) because this call re-armed the counter on
                    // every re-press; see that method's doc comment for the
                    // mechanism and for why the guard is chosen rather than
                    // measured.
                    self.core.sim.world.ships[slot]
                        .pickup
                        .begin_drop(drop.count);
                    return;
                }
                oag_tables::weapons::Weapon::LeachBeam => {
                    let Some(stats) = weapons.leach_beam() else {
                        // As the Rocket: nothing to fasten onto anybody.
                        return;
                    };
                    // **The limit check spends the pickup.** `Weapon_FireLeachBeam`
                    // (`0x08866658`) returns on `pool->live != 0` after the press has
                    // already cleared the held slot, and the same holds on HD,
                    // 2048 and Omega (`weapon-instance-limits.md`): a press at the
                    // limit fires nothing - no beam, no cue - and the pickup is gone.
                    if self.core.sim.leach_beams_at_limit() {
                        self.core.sim.world.ships[slot].pickup.take();
                        return;
                    }
                    // The lock is the Missile's own, unmodified - the same
                    // `Ship_AcquireLock` scan off the LeachBeam's own
                    // `<Stats>` window, which `RaceSim::sight_target` computes
                    // per slot. `FUN_0883f540` confirms the
                    // reuse directly: it calls `Ship_AcquireLock` for held
                    // weapon ids `1` and `10` and no others.
                    //
                    // **Fired with or without one**, and the pickup is spent
                    // either way: `Weapon_FireLeachBeam` claims the pool slot
                    // and clears the fire bit *before* it branches on
                    // `craft+0x16c`, and the no-lock arm builds a real
                    // instance that simply expires. The player has fired.
                    //
                    // `LEACH` fires on the locked arm and `LEACHFAIL` on the
                    // unlocked one - see `Cue::Leach` and `Cue::LeachFail`.
                    //
                    // **The player's lock needs the reticle's lock, under the Pulse
                    // law** (read): `Ship_FireHeldWeapon` (`0x08844ae8`)
                    // passes `Weapon_RequestFire` the target only when
                    // `entity+0x860 & 1`, the flag `HudSight_UpdateLeachBeam` sets
                    // when its extent reaches `6.0`, about `0.34` s after a first
                    // sighting; before that it passes `(0, -1)`, the unlocked arm.
                    // HD's own update closes its rings over the same `0.34` s and
                    // turns them red there, so it takes the same gate (inherited
                    // from the PSP: HD's fire path was not read for it). A title
                    // whose reticle keeps the Missile's law fires off the window
                    // alone. An opponent has no reticle.
                    //
                    // **Every person-flown slot holds the lock.** The
                    // [`RaceSim::sight_target`] window is computed for `slot` itself,
                    // from its own craft, and [`RaceSim::lock_taken`] adds the
                    // `0.34` s closing on top - the simulation's lock, run off
                    // the world with no camera, for the primary and a second pad
                    // alike. An opponent fires off the window alone. **Chosen,
                    // not measured**: the original has one reticle, and what a
                    // second pad's sight would hold is not recovered; a second
                    // pad runs the primary's law.
                    let target = self.core.sim.sight_target(slot).filter(|_| {
                        !self.core.sim.locks[slot].leach_law()
                            || self.core.sim.lock_taken(slot).unwrap_or(true)
                    });
                    let beam = match target {
                        Some(target) => {
                            self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                                oag_gameplay::cue::Cue::Leach,
                                slot,
                            ));
                            self.core.sim.locked_leach_beam(slot as u8, target, &stats)
                        }
                        // `LeachBeam_InitUnlocked` plays `LEACHFAIL` on the
                        // shooter's emitter - see `Cue::LeachFail`.
                        None => {
                            self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                                oag_gameplay::cue::Cue::LeachFail,
                                slot,
                            ));
                            oag_weapons::projectile::leach_beam::Beam::unlocked(slot as u8, &stats)
                        }
                    };
                    self.core.sim.arm_leach_beam(beam);
                    self.raise_leach_shield(slot);
                }
                oag_tables::weapons::Weapon::Quake => {
                    if weapons.quake().is_none() {
                        // No authored Quake, so nothing to launch - the same
                        // "keep the pickup" rule the Rocket's and the
                        // Plasma's arms follow for a missing table.
                        return;
                    }
                    // `QUAKELAUNCH`, on the press itself - see
                    // `Cue::QuakeLaunch`'s own doc comment for why this sits
                    // ahead of the busy check below: `Ship_FireHeldWeapon`'s
                    // own switch plays it unconditionally on a held-id-2
                    // press, with no test of whether a wave is already
                    // travelling.
                    self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
                        oag_gameplay::cue::Cue::QuakeLaunch,
                        slot,
                    ));
                    // **The busy check - matching `Weapon_FireQuake`'s
                    // own `if (q->active != 0) return;`, which runs before
                    // the original ever clears the held slot or the request
                    // bit.** Only one wave can be in flight in the whole race
                    // at once, so a press while one is already travelling
                    // keeps the pickup rather than spending it on nothing, and
                    // **stays armed**: `RaceSim::fire_armed_quakes` launches it
                    // the tick after the live wave ends (measured on Pulse
                    // PSP). See
                    // `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
                    if self.core.sim.world.quake.is_some() {
                        self.core.sim.world.ships[slot].pickup.quake_armed = true;
                        return;
                    }
                    if !self.core.sim.launch_quake(slot) {
                        return;
                    }
                }
                oag_tables::weapons::Weapon::Repulser => {
                    // `Weapon_FireRepulser` - see `RaceSim::fire_repulser` for
                    // why a full pool still spends the pickup.
                    if !self.core.sim.fire_repulser(slot) {
                        return;
                    }
                }
                oag_tables::weapons::Weapon::Cannon => {
                    // **Recovered as a non-event *on this path*, not an
                    // oversight.** `Weapon_RequestFire`'s bit `0x2000` - the
                    // Cannon's own - is dispatched by nothing in
                    // `Weapons_DispatchFire`: the Cannon does not fire through
                    // the fire-request system the Rocket and the rest share at
                    // all, so a press *edge* here sets a bit nothing reads.
                    //
                    // The button still fires the weapon, just not from here.
                    // `Cannon_UpdateReload` (`0x0883f424`) reads the **held**
                    // half of the same button - `+0x16` of the craft's control
                    // record, against `+0x15` for the edge this arm is - and
                    // advances its own countdown on every frame the button is
                    // down. So the pickup must survive this press rather than
                    // be spent by it, and `Race::advance_cannons` does the
                    // firing. See
                    // `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
                    return;
                }
            }
        } else {
            // **Eliminator pays no energy for an absorb** (`MSC_EVENT_ELIM`:
            // "you cannot absorb pickups", `Mode::pickups_absorb`), **and the
            // press is not refused either**: the held weapon becomes the
            // mode's one-second Shield. See `Race::eliminator_absorb`.
            if !self.core.sim.world.mode().pickups_absorb() {
                self.eliminator_absorb(slot);
                return;
            }
            let Some(amount) = self.core.sim.absorb_figure(slot, weapon) else {
                return;
            };
            // A craft that cannot absorb (Auricom's prototype) still spends the weapon, but the
            // pool gains nothing and the feedback does not play
            // (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).
            if self.core.sim.world.ships[slot].armament.can_absorb {
                let handling = self.core.sim.world.ships[slot].handling;
                oag_physics::damage::add(
                    &mut self.core.sim.world.ships[slot].physics,
                    &handling.dimensions,
                    amount,
                );
                self.absorb_feedback(slot);
            }
        }
        // `Held::take` rather than a direct write - see its doc comment for
        // why an absorb mid-drop has to clear more than the visible weapon.
        self.core.sim.world.ships[slot].pickup.take();
    }
}

impl RaceSim {
    /// Lays whatever charge is due from every craft mid-drop, one tick's worth.
    ///
    /// Both rear weapons, because they are one mechanism: a Bomb is a drop of
    /// one. See `oag_weapons::projectile::mine`.
    ///
    /// **Every craft, in slot order**, because a drop is per-craft state and an
    /// opponent's cluster has to come out at the same rate the player's does.
    /// Slot order is the determinism rule the whole tick follows.
    ///
    /// Called from the tick right after `Race::spend_pickup`, so a mine is laid
    /// from where the craft is *before* this tick's force law - the same instant
    /// a rocket fired on the same tick leaves from. A mine does not move once
    /// laid, so this is the only chance to get its position right.
    ///
    /// Does nothing at all when no craft is mid-drop, which is every craft
    /// almost all of the time: [`oag_weapons::pickup::Held::advance_drop`]
    /// returns immediately on a zero counter.
    pub(super) fn lay_mines(&mut self) {
        let Some(weapons) = self.weapons.as_deref() else {
            // No table. A craft cannot have started a drop without one - the arm
            // above gates on exactly this - so there is nothing in flight to
            // abandon.
            return;
        };
        for slot in 0..self.world.ship_count as usize {
            if !self.world.ships[slot].in_world() || !self.world.ships[slot].pickup.is_dropping() {
                continue;
            }
            // **The held weapon, re-read every tick, and it is what says which
            // of the two is coming out.** A drop keeps the pickup in the slot
            // until the last charge is laid - that is the recovered coupling -
            // so the weapon is still there to be asked.
            let Some(weapon) = self.world.ships[slot].pickup.weapon else {
                continue;
            };
            let counts = self.world.ships[slot].armament;
            let Some(drop) =
                oag_weapons::projectile::mine::Drop::for_weapon(weapon, weapons, counts)
            else {
                continue;
            };
            let due = self.world.ships[slot]
                .pickup
                .advance_drop(self.dt, oag_weapons::projectile::mine::DROP_INTERVAL);
            if !due {
                continue;
            }
            let ship = &self.world.ships[slot];
            let mut point = oag_weapons::projectile::mine::drop_point(&ship.physics);
            if self.laid_from_rear {
                point -= ship.physics.body.forward() * REAR_ANCHOR_BACK;
            }
            // A full array drops this mine and not the drop: the counter has
            // already been spent, so the cluster goes on laying the rest rather
            // than stalling. That matches `Projectiles::spawn`'s own rule -
            // a shot that cannot be taken is lost, not queued.
            let orientation =
                oag_weapons::projectile::mine::frozen_pose(ship.physics.body.orientation);
            let mut fuse = drop.fuse;
            if self.laid_mines_outlive_the_last && weapon == oag_tables::weapons::Weapon::Mine {
                let slots = self.world.projectiles.slots.iter();
                let live = slots.filter(|laid| laid.kind == Some(weapon)).count();
                fuse += MINE_LIFE_STEP * live as f32;
            }
            self.world
                .projectiles
                .lay(weapon, point, slot as u8, fuse, orientation);
            // **The Mine only.** `Weapon_DropMines` calls `Mine_Init`, which
            // plays `MINELAUNCH`, once per charge; `Weapon_FireBomb` never
            // calls the play function at all - see `Cue::MineLaunch`'s own
            // doc comment. Both weapons share this loop because they are one
            // mechanism in this engine, but the cue is the Mine's alone.
            if weapon == oag_tables::weapons::Weapon::Mine {
                self.cues.push(oag_gameplay::cue::CueEvent::new(
                    oag_gameplay::cue::Cue::MineLaunch,
                    slot,
                ));
            }
        }
    }
}

impl Race {
    /// Fires whatever Cannon the player is holding, for as long as the fire
    /// button is held down.
    ///
    /// **The countdown only advances while fire is held**, which is what makes
    /// this weapon behave as the original does: hold to
    /// fire at the authored `rate`, or tap repeatedly for a few frames of
    /// countdown per tap. `Cannon_UpdateReload` (`0x0883f424`) opens with
    /// `if (*(*(entity+0x94)+0x78) + 0x16 == 0) return;`, and that byte is the
    /// **held** state of `OPT_CTRL_FIRE` in the craft's own control record -
    /// the record the binary itself registers under the string `player_input`.
    /// An earlier revision read the same byte as a *track weapon-pad* flag and
    /// concluded the weapon self-fired; it does not. See
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
    ///
    /// **Every craft, not just slot 0** - and an opponent's half is *chosen,
    /// not measured, with no confidence score*. `Cannon_UpdateReload` gates on
    /// the fire-held byte of the firing craft's control record, and for an
    /// opponent that record is `Ai + 0x08`, so the byte is `Ai + 0x1e`.
    /// **Nothing in the image writes `Ai + 0x1e`, at any width, and
    /// `Ai_Construct`'s object is allocated without a zero-fill** while the
    /// craft object beside it is explicitly memset. So the original's gate is
    /// uninitialised heap: the *mechanism* is recovered, the *value* is
    /// undefined behaviour and there is no fact about the disc to score. See
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
    ///
    /// **An accident is not a design, so this is tuned rather than copied.**
    /// The project's standing ruling is that opponent behaviour is a design
    /// axis, not a fidelity one. An opponent holds the trigger while
    /// `oag_ai::Driver::holds_fire` says there is somebody in front worth
    /// hitting - see that method for what it is tuned for and for the two gates
    /// it deliberately drops. Held unconditionally instead, which is what the
    /// heap-garbage reading literally predicts, a craft sprays its whole
    /// thirty-round magazine at empty track a second and a half after the pickup
    /// lands, and the player mostly never sees the weapon at all.
    ///
    /// The Cannon's *cadence* is still the disc's - the countdown, the authored
    /// `rate` and the magazine are all measured. Only the decision to hold is
    /// ours.
    ///
    /// **A craft flown by the autopilot fires nothing**, and that half *is*
    /// measured: `Ship_UpdateCraft` (`0x08849618`) re-points `craft+0x78` at a
    /// blend buffer filled from the autopilot's own `Ai` record while
    /// `craft+0x1d4` is non-zero, and the player's autopilot is an `Ai` too - so
    /// it has the same unwritten hole, and the human pad's held byte is no longer
    /// what is read. `RaceSim::flown_for_the_player` is this port's stand-in for that
    /// condition; it covers the operator's `--autopilot` too, which the original
    /// has no equivalent of.
    ///
    /// Called from the tick right after `RaceSim::lay_mines`, for the same
    /// reason that one runs where it does: a round fired this tick leaves
    /// from where the craft was when the tick started.
    pub(super) fn advance_cannons(&mut self, inputs: &oag_gameplay::PlayerInputs) {
        let Some(cannon) = self
            .core
            .sim
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::cannon)
        else {
            // No table, or the table authors no Cannon - Pure's does not.
            // Nothing to arm with no `rounds`/`rate` to read.
            return;
        };
        // Built at most once for the whole grid: every craft's view of the field
        // needs the same ordering, and an opponent's trigger reads that view.
        let mut places = None;
        for slot in 0..self.core.sim.world.ship_count as usize {
            // A human slot follows its own pad; every other slot asks its own
            // driver. Not the literal slot 0, which is the same
            // only while slot 0 is the only human.
            if !self.core.may_use_pickup(slot) {
                continue;
            }
            // Asked before the trigger: a driver's view of the field is the dear part.
            let ship = &self.core.sim.world.ships[slot];
            if !ship.in_world() || ship.pickup.weapon != Some(oag_tables::weapons::Weapon::Cannon) {
                continue;
            }
            let holds_fire =
                if self.core.sim.world.controllers[slot] == oag_gameplay::Controller::Away {
                    false
                } else if self.core.sim.world.controllers[slot].is_human() {
                    // That slot's own held state. An autopilot blend takes the pad
                    // out of the loop entirely, exactly as above.
                    !self.core.sim.flown_for_the_player(slot)
                        && inputs
                            .get(slot)
                            .buttons
                            .is_held(oag_gameplay::input::Button::Square)
                } else if let Some(held) = self.core.sim.cannon_trigger_held(slot) {
                    held
                } else if self.core.sim.held_too_long(slot) {
                    true
                } else {
                    let places = places.get_or_insert_with(|| self.core.places());
                    let field = self.core.sim.field_for(slot, places);
                    let pilot = self.core.sim.firing_pilot(slot);
                    self.core.sim.world.ships[slot]
                        .driver
                        .holds_fire(&oag_ai::Context {
                            line: self.core.sim.line_of(slot),
                            tuning: &self.core.sim.ai_tuning,
                            pilot: &pilot,
                            field: &field,
                            yaw_ceiling: None,
                            airbrakes: None,
                            air_trim: 0.0,
                            pack_lead: None,
                            plan: None,
                        })
                };
            if !holds_fire {
                // The trigger is up. Pulse's countdown stays where it stopped, so the next
                // squeeze resumes it; a later title's goes to zero
                // (`oag_title::weapons::Weapons::cannon_release_zeroes_clock`).
                if self.core.sim.cannon_release_zeroes_clock {
                    self.core.sim.world.ships[slot]
                        .pickup
                        .release_cannon_trigger();
                }
                continue;
            }
            self.advance_one_cannon(slot, &cannon);
        }
    }

    /// One craft's Cannon countdown, and the round it puts in the air when the
    /// countdown reaches zero. See [`Self::advance_cannons`] for the gates.
    fn advance_one_cannon(&mut self, slot: usize, cannon: &oag_tables::weapons::CannonStats) {
        let gift = self.core.sim.gift_cannon_of(slot);
        let cannon = &self.core.sim.cannon_stats_of(slot, cannon);
        // Saturating: a disc that ever authored more than 255 rounds
        // would clamp here rather than panic, and none measured does.
        let rounds = cannon.rounds.max(0.0).round() as u8;
        let Some(remaining) = self.core.sim.world.ships[slot]
            .pickup
            .advance_cannon_reload(self.core.sim.dt, cannon.rate, rounds)
        else {
            // The countdown moved but has not reached zero yet.
            return;
        };
        let ship = &self.core.sim.world.ships[slot];
        // **The low bit of the count remaining after this round**, not
        // before it - `Weapon_FireCannon` reads `craft->shots & 1` after
        // `Cannon_UpdateReload`'s own decrement, and
        // `Held::advance_cannon_reload` hands back exactly that number.
        // See `oag_weapons::projectile::cannon::launch`.
        let (position, velocity) = oag_weapons::projectile::cannon::launch(
            &ship.physics,
            &ship.handling.dimensions,
            remaining & 1 != 0,
        );
        // A full array drops this round and not the countdown, the same
        // rule `RaceSim::lay_mines` follows: the round has already been
        // spent, so a Cannon held by a craft in a saturated pool simply
        // stops putting anything in the air until a slot frees up. The cue
        // follows the same gate - a round that never left plays nothing -
        // see `Cue::Cannon`'s own doc comment for why this is the push site
        // rather than `spend_pickup`'s own Cannon arm, which never fires.
        //
        // The round is born carrying the craft's up, not world up: the flight
        // never reads it (the Cannon flies no probe) but the drawn pose does
        // (`projectile_model_matrices`), and `Cannon_Init` (`0x088648ec`) copies
        // the craft's muzzle anchor into the round's basis, so a round off a
        // banked craft is drawn rolled with it. Measured basis `(up x f, up, f)`
        // only on a near-flat track, where it cannot tell the two apart; that it
        // is the craft's up on a bank is the anchor copy read, not measured
        // (`cannon-quake-leachbeam.md`).
        if self.core.sim.world.projectiles.spawn_riding(
            oag_tables::weapons::Weapon::Cannon,
            position,
            velocity,
            slot as u8,
            ship.physics.body.up(),
            0.0,
        ) {
            let fired = if gift.is_some() {
                oag_gameplay::cue::Cue::CannonHeavy
            } else {
                oag_gameplay::cue::Cue::Cannon
            };
            self.core
                .sim
                .cues
                .push(oag_gameplay::cue::CueEvent::new(fired, slot));
            // The press that starts a burst announces once; the rounds that follow
            // while fire is held do not (`Weapon_RequestFire` runs on the press, the
            // rounds come from `Cannon_UpdateReload`), or the warning's 2.0 s timer
            // would restart on every round and never reach a lit phase.
            #[cfg(feature = "hud")]
            // A gifted magazine is topped up a clip at a time, so each clip's first round
            // announces (chosen).
            if gift.map_or(remaining + 1 == rounds, |gift| {
                (remaining + 1).is_multiple_of(gift.per_gift().max(1))
            }) {
                self.core
                    .note_incoming_fire(slot, oag_tables::weapons::Weapon::Cannon);
            }
        }
    }
}

impl RaceSim {
    /// Locks a target if there is one and puts one missile in the air for `slot`.
    ///
    /// Returns whether anything left the rail. **`false` now means the array was
    /// full and nothing else** - a missing lock is no longer a refusal, for the
    /// reason `oag_weapons::projectile::missile::lock` records at length:
    /// `Ship_FireHeldWeapon` (`0x08844ae8`) fires on both arms of its lock test
    /// and passes a null target on the unlocked one. An unguided missile rides
    /// the floor, glances off walls and detonates on the recovered
    /// `missile::Endings::life_seconds` timer.
    ///
    /// # The lock test is shared; the hold is not
    ///
    /// `oag_weapons::projectile::missile::lock` - the window, cone and
    /// along-track screen `Ship_AcquireLock` (`0x08844784`) runs - is evaluated
    /// for every slot alike, so a missile's *candidate* target does not depend on
    /// who fired it. See "The player and an opponent use the same rule, on
    /// purpose" below.
    ///
    /// **Whether that candidate is used is a second, separate question, and it is
    /// not shared.** `Ship_FireHeldWeapon` reads the candidate only when
    /// `entity+0x860 & 1` is set, and that bit is written by `HudSight_Update`
    /// alone - the reticle, which this project has found no evidence runs for
    /// anything but the craft the HUD is drawn for. So the craft that owns the
    /// reticle (every person-flown slot) additionally needs its simulation lock
    /// ([`RaceSim::lock_taken`]: the reticle law over a camera-free projection, held
    /// past [`sight::HOLD_SECONDS`]) before its candidate is passed through; an
    /// opponent's candidate is used as soon as `lock` finds one, exactly as
    /// before this gate landed.
    /// **Not recovered and not ported**: whether an opponent's craft has its own
    /// copy of that bit and something in the original ever sets it - if it does
    /// not, every AI-fired missile in the original is unguided regardless of
    /// `Ship_AcquireLock`'s answer, which would make this engine's opponents
    /// strictly better shots than the original's. See the thread's `## Open`.
    ///
    /// # The player and an opponent use the same rule, on purpose
    ///
    /// `RaceSim::opponent_decides` decides whether an *opponent* pulls the trigger -
    /// the original's law (`oag_ai::weapon_ai`) under the original's driver, or
    /// `oag_ai::Driver::wants_to_fire` under ours (`crate::FireLaw`) - and its gates are about that decision: is
    /// there somebody in the shot's path, has the roll come up. They are not
    /// the weapon's rule. `Ship_AcquireLock` is, and the original runs it for the
    /// player's craft; running it here for both means a missile's candidate
    /// target does not depend on who fired it.
    ///
    /// So an opponent's shot is gated twice - by its own willingness *and* by the
    /// lock - which is the original's arrangement rather than an extra of ours.
    ///
    /// `pub` rather than `pub(super)` so `crates/raceplay/tests/missile_ground_truth.rs`
    /// can reach it: an integration test links the *library*, so nothing narrower
    /// is visible to one. `oag-game` is the composition root and
    /// `scripts/check-dependency-rules.py` forbids anything depending on it, so
    /// `pub` here reaches the tests and the binary and nothing else.
    pub fn fire_missile(&mut self, slot: usize, stats: &oag_tables::weapons::MissileStats) -> bool {
        let count = self.world.ship_count as usize;
        let ship = &self.world.ships[slot];
        let (position, velocity, launch_kmh) = oag_weapons::projectile::missile::launch(
            &ship.physics,
            &ship.handling.dimensions,
            stats,
            &self.class,
        );
        // The lock is taken from the **nose**, where the missile actually starts,
        // rather than from the craft's centre: the near bound of the authored
        // window is ten units and a hull is four long, so measuring from the
        // wrong end moves the boundary by most of a craft.
        let candidate = oag_weapons::projectile::missile::lock(
            &self.world.ships[..count],
            slot as u8,
            position,
            ship.physics.body.forward(),
            stats,
            self.course.as_deref().map(oag_race::Course::length),
        );
        // Only a person-flown craft needs the extra hold - see
        // "The lock test is shared; the hold is not" above. A press before the
        // brackets close still fires, same as an opponent's shot always does;
        // it just carries no candidate through.
        let target = candidate.filter(|_| self.lock_taken(slot).unwrap_or(true));
        // `target` is passed through as it comes, `None` included: that is the
        // original's null pointer, and `Missile_Update` skips its whole guidance
        // block on it rather than treating it as an error.
        let fired = self.world.projectiles.spawn_guided(
            oag_tables::weapons::Weapon::Missile,
            position,
            velocity,
            slot as u8,
            target,
            launch_kmh,
            self.world.ships[slot].launch_normal(),
        );
        // Both `Race::spend_pickup`'s player press and
        // `RaceSim::fire_opponent_missile` reach here, so pushing the cue in
        // this one place - only when something actually left the rail -
        // covers both, matching `Missile_Init`'s own single call site. See
        // `Cue::Missile`'s own doc comment.
        if fired {
            self.cues.push(oag_gameplay::cue::CueEvent::new(
                oag_gameplay::cue::Cue::Missile,
                slot,
            ));
        }
        fired
    }
}

/// The cue a Missile's ending plays, if it is one whose trigger is read.
///
/// A craft hit plays [`oag_gameplay::cue::Cue::MissileHitShip`]. A detonation on nothing
/// plays [`oag_gameplay::cue::Cue::MissileExpire`], except the last wall of Pulse, Pure and
/// HD, which plays the glance's [`oag_gameplay::cue::Cue::MissileHitWall`]
/// (`docs/ghidra/functions/vita-2048-eu-v104/missile-endings.md`, "Pulse, HD and Omega").
/// A laid charge's ending plays nothing ([`oag_weapons::projectile::ImpactSound`]).
pub(super) fn missile_ending_cue(
    impact: &oag_weapons::projectile::Impact,
) -> Option<oag_gameplay::cue::Cue> {
    use oag_gameplay::cue::Cue;
    use oag_weapons::projectile::ImpactSound;
    if impact.kind != oag_tables::weapons::Weapon::Missile {
        return None;
    }
    match impact.sound {
        ImpactSound::Silent => None,
        ImpactSound::Glance => Some(Cue::MissileHitWall),
        ImpactSound::Ending if impact.struck.is_some() => Some(Cue::MissileHitShip),
        ImpactSound::Ending => Some(Cue::MissileExpire),
    }
}

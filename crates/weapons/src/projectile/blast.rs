//! What a hit is worth: which weapon's numbers to spend, and on whom.
//!
//! Split from `projectile.rs` under the 1,000-line rule; re-exported from
//! [`super`]. This runs after a projectile has stopped and reads a weapon table;
//! the parent runs while one moves and reads only geometry.

use crate::Craft;
use oag_core::math::Vec3;
use oag_tables::weapons::{Weapon, WeaponStats};

use super::cannon;

/// What one weapon's blast is worth, read off the table the player's disc
/// authors. A struct so [`blast`] stays under `clippy::too_many_arguments` and
/// same-typed numbers cannot be swapped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlastStats {
    /// The weapon that made the blast, named in a hit it records ([`super::WeaponHit`]).
    pub weapon: Weapon,
    /// `<Stats blastradius>`: how far the blast reaches.
    pub radius: f32,
    /// `<Stats damage>`: what it costs a craft's energy, with no falloff.
    pub damage: f32,
    /// `<Stats blastforce>`: the impulse at the centre, falling off linearly.
    pub force: f32,
    /// `<Stats slowdown_time>`: seconds of slowdown credited to a victim's
    /// pending slot. Not a blast term like the others: it is spent on the
    /// victim's timer, credited whether or not a shield is up (the gate is at the
    /// drain), and the law is in `oag_physics::slowdown`. Authored on all four
    /// shipped PSP tables; see `oag_tables::weapons`.
    pub slowdown_time: f32,
}

/// One weapon's [`BlastStats`], or `None` for a table that did not load, a weapon
/// it does not author, or one this crate does not decode: all mean "spend no
/// blast". An impact with no authored numbers is a bug upstream in
/// [`crate::pickup::IMPLEMENTED`], not something to default over.
pub fn blast_stats(
    weapons: Option<&oag_tables::weapons::WeaponStats>,
    kind: Weapon,
) -> Option<BlastStats> {
    let weapons = weapons?;
    match kind {
        Weapon::Rocket => weapons.rocket().map(|s| BlastStats {
            weapon: Weapon::Rocket,
            radius: s.blastradius,
            damage: s.damage,
            force: s.blastforce,
            slowdown_time: s.slowdown_time,
        }),
        Weapon::Missile => weapons.missile().map(|s| BlastStats {
            weapon: Weapon::Missile,
            radius: s.blastradius,
            damage: s.damage,
            force: s.blastforce,
            slowdown_time: s.slowdown_time,
        }),
        Weapon::Plasma => weapons.plasma().map(|s| BlastStats {
            weapon: Weapon::Plasma,
            radius: s.blastradius,
            damage: s.damage,
            force: s.blastforce,
            slowdown_time: s.slowdown_time,
        }),
        // `blastdamage` and `blastForce`, spent when the blade ends; the ricochet pair is
        // [`ricochet_stats`].
        Weapon::Shuriken => weapons.shuriken().map(|s| BlastStats {
            weapon: Weapon::Shuriken,
            radius: s.blastradius,
            damage: s.blastdamage,
            force: s.blastforce,
            slowdown_time: s.slowdown_time,
        }),
        Weapon::Mine => weapons.mine().map(|s| BlastStats {
            weapon: Weapon::Mine,
            radius: s.blastradius,
            damage: s.damage,
            force: s.blastforce,
            slowdown_time: s.slowdown_time,
        }),
        // `blastradius`, not `damageradius`: the only blast path read at
        // instruction level spends `blastradius` for both halves; see
        // `oag_tables::weapons::BombStats`.
        Weapon::Bomb => weapons.bomb().map(|s| BlastStats {
            weapon: Weapon::Bomb,
            radius: s.blastradius,
            damage: s.damage,
            force: s.blastforce,
            slowdown_time: s.slowdown_time,
        }),
        _ => None,
    }
}

/// What a Shuriken costs a craft it passes in flight: `rhicochetdamage` and `rhicochetForce`,
/// over the same `blastradius` and `slowdown_time`.
fn ricochet_stats(weapons: Option<&WeaponStats>) -> Option<BlastStats> {
    weapons?.shuriken().map(|s| BlastStats {
        weapon: Weapon::Shuriken,
        radius: s.blastradius,
        damage: s.ricochet_damage,
        force: s.ricochet_force,
        slowdown_time: s.slowdown_time,
    })
}

/// Whom a tripped Bomb pushes, `oag_title::weapons::Weapons::bomb_reach`. The damage is the
/// tripping craft's alone either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BombReach {
    /// Every craft in the radius, the one that laid it included.
    Everyone,
    /// Every craft in the radius but the one that laid it.
    AllButLayer,
}

/// Costs one craft a hit: full [`BlastStats::damage`] and [`BlastStats::slowdown_time`].
///
/// Damage goes through [`oag_physics::damage::apply_weapon`], so the state gate, weapons-off
/// halving and clamp are the recovered ones. The slowdown credit is not gated on the shield
/// here: every one of the original's writers of `entity+0x130` simply adds, and the gate is
/// at the drain ([`crate::slowdown`]), which discards the pending figure, so a hit one tick
/// before a shield expires is lost.
///
/// `hits` has one [`super::WeaponHit`] per ship slot, set and never cleared: whether a fired
/// Shield swallowed this hit, and whether it landed. An out-parameter because the caller is
/// two layers up and [`super::step`] already returns the other thing callers want.
fn hurt<S: Craft>(
    ship: &mut S,
    slot: usize,
    stats: &BlastStats,
    rules: oag_physics::DamageRules,
    hits: &mut [super::WeaponHit],
) {
    *ship.pending_slowdown_mut() += stats.slowdown_time;
    let dimensions = ship.dimensions();
    let report =
        oag_physics::damage::apply_weapon(ship.physics_mut(), &dimensions, stats.damage, rules);
    super::hit::record(hits, slot, stats.weapon, &report);
}

/// Spends one blast on every craft inside its radius but `spared`: full
/// [`BlastStats::damage`] with no falloff, and a [`BlastStats::force`] impulse away from
/// `point` that falls off linearly. Returns how many craft it reached.
///
/// Only a Shuriken's ending does this in the original (`FUN_088708d4`, which spares the
/// thrower; `docs/ghidra/functions/psp-pulse-usa/shuriken.md`, "What a blade costs"): every
/// other weapon damages the one craft it met, [`blast_direct_hit`] and [`blast_mine_trip`].
pub fn blast<S: Craft>(
    ships: &mut [S],
    point: Vec3,
    stats: &BlastStats,
    spared: Option<u8>,
    how: BlastPush,
    rules: oag_physics::DamageRules,
    hits: &mut [super::WeaponHit],
) -> usize {
    let mut reached = 0;
    for (slot, ship) in ships.iter_mut().enumerate() {
        if !ship.active() || spared.is_some_and(|spared| usize::from(spared) == slot) {
            continue;
        }
        if (ship.physics().body.position - point).length() > stats.radius {
            continue;
        }
        reached += 1;
        hurt(ship, slot, stats, rules, hits);
        push(ship, point, stats, how);
    }
    reached
}

/// How a blast's push reaches a craft; the title's choice,
/// `oag_title::weapons::Weapons::blast_push`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlastPush {
    /// Posted into [`oag_physics::ShipState::pending_impulse`] from the craft's nose point,
    /// which its next physics step drains as `Ship_ApplyCollisionImpulse` does (a push along one
    /// body axis, the title's; the collision stun; nothing under a running Shield). See
    /// [`post_impulse`].
    Posted,
    /// A velocity change at once, radially from the craft's centre, with no stun. See
    /// [`immediate_impulse`].
    Immediate,
}

/// One blast's push on one craft, by the title's [`BlastPush`].
fn push<S: Craft>(ship: &mut S, point: Vec3, stats: &BlastStats, how: BlastPush) {
    match how {
        BlastPush::Posted => post_impulse(ship, point, stats),
        BlastPush::Immediate => immediate_impulse(ship, point, stats),
    }
}

/// Posts one blast's push on a craft: [`oag_physics::wall::post_blast_impulse`] onto
/// [`oag_physics::ShipState::pending_impulse`], which the craft's next physics step drains
/// as `Ship_ApplyCollisionImpulse` does (a forward-axis push and the collision stun).
///
/// **Recovered.** Every blast function the original has writes the pending slot at
/// `entity+0x110` with this falloff and no clamp: `Weapon_PostBlastImpulse` (`0x0886794c`,
/// the Mine), `Bomb_ApplyBlast` (`0x088643d0`), `Plasma_ApplyBlastForce` (`0x0886ae08`),
/// `Rocket_ApplyBlastForce` (`0x0886ee88`), `Missile_ApplyBlastForce` (`0x08868ea4`). The
/// Mine's and the Plasma's measure from the struck craft's nose point (`T+0x50`); the other
/// three write the same object's `+0x110` and are taken to read the same point (their
/// pages say only "position"). See `docs/ghidra/functions/psp-pulse-usa/contact-response.md`,
/// "Wired: every blast posts its push".
///
/// The reach is tested on the nose point too, so the falloff is never negative here
/// (`Plasma_ApplyBlastForce` gates on `d < blastradius` off the same point). A zero
/// `radius` reaches nothing.
fn post_impulse<S: Craft>(ship: &mut S, point: Vec3, stats: &BlastStats) {
    let force = stats.force * ship.blast_force_multiplier();
    let state = ship.physics_mut();
    let reach = (oag_physics::wall::nose_point(state) - point).length();
    if reach >= stats.radius {
        return;
    }
    oag_physics::wall::post_blast_impulse(state, point, stats.radius, force);
}

/// The velocity change at once: the `1.0 - d / blastradius` falloff of [`post_impulse`],
/// away from the craft's centre.
///
/// A craft on the blast centre has no direction: push up, which depends on no axis of the
/// craft or track. A zero `radius` is guarded: it admits only `d <= 0`.
fn immediate_impulse<S: Craft>(ship: &mut S, point: Vec3, stats: &BlastStats) {
    let offset = ship.physics().body.position - point;
    let distance = offset.length();
    if distance > stats.radius {
        return;
    }
    let direction = if distance > 1e-4 {
        offset.normalize()
    } else {
        Vec3::Y
    };
    let falloff = if stats.radius > 0.0 {
        1.0 - distance / stats.radius
    } else {
        1.0
    };
    let force = stats.force * ship.blast_force_multiplier();
    ship.physics_mut()
        .body
        .apply_impulse(direction * (falloff * force));
}

/// Spends a tripped mine on the one craft that tripped it.
///
/// **Recovered.** `Mine_SweepCraftTrigger` (`0x08867b50`) raises the mine's
/// destroy bit for the first craft inside `trigger_radius` and, only if that
/// craft is also inside `blastradius` (`stats->0xec`), calls
/// `Weapon_PostBlastImpulse(pool, mine, craft)` (`0x0886794c`,
/// `contact-response.md`): `damage` (`+0xe8`), `slowdown_time` (`+0xfc`) and a
/// `(1 - d/blastradius) * blastforce` impulse into `+0x110`, for that craft
/// alone. Teardown only spawns the explosion. So a craft tripping from between
/// the two radii takes nothing, and a bystander inside `blastradius` neither.
pub(super) fn blast_mine_trip<S: Craft>(
    ships: &mut [S],
    point: Vec3,
    stats: &BlastStats,
    struck: u8,
    how: BlastPush,
    rules: oag_physics::DamageRules,
    hits: &mut [super::WeaponHit],
) {
    let Some(ship) = ships.get_mut(struck as usize).filter(|s| s.active()) else {
        return;
    };
    let distance = (ship.physics().body.position - point).length();
    if distance >= stats.radius {
        return;
    }
    hurt(ship, usize::from(struck), stats, rules, hits);
    push(ship, point, stats, how);
}

/// Spends a Shuriken's ricochet on the one craft it passed: the damage whatever the
/// distance, the push inside `blastradius` alone.
///
/// **Recovered.** `FUN_0887041c` hands the craft `rhicochetdamage` and `rhicochetForce`
/// through `FUN_08870b78` and `FUN_08870e04`, which test and push that craft and no other
/// (`docs/ghidra/functions/psp-pulse-usa/shuriken.md`, "What a blade costs").
fn ricochet<S: Craft>(
    ships: &mut [S],
    point: Vec3,
    stats: &BlastStats,
    struck: u8,
    how: BlastPush,
    rules: oag_physics::DamageRules,
    hits: &mut [super::WeaponHit],
) {
    if let Some(ship) = ships.get_mut(usize::from(struck)).filter(|s| s.active()) {
        hurt(ship, usize::from(struck), stats, rules, hits);
        push(ship, point, stats, how);
    }
}

/// Spends a Rocket's, Missile's or Plasma's craft hit, or a Bomb's trip: full
/// [`BlastStats::damage`] and [`BlastStats::slowdown_time`] to `struck` alone, plus a
/// [`BlastStats::force`] impulse, falling off as [`blast`]'s does, to every active craft
/// within [`BlastStats::radius`] except `spared`.
///
/// **Recovered**, and the same on every title for the three flyers, whose `spared` is the
/// firer (`docs/gameplay/weapon-lineage.md`, "Who a hit damages, and who it pushes"). On
/// Pulse: `Rocket_HitCraft` (`0x0886ebdc`) and `Rocket_ApplyBlastForce` (`0x0886ee88`),
/// `Missile_HitCraft` (`0x08869054`) and `Missile_ApplyBlastForce` (`0x08868ea4`),
/// `Plasma_HitCraft` (`0x0886ad60`) and `Plasma_ApplyBlastForce` (`0x0886ae08`). The Bomb is
/// `Bomb_ApplyBlast` (`0x088643d0`), whose `spared` is the title's [`BombReach`].
///
/// `struck` takes its damage whatever the distance, and is not excluded from the impulse
/// sweep: it takes a near-full falloff on top.
#[allow(
    clippy::too_many_arguments,
    reason = "the seven facts of a direct hit it always took, and the title's push"
)]
pub(super) fn blast_direct_hit<S: Craft>(
    ships: &mut [S],
    point: Vec3,
    stats: &BlastStats,
    struck: u8,
    spared: Option<u8>,
    how: BlastPush,
    rules: oag_physics::DamageRules,
    hits: &mut [super::WeaponHit],
) {
    if let Some(ship) = ships.get_mut(usize::from(struck)).filter(|s| s.active()) {
        hurt(ship, usize::from(struck), stats, rules, hits);
    }

    for (slot, ship) in ships.iter_mut().enumerate() {
        if !ship.active() || spared.is_some_and(|spared| usize::from(spared) == slot) {
            continue;
        }
        push(ship, point, stats, how);
    }
}

/// What [`super::step`] does with every impact one tick produced. The Cannon
/// takes its own arm because it has no radius to sweep; see [`cannon::apply_impact`].
pub(super) fn apply_impacts<S: Craft>(
    ships: &mut [S],
    weapons: Option<&WeaponStats>,
    impacts: &[Option<super::Impact>],
    how: BlastPush,
    bomb_reach: BombReach,
    rules: oag_physics::DamageRules,
    hits: &mut [super::WeaponHit],
) {
    for impact in impacts.iter().flatten() {
        // A detonation that only shows an explosion: [`super::Impact::blast`].
        if !impact.blast {
            continue;
        }
        if impact.kind == Weapon::Cannon {
            cannon::apply_impact(ships, weapons, impact, rules, hits);
            continue;
        }
        // A Disruptor has no blast: its effect lands on the struck craft alone,
        // gated as `Disruptor_ApplyEffect` gates it (`crate::disruption::land`),
        // with no damage or slowdown.
        if impact.kind == Weapon::Disruptor {
            if let (Some(struck), Some(kind), Some(stats)) = (
                impact.struck,
                impact.effect,
                weapons.and_then(WeaponStats::disruptor),
            ) && let Some(ship) = ships.get_mut(struck as usize)
            {
                crate::disruption::land(ship, kind, &stats);
            }
            continue;
        }
        let passed = impact.kind == Weapon::Shuriken && impact.struck.is_some();
        let stats = if passed {
            ricochet_stats(weapons)
        } else {
            blast_stats(weapons, impact.kind)
        };
        let Some(stats) = stats else {
            continue;
        };
        // The firer's `weapon_damage_multiplier` scales what the hit costs.
        let stats = BlastStats {
            damage: stats.damage * owner_multiplier(ships, impact.owner),
            ..stats
        };
        let (point, owner) = (impact.point, Some(impact.owner));
        let Some(struck) = impact.struck else {
            blast(ships, point, &stats, owner, how, rules, hits);
            continue;
        };
        match impact.kind {
            Weapon::Mine => blast_mine_trip(ships, point, &stats, struck, how, rules, hits),
            Weapon::Shuriken => ricochet(ships, point, &stats, struck, how, rules, hits),
            kind => {
                let spared = match (kind, bomb_reach) {
                    (Weapon::Bomb, BombReach::Everyone) => None,
                    _ => owner,
                };
                blast_direct_hit(ships, point, &stats, struck, spared, how, rules, hits);
            }
        }
    }
}

/// The `weapon_damage_multiplier` of the craft in slot `owner`; `1` for an owner that is not a
/// craft.
pub(super) fn owner_multiplier<S: Craft>(ships: &[S], owner: u8) -> f32 {
    ships
        .get(usize::from(owner))
        .map_or(1.0, Craft::damage_multiplier)
}

#[cfg(test)]
mod tests;

//! The Rocket: up to three at once, fanned by the angle its own `<Stats>` authors.
//!
//! Split from `projectile.rs` under the 1,000-line rule, like [`super::missile`]
//! and [`super::mine`]. The flight model stays in [`super::Projectiles::advance`]:
//! it is what every floor-following projectile does.

use oag_core::math::Vec3;
use oag_physics::ShipState;
use oag_tables::weapons::RocketStats;

use super::KMH_PER_UNIT_PER_SECOND;

/// How many rockets a press puts in the air at most, and the volley of a craft that
/// authors no count ([`crate::armament::CraftArmament`]).
///
/// **Recovered, confidence 88.** `Weapon_FireRocket` (`0x0886e104`) makes three
/// calls to one spawn helper, no timer between them: the craft's matrix, rotated
/// `+spread`, rotated `-spread`. See
/// `docs/ghidra/functions/psp-pulse-usa/weapon-fire.md`.
pub const ROCKET_SHOTS: usize = crate::armament::MAX_ROCKETS as usize;

/// How long a rocket that hits nothing stays in the air, in seconds.
///
/// **Recovered, confidence 90.** `RocketPool_Update` (`0x0886de60`) tests
/// `5.0 < rocket+0x48` in its second pass and sets the wall's retire bit; the
/// teardown releases the trail with no explosion or blast, so an expired rocket
/// vanishes (`docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`, "What a
/// rocket hit spends"). Tested after the tick, strictly greater.
pub const LIFETIME_SECONDS: f32 = 5.0;

/// How much slower than the class a rocket leaves, until its first surface hit, on a title
/// whose `Rocket_Init` takes the display matrix ([`super::LaunchScale::DisplayScaled`]).
///
/// **Measured on Pulse PSP, confidence 88** (PPSSPP, Venom, six rockets over two runs):
/// the first four updates read 166.67 units/s, 0.75 x `venomspeed` 800 km/h / 3.6.
/// `Rocket_Init` copies the craft's display matrix, carrying `g_craft_scale` (0.75), and
/// scales its direction row by `SpeedForClass / 3.6`; the first surface-probe hit in
/// `Rocket_Update` renormalises to the class speed (the divide at `0x0885d6c8`), 222.22
/// units/s. `launchSpeed` plays no part. Why the step lands on the fourth update was not
/// separated from the age. Venom only; Flash, Rapier and Phantom not run. See
/// `rocket-visuals.md`, 2026-10-01 section. Pure's does the same
/// (`docs/ghidra/functions/psp-pure-usa/floor-follow.md`, "Watched live"). HD's does not
/// (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The Rocket's launch scale").
///
/// It is [`oag_physics::hover::TARGET_GLOBAL_SCALE`], the same global.
pub const LAUNCH_SPEED_SCALE: f32 = oag_physics::hover::TARGET_GLOBAL_SCALE;

/// One press's rockets: `(position, velocity)` pairs, as many as the craft's count says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volley {
    shots: [(Vec3, Vec3); ROCKET_SHOTS],
    len: usize,
}

impl core::ops::Deref for Volley {
    type Target = [(Vec3, Vec3)];

    fn deref(&self) -> &Self::Target {
        &self.shots[..self.len]
    }
}

/// Where a craft launches its rockets from, and how fast.
///
/// Returns `count` `(position, velocity)` pairs (`count` is clamped to
/// `1..=`[`ROCKET_SHOTS`]). Three are the original's order (straight, `+spread`,
/// `-spread`): it decides each projectile's slot, and the slot is hashed state. Two are
/// `+spread` and `-spread`, one is straight: **chosen, not measured**, the centred
/// subsets of the three; the executable's loop over a count below three is unread.
///
/// # What is recovered here, and what is not
///
/// **Recovered.** Three leave together, sharing the craft's position and differing
/// by a rotation from `<Rocket spread>` and its negation; `spread` is radians
/// (from the `vcst_s(5)` = `2/pi` the original multiplies by before
/// `vcos_s`/`vsin_s`, Allegrex's radians-to-quarter-turns).
///
/// **Ours.**
///
/// - The axis the fan rotates about. The original builds its rotation through four
///   `vpfxs`-prefixed lanes and the axis was not read back; the craft's up is what
///   a lateral spread wants.
/// - **The launch point is the craft's own position, measured 2026-10-01**: a live
///   `Rocket_Update` probe reads the spawn at `124.5, -47.9, -196.9` against the
///   body's `124.5, -47.9, -197.0`. An earlier forward push by the hull extent was
///   this engine's. [`super::nearest_hit`] excludes the owner already.
/// - **The speed is `scale` x the class speed at launch, then the class's alone.** Pulse
///   PSP's probe reads 166.67 and then 222.22 units/s, `venomspeed` 800 km/h / 3.6
///   (`rocket-visuals.md`, 2026-10-01 section); HD holds 222.22 from the first update.
///   `launchSpeed` plays no part in Pulse's `Rocket_Init` or `Rocket_Update` and what it
///   is for on a Rocket is not found. The craft's velocity is not inherited. See
///   [`LAUNCH_SPEED_SCALE`].
///
/// # The authored speeds are km/h, not units per second
///
/// **Recovered, confidence 84**
/// (`docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`).
/// `Rocket_SpeedForClass` (`0x0885d1b0`) returns the authored float with no
/// arithmetic and both callers divide by `3.6`. Spending them as units per second
/// flew a Venom rocket at `1000` units/s (3600 km/h on the HUD) instead of `222`.
/// The conversion is at the call site, not in [`RocketStats::speed_for`],
/// mirroring the original.
#[must_use]
pub fn launch(
    state: &ShipState,
    stats: &RocketStats,
    class: &str,
    count: u8,
    scale: super::LaunchScale,
) -> Option<Volley> {
    let forward = state.body.forward();
    let up = state.body.up();
    // The craft's own position, shared by all three (`Rocket_Init` places the
    // rocket where it is handed).
    let origin = state.body.position;
    let speed = stats.speed_for_named(class)? / KMH_PER_UNIT_PER_SECOND * scale.scale();

    // The original's order. A zero `spread` collapses all three onto one ray: a
    // file authoring no fan, not a broken weapon.
    let angles = match count.clamp(1, ROCKET_SHOTS as u8) {
        1 => &[0.0][..],
        2 => &[stats.spread, -stats.spread][..],
        _ => &[0.0, stats.spread, -stats.spread][..],
    };
    let mut volley = Volley {
        shots: [(origin, Vec3::ZERO); ROCKET_SHOTS],
        len: angles.len(),
    };
    for (shot, &angle) in volley.shots.iter_mut().zip(angles) {
        let direction = oag_core::math::quat_from_axis_angle(up, angle) * forward;
        *shot = (origin, direction * speed);
    }
    Some(volley)
}

/// Puts a volley in the air, each rocket carrying the class speed it is
/// renormalised to on its first surface hit.
///
/// [`launch`] leaves at `scale` x the class speed; the class speed
/// rides in [`super::Projectile::launch_speed_kmh`] (see
/// [`super::Projectiles::advance`]'s Rocket arm). One entry point for both halves,
/// so dropping either fails a test. Each rocket rides `normal` until its first
/// probe adopts a surface: `Rocket_Init` stores `-(craft+0xb10)`, the located track
/// sample's up, which the caller passes (`oag_gameplay::Ship::track_up` through
/// [`crate::Craft::launch_normal`]; `rocket-visuals.md`, "The launch normal is the track's,
/// not the craft's").
///
/// Returns how many left, or `None` where the table authors no speed for this
/// race's class.
#[allow(
    clippy::too_many_arguments,
    reason = "the facts of one press and the title's launch scale, passed as the pool and the craft are"
)]
pub fn fire(
    projectiles: &mut super::Projectiles,
    state: &ShipState,
    stats: &RocketStats,
    class: &str,
    owner: u8,
    count: u8,
    normal: Vec3,
    scale: super::LaunchScale,
) -> Option<usize> {
    let class_kmh = stats.speed_for_named(class)?;
    let shots = launch(state, stats, class, count, scale)?;
    let mut fired = 0;
    for &(position, velocity) in &*shots {
        if projectiles.spawn_riding(
            oag_tables::weapons::Weapon::Rocket,
            position,
            velocity,
            owner,
            normal,
            class_kmh,
        ) {
            fired += 1;
        }
    }
    Some(fired)
}

#[cfg(test)]
mod tests;

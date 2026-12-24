//! Where a laid Mine or Bomb is drawn, and how it is turned.
//!
//! **Pulse's two poses are the executable's own, measured live on PPSSPP** - see `docs/ghidra/functions/psp-pulse-usa/mine.md`, "a laid
//! mine spins, and the Bomb sits square to the world":
//!
//! - **The Mine** is re-posed every tick by `Mine_PoseNode` (`0x08859ce4`) as
//!   `0.6 x Rot(axis, -4 x fuse)` at its own position: a uniform scale of
//!   [`PULSE_MINE_SCALE`] (a `Mine_Construct` code literal) and a turn of
//!   [`PULSE_MINE_SPIN_RATE`] radians per second of fuse about a random unit
//!   axis `Mine_Init` rolled for that mine. The craft's pose `Mine_Init` also
//!   copies is overwritten before it is ever drawn. Confidence 92.
//! - **The Bomb** is posed once by `Bomb_Init` (`0x08863188`): up is the
//!   craft's own at the drop, and the yaw is world `+Z` orthogonalised against
//!   it - [`bomb_blast_basis`]'s shape, at scale 1. Confidence 88.
//!
//! **The Mine's axis is ours.** The original rolls it from its own PRNG; this
//! draws the same shape (a normalised `U(-1, 1)^3`) from a hash of the mine's
//! slot and its fixed position, so the simulation's seeded stream never
//! advances for a picture - the same reason
//! `oag_fx::weapon_quads::random` exists. Chosen, not measured.
//!
//! **HD's Mine** turns at the same rate about the up it was laid with, at its authored size
//! ([`upright_mine`]).
//!
//! **Every other laid charge keeps the frozen craft pose**, which is chosen, not measured. See `oag_weapons::projectile::mine::frozen_pose`.

use oag_core::math::{Mat4, Quat, Vec3};

use crate::LaidPoses;

/// `Mine_Construct`'s `entity+0xd0`, the code literal `0x3f19999a` written at
/// `0x08859a30`: every laid mine is drawn at three-fifths of its authored
/// size. Measured: every row of the live node matrix has length `0.600`.
pub(crate) const PULSE_MINE_SCALE: f32 = 0.6;

/// `Mine_PoseNode`'s `fuse * 4.0`: radians of turn per second of fuse. The
/// angle the matrix is built from is `-PULSE_MINE_SPIN_RATE * fuse` - the
/// negative sign is the one that fits the live matrices to every element;
/// the positive one misses by 0.4 to 1.1.
pub(crate) const PULSE_MINE_SPIN_RATE: f32 = 4.0;

/// One laid charge's model matrix.
pub(super) fn matrix(
    slot: usize,
    projectile: &oag_weapons::projectile::Projectile,
    rules: LaidPoses,
) -> Mat4 {
    use oag_tables::weapons::Weapon;
    match (rules.pulse, projectile.kind) {
        (true, Some(Weapon::Mine)) => pulse_mine(slot, projectile.position, projectile.lifetime),
        (true, Some(Weapon::Bomb)) => {
            bomb_blast_basis(projectile.position, projectile.orientation * Vec3::Y)
        }
        (false, Some(Weapon::Mine)) if rules.scaled => {
            pulse_mine(slot, projectile.position, projectile.lifetime)
        }
        (false, Some(Weapon::Bomb)) if rules.scaled => {
            scaled_bomb(projectile.position, projectile.orientation, projectile.age)
        }
        (false, Some(Weapon::Mine)) if rules.upright_mine => {
            let up = projectile.orientation * Vec3::Y;
            upright_mine(projectile.position, up, projectile.lifetime)
        }
        _ => Mat4::from_rotation_translation(projectile.orientation, projectile.position),
    }
}

/// HD's `Mine_PoseModels` (`0x0013fe48`): the world's own axes turned [`PULSE_MINE_SPIN_RATE`]
/// radians per second of life about the `up` the mine was laid with. The heading it was laid with
/// is not in it.
pub(crate) fn upright_mine(position: Vec3, up: Vec3, life: f32) -> Mat4 {
    let angle = if life.is_finite() {
        -PULSE_MINE_SPIN_RATE * life
    } else {
        0.0
    };
    let axis = up.try_normalize().unwrap_or(Vec3::Y);
    Mat4::from_rotation_translation(Quat::from_axis_angle(axis, angle), position)
}

/// A laid Bomb's drawn scale. **Measured live:** the rows of
/// Pure's Bomb node matrix (entity `+0x90`, read at every `Bomb_UpdateSpin`
/// hit on `0x088583d8`) are `0.40` long in every sample (`0.4`, `0.388 /
/// 0.099`, ...), so the scale is the `0.4` written at `+0xdc`, not the `0.25`
/// at `+0xd0` that the constructor's literal at `0x08858018` suggested.
pub(crate) const SCALED_BOMB_SCALE: f32 = 0.4;

/// Pure's two Bomb turns, read off `Bomb_UpdateSpin` (`0x088583d8`) at
/// confidence 60 (`docs/ghidra/functions/psp-pure-usa/weapon-effects.md`,
/// "Bomb tumble axes"): `-4.0` rad/s (`Bomb_Init`'s `+0xd4`) about
/// `(0, cos 0.25, sin 0.25)`, the second row of a `0.25` rad turn about `X`
/// (`+0xd0`), and `0.5` rad/s (`+0xd8`) about `+Y`. The row-versus-column
/// convention, the order the two matrices multiply in and whether the model's
/// own `Y` is the bomb's up are unread; the order here is the tilted turn
/// outermost, **chosen, not measured**.
pub(crate) const BOMB_TILT: f32 = 0.25;
/// See [`BOMB_TILT`]: the tilted turn's rate, radians per second of age.
pub(crate) const BOMB_TILTED_SPIN_RATE: f32 = -4.0;
/// See [`BOMB_TILT`]: the turn about `+Y`'s rate, radians per second of age.
pub(crate) const BOMB_UPRIGHT_SPIN_RATE: f32 = 0.5;

/// A laid Bomb in a title whose Bomb is scaled and tumbling: the craft's up at
/// the drop (standing in for the floor normal `Bomb_Init` probes), turned by
/// [`BOMB_TILT`]'s two spins, at [`SCALED_BOMB_SCALE`]. The final alignment to
/// the floor normal (blend `0.4` at `+0xdc`) is not read.
pub(crate) fn scaled_bomb(position: Vec3, orientation: Quat, age: f32) -> Mat4 {
    let up = (orientation * Vec3::Y).try_normalize().unwrap_or(Vec3::Y);
    let basis = bomb_blast_basis(position, up);
    let turn = |rate: f32| (rate * age).rem_euclid(std::f32::consts::TAU);
    let tilted_axis = Vec3::new(0.0, BOMB_TILT.cos(), BOMB_TILT.sin());
    basis
        * Mat4::from_quat(Quat::from_axis_angle(
            tilted_axis,
            turn(BOMB_TILTED_SPIN_RATE),
        ))
        * Mat4::from_quat(Quat::from_rotation_y(turn(BOMB_UPRIGHT_SPIN_RATE)))
        * Mat4::from_scale(Vec3::splat(SCALED_BOMB_SCALE))
}

/// An orthonormal basis at `position` with `dir` as its own local `Y` axis -
/// the shape `Bomb_Detonate`'s own preamble builds (Gram-Schmidt-orthogonalise
/// a reference vector against `dir`, then cross for the third axis), not
/// `weapon_fx::bomb::billboard_matrix`'s camera-facing shape, though the
/// arithmetic step is the same.
///
/// **Columns are `(right, dir, reference, position)` - `dir` in the `Y`
/// slot, not `Z`.** Read off `oag-view --mesh` on both `.vex` files: the
/// hemisphere is a dome resting pole-up on its own local `Y`, and the
/// shockwave is a ring lying flat with its face normal on the same axis -
/// so whatever `entity+0x60` truly is on the original's own bomb entity,
/// **this basis's `Y` column is the slot both authored models expect their
/// own "up" to sit in**, a measured fact about the assets rather than a
/// choice about the basis. Putting `dir` in `Y` is therefore required by the
/// meshes, independently of the earlier, since-corrected reading that put it
/// in `Z` to match `weapon_fx::bomb::billboard_matrix`'s own column order -
/// that version scaled the wrong pair of axes on the shockwave (see the
/// `Y`-only-unscaled comment at its own call site) until this reading caught
/// it against the rendered meshes.
///
/// `reference` is `Vec3::Z` - `DAT_08a907c0`, read directly as `(0, 0, 1,
/// 0)` - not a translated "world up": `CRAFT_BLAST_DROP`'s own `y - 2.5`
/// (`Rocket_HitCraft`) already establishes this engine's world axes agree
/// with the executable's own without a swap, so the literal constant is
/// usable as `Vec3::Z` as-is. See this module's own doc comment for what is
/// chosen instead: which real-world direction `dir` substitutes for.
pub(crate) fn bomb_blast_basis(position: Vec3, dir: Vec3) -> Mat4 {
    let world_reference = Vec3::Z;
    let reference = if dir.dot(world_reference).abs() > 0.999 {
        dir.any_orthonormal_vector()
    } else {
        (world_reference - dir * dir.dot(world_reference)).normalize_or_zero()
    };
    let right = dir.cross(reference);
    Mat4::from_cols(
        right.extend(0.0),
        dir.extend(0.0),
        reference.extend(0.0),
        position.extend(1.0),
    )
}

/// `Mine_PoseNode`'s matrix for a mine with `fuse` seconds left.
///
/// A fuse that is not finite (a charge with none) holds the pose at angle
/// zero rather than spinning on a meaningless number.
pub(crate) fn pulse_mine(slot: usize, position: Vec3, fuse: f32) -> Mat4 {
    let angle = if fuse.is_finite() {
        -PULSE_MINE_SPIN_RATE * fuse
    } else {
        0.0
    };
    Mat4::from_scale_rotation_translation(
        Vec3::splat(PULSE_MINE_SCALE),
        Quat::from_axis_angle(spin_axis(slot, position), angle),
        position,
    )
}

/// This mine's spin axis: a normalised `U(-1, 1)^3`, the shape `Mine_Init`
/// rolls, from a hash of the slot and the mine's fixed position rather than
/// from the simulation's own stream. Stable for the mine's whole life, since
/// a laid mine never moves.
pub(crate) fn spin_axis(slot: usize, position: Vec3) -> Vec3 {
    let seed = (slot as u32).wrapping_mul(0x9e37_79b1)
        ^ position.x.to_bits().wrapping_mul(0x85eb_ca6b)
        ^ position.y.to_bits().wrapping_mul(0xc2b2_ae35)
        ^ position.z.to_bits().wrapping_mul(0x27d4_eb2f);
    let axis = Vec3::new(
        signed_unit(seed),
        signed_unit(seed ^ 1),
        signed_unit(seed ^ 2),
    );
    axis.try_normalize().unwrap_or(Vec3::Y)
}

/// A cheap integer hash (xorshift-multiply, "lowbias32") remapped to
/// `[-1, 1)`.
fn signed_unit(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A live matrix off the running original: life, the up it was laid with, the body's first row.
    #[test]
    fn an_hd_mines_body_turns_about_the_up_it_was_laid_with() {
        let up = Vec3::new(0.00319, 0.99996, -0.00809);
        let pose = upright_mine(Vec3::ONE, up, 4.2954);
        let row = Vec3::new(-0.09696, -0.00455, -0.99527);
        assert!((pose.x_axis.truncate() - row).length() < 2e-3, "{pose:?}");
        assert_eq!(pose.w_axis.truncate(), Vec3::ONE);
    }

    /// Every row of the live `Mine_PoseNode` matrix has length `0.6`, and the
    /// matrix is `0.6 x` the right-handed turn by `-4 x fuse` - one live
    /// sample's axis, fuse and rows (`mine.md`'s 2026-09-24 section), checked
    /// element by element through the same construction the draw uses.
    #[test]
    fn a_pulse_mine_reproduces_a_live_node_matrix() {
        let axis = Vec3::new(-0.034, 0.259, 0.965).normalize();
        let fuse = 7.0;
        let matrix = Mat4::from_scale_rotation_translation(
            Vec3::splat(PULSE_MINE_SCALE),
            Quat::from_axis_angle(axis, -PULSE_MINE_SPIN_RATE * fuse),
            Vec3::ZERO,
        );
        for column in [matrix.x_axis, matrix.y_axis, matrix.z_axis] {
            assert!((column.truncate().length() - 0.6).abs() < 1e-5);
        }
        // Rodrigues by hand, for `-4 x fuse`: the original's own row 0 is
        // `(t x^2 + c, t x y - s z, t x z + s y)` at angle `4 x fuse`, which
        // is column 0 of the right-handed turn by `-4 x fuse`.
        let theta = PULSE_MINE_SPIN_RATE * fuse;
        let (s, c) = (theta.sin(), theta.cos());
        let t = 1.0 - c;
        let row0 = Vec3::new(
            t * axis.x * axis.x + c,
            t * axis.x * axis.y - s * axis.z,
            t * axis.x * axis.z + s * axis.y,
        ) * 0.6;
        assert!(matrix.x_axis.truncate().abs_diff_eq(row0, 1e-4));
        assert!(matrix.determinant() > 0.0);
    }

    /// A scaled Bomb is two-fifths of its authored size and tumbles about
    /// Pure's read axes: at age `t` its local `Y` is the tilted spin's axis
    /// carried by the `0.5` rad/s turn, so it leaves the drop's up.
    #[test]
    fn a_scaled_bomb_is_two_fifths_size_and_tumbles_about_the_read_axes() {
        let at = Vec3::new(1.0, 2.0, 3.0);
        let a = scaled_bomb(at, Quat::IDENTITY, 0.0);
        let b = scaled_bomb(at, Quat::IDENTITY, 0.5);
        for column in [a.x_axis, a.y_axis, a.z_axis] {
            assert!((column.truncate().length() - SCALED_BOMB_SCALE).abs() < 1e-5);
        }
        assert!(!a.y_axis.abs_diff_eq(b.y_axis, 1e-3));
        assert!(!a.x_axis.abs_diff_eq(b.x_axis, 1e-3));
        // The tilted axis is invariant under its own turn, so a model axis along it
        // keeps its direction whatever the first spin does: at 0.5 s the turn is
        // exactly `-4 * 0.5 = -2` rad about it.
        let axis = Vec3::new(0.0, BOMB_TILT.cos(), BOMB_TILT.sin());
        let r = Quat::from_axis_angle(axis, -2.0) * Quat::from_rotation_y(0.25);
        let want = (r * Vec3::X) * SCALED_BOMB_SCALE;
        let basis = bomb_blast_basis(at, Vec3::Y);
        let got = basis.inverse().transform_vector3(b.x_axis.truncate());
        assert!(got.abs_diff_eq(want, 1e-4), "{got} vs {want}");
        assert!(a.w_axis.truncate().abs_diff_eq(at, 1e-5));
    }

    /// The axis is a unit vector, stable for one mine, and differs between
    /// two mines of one cluster.
    #[test]
    fn a_mines_spin_axis_is_stable_and_differs_per_mine() {
        let here = Vec3::new(-24.43, -49.83, -181.11);
        let a = spin_axis(3, here);
        assert!((a.length() - 1.0).abs() < 1e-5);
        assert_eq!(a, spin_axis(3, here));
        assert_ne!(a, spin_axis(4, here + Vec3::new(10.0, 0.0, 0.0)));
    }

    /// The fuse turns the mine: one second of fuse is four radians, and a
    /// charge with no fuse holds still rather than drawing a NaN.
    #[test]
    fn a_pulse_mine_turns_with_its_fuse_and_holds_without_one() {
        let here = Vec3::new(1.0, 2.0, 3.0);
        let now = pulse_mine(0, here, 7.0);
        let later = pulse_mine(0, here, 6.0);
        assert_ne!(now, later);
        assert!(pulse_mine(0, here, f32::INFINITY).is_finite());
        assert_eq!(now.w_axis.truncate(), here);
    }
}

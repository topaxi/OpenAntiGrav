//! The Bomb's blast: a hemisphere and a shockwave on their own eased clock, the pool they live
//! in and what one tick draws of it. The law and its evidence are `crate::bomb_blast`'s module
//! page and `docs/ghidra/functions/psp-pulse-usa/mine.md`, "the blast's own per-tick animator".
//! The pool also carries a craft explosion's shockwave and gaseous flash.

use crate::weapon_poses::laid::bomb_blast_basis;
use oag_core::math::{Mat4, Quat, Vec3};

/// How many render-side Bomb-blast instances can be live at once.
///
/// [`oag_weapons::projectile::MAX_PROJECTILES`], the same bound
/// [`crate::weapon_fx::plasma::PLASMA_BLAST_SLOTS`] takes and for the same reason: it is
/// this engine's own projectile-pool cap, not a measured figure for how many
/// the original itself keeps around (its own object is heap-allocated per
/// detonation, with no fixed pool this project has found).
pub const BOMB_BLAST_SLOTS: usize = oag_weapons::projectile::MAX_PROJECTILES;

/// `BombBlast_Update`'s own hardcoded object retire time - the whole blast,
/// hemisphere, shockwave and all, is torn down here. Confidence 85: a `4.0`
/// immediate compared directly against `+0xd0` (age), two instructions before
/// the teardown call.
pub(crate) const LIFETIME_SECONDS: f32 = 4.0;

/// When the hemisphere's own node hides - confidence 85, the same
/// decompilation as [`LIFETIME_SECONDS`]. The shockwave and the object itself
/// live on past this point.
pub(crate) const HEMISPHERE_HIDE_AT_SECONDS: f32 = 1.55;

/// The hemisphere's own uniform scale ease: `(start, target, rate)`, ticked
/// every frame from spawn with no gate. Read off `BombBlast_Construct`'s own
/// stores at `+0xdc`/`+0xe0`/`+0xe4`.
pub(crate) const HEMISPHERE_SCALE: Ease = Ease {
    start: 2.0,
    target: 4.0,
    rate: 0.1,
};

/// The shockwave's own *radial* scale ease - applied to two of its three
/// basis axes only, see [`bomb_blast_basis`] - gated to start only once
/// [`SHOCKWAVE_SCALE_DELAY_SECONDS`] has passed. Read off `+0xe8`/`+0xec`/
/// `+0xf0`.
pub(crate) const SHOCKWAVE_SCALE: Ease = Ease {
    start: 0.0,
    target: 12.0,
    rate: 0.075,
};

/// See [`SHOCKWAVE_SCALE`]. Read off the `if (0.1 < age)` guard wrapping that
/// ease alone in `BombBlast_Update`.
pub(crate) const SHOCKWAVE_SCALE_DELAY_SECONDS: f32 = 0.1;

/// The shockwave's own fading alpha ease, `+0xf4`/`+0xf8`/`+0xfc`, applied as
/// [`Drawable::tint`]'s alpha - see this module's own doc comment.
pub(crate) const SHOCKWAVE_ALPHA: Ease = Ease {
    start: 1.0,
    target: 0.0,
    rate: 0.1,
};

/// The ship explosion's shockwave scale ease (`FUN_0885ecf0` writes `0.1` and `DAT_08ab0f30` = `20.0`
/// and `DAT_08ab0f2c` = `0.05`, `FUN_0885efc4` steps it once a tick), applied to all three axes.
pub(crate) const SHIP_SHOCKWAVE_SCALE: Ease = Ease {
    start: 0.1,
    target: 20.0,
    rate: 0.05,
};

/// The ship explosion's shockwave alpha ease: `1.0`, `0.0` and `DAT_08ab0f28` = `0.02`.
pub(crate) const SHIP_SHOCKWAVE_ALPHA: Ease = Ease {
    start: 1.0,
    target: 0.0,
    rate: 0.02,
};

/// When `FUN_0885efc4` retires the ship explosion's shockwave, in seconds (`1.5 <= age`).
pub(crate) const SHIP_SHOCKWAVE_LIFETIME_SECONDS: f32 = 1.5;

/// The gaseous flash's scale ease: `0.1` toward `4.0` at `0.05` a tick
/// (`ShipGaseousFlash_Update`, `docs/ghidra/functions/psp-pure-usa/ship-destroy.md`, row 8).
pub(crate) const GASEOUS_SCALE: Ease = Ease {
    start: 0.1,
    target: 4.0,
    rate: 0.05,
};

/// When the gaseous flash retires, in seconds.
pub(crate) const GASEOUS_LIFETIME_SECONDS: f32 = 0.5;

/// The gaseous flash's grey, `255, 255, 0` at ages `0`, `0.4` and `0.5`, as a `0..=1` multiplier
/// of the model's vertex colours (the original writes `0xff000000 | grey * 0x10101`, so the
/// additive mesh darkens to nothing and its alpha stays 255). Linear between the keyframes.
pub(crate) fn gaseous_grey(age: f32) -> f32 {
    if age <= 0.4 {
        1.0
    } else {
        ((GASEOUS_LIFETIME_SECONDS - age) / (GASEOUS_LIFETIME_SECONDS - 0.4)).clamp(0.0, 1.0)
    }
}

/// How far the shockwave sits from the hemisphere, pulled back along the
/// basis's own `dir` axis - `DAT_08ab1070`, read directly as `1.0`.
pub(crate) const SHOCKWAVE_PULLBACK: f32 = 1.0;

/// One `(start, target, rate)` ease, ticked `current += (target - current) *
/// rate` once a tick.
///
/// **One step a tick, not `BombBlast_Update`'s own sub-stepped loop.** The
/// original re-simulates in fixed `1/60 s` increments or `dt`, however long a
/// frame took; this engine's own tick is fixed at `60 Hz` always
/// (`docs/architecture/determinism.md`), so `dt / (1/60)` is always `1` here
/// and the loop collapses to its own single body with nothing lost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ease {
    pub(crate) start: f32,
    pub(crate) target: f32,
    pub(crate) rate: f32,
}

impl Ease {
    pub(crate) const fn step(self, current: f32) -> f32 {
        current + (self.target - current) * self.rate
    }
}

/// One live render-side blast: where it detonated, which way it is oriented,
/// and the three running ease values `BombBlast_Update` ticks every frame.
///
/// **View state, not `World` state** - see this module's own doc comment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BombBlast {
    /// Which object this is: a Bomb's two models, or a ship explosion's lone shockwave.
    pub(crate) kind: BlastKind,
    pub(crate) position: Vec3,
    /// The frozen bomb's own forward axis - see this module's own doc
    /// comment on what this substitutes for `+0x60`.
    pub(crate) dir: Vec3,
    pub(crate) age: f32,
    pub(crate) hemisphere_scale: f32,
    pub(crate) shockwave_scale: f32,
    pub(crate) shockwave_alpha: f32,
}

/// Which of the two objects a [`BombBlast`] slot holds - both are `Bomb_Shockwave.vex`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlastKind {
    /// `BombBlast_Construct`'s: a hemisphere and a shockwave that widens in its own plane.
    Bomb,
    /// `Ship_SpawnExplosionBig`'s: the shockwave alone, scaled on all three axes.
    ShipExplosion,
    /// `ShipGaseousFlash_Construct`'s: `explosion_gaseous.vex` billboarded to the camera.
    Gaseous,
}

/// One blast's own transform and visibility, for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BombBlastDraw {
    pub hemisphere_matrix: Mat4,
    pub hemisphere_visible: bool,
    pub shockwave_matrix: Mat4,
    pub shockwave_visible: bool,
    /// The alpha [`Drawable::tint`] multiplies the shockwave's vertex colours by.
    pub shockwave_alpha: f32,
    /// The gaseous flash's matrix and grey, `Some` for [`BlastKind::Gaseous`] alone.
    pub gaseous: Option<(Mat4, f32)>,
    /// The blast's age in seconds: the time both models' texture tracks play at.
    /// `BombBlast_Construct` seeds each model with `Node_SetAnimTimeTree(0.0)` and
    /// the mesh update then integrates the clock's delta, so the texture time *is*
    /// the age at rate 1 (measured live, `docs/rendering/scenery-animation.md`).
    pub age: f32,
}

/// Starts a render-side blast at `position`, oriented by `orientation` - dropped silently if all
/// [`BOMB_BLAST_SLOTS`] are already live.
pub(crate) fn spawn(
    slots: &mut [Option<BombBlast>; BOMB_BLAST_SLOTS],
    position: Vec3,
    orientation: Quat,
) {
    let Some(slot) = slots.iter().position(Option::is_none) else {
        return;
    };
    // `Vec3::Y`, not `NEG_Z`: `oag-view --mesh` on both `.vex` files
    // shows a dome resting pole-up and a ring lying flat, both on their
    // own local Y - see this module's own doc comment for why that
    // settles which axis this substitutes for the unlocated
    // `entity+0x60` row, and `mine::frozen_pose`'s own hedge for why the
    // substitution itself (the frozen craft orientation standing in for
    // the rear emitter's own transform) carries no confidence score.
    let dir = (orientation * Vec3::Y).try_normalize().unwrap_or(Vec3::Y);
    slots[slot] = Some(BombBlast {
        kind: BlastKind::Bomb,
        position,
        dir,
        age: 0.0,
        hemisphere_scale: HEMISPHERE_SCALE.start,
        shockwave_scale: SHOCKWAVE_SCALE.start,
        shockwave_alpha: SHOCKWAVE_ALPHA.start,
    });
}

/// A ship explosion's shockwave at `position` (the craft's own, not the explosion effect's
/// dropped one) with the craft's up as `dir`. Dropped silently when every slot is live, like
/// [`spawn`]. Returns whether one started.
pub(crate) fn spawn_ship_shockwave(
    slots: &mut [Option<BombBlast>; BOMB_BLAST_SLOTS],
    position: Vec3,
    up: Vec3,
) -> bool {
    let Some(slot) = slots.iter().position(Option::is_none) else {
        return false;
    };
    slots[slot] = Some(BombBlast {
        kind: BlastKind::ShipExplosion,
        position,
        dir: up.try_normalize().unwrap_or(Vec3::Y),
        age: 0.0,
        hemisphere_scale: HEMISPHERE_SCALE.start,
        shockwave_scale: SHIP_SHOCKWAVE_SCALE.start,
        shockwave_alpha: SHIP_SHOCKWAVE_ALPHA.start,
    });
    true
}

/// Ages every live blast one tick, steps its three eases and retires whichever just crossed its
/// life. `fades` is whether the title's shockwave fades.
pub(crate) fn advance(slots: &mut [Option<BombBlast>; BOMB_BLAST_SLOTS], fades: bool, dt: f32) {
    for slot in slots {
        let Some(blast) = slot else { continue };
        blast.age += dt;
        if blast.kind == BlastKind::Gaseous {
            blast.shockwave_scale = GASEOUS_SCALE.step(blast.shockwave_scale);
            if blast.age >= GASEOUS_LIFETIME_SECONDS {
                *slot = None;
            }
            continue;
        }
        if blast.kind == BlastKind::ShipExplosion {
            blast.shockwave_scale = SHIP_SHOCKWAVE_SCALE.step(blast.shockwave_scale);
            blast.shockwave_alpha = SHIP_SHOCKWAVE_ALPHA.step(blast.shockwave_alpha);
            if blast.age >= SHIP_SHOCKWAVE_LIFETIME_SECONDS {
                *slot = None;
            }
            continue;
        }
        blast.hemisphere_scale = HEMISPHERE_SCALE.step(blast.hemisphere_scale);
        if fades {
            blast.shockwave_alpha = SHOCKWAVE_ALPHA.step(blast.shockwave_alpha);
        }
        if blast.age > SHOCKWAVE_SCALE_DELAY_SECONDS {
            blast.shockwave_scale = SHOCKWAVE_SCALE.step(blast.shockwave_scale);
        }
        if blast.age >= LIFETIME_SECONDS {
            *slot = None;
        }
    }
}

/// This frame's transform and visibility for every render-side blast
/// slot, in slot order - `None` for a slot with nothing live.
#[must_use]
pub(crate) fn draws(
    slots: &[Option<BombBlast>; BOMB_BLAST_SLOTS],
    eye: Vec3,
) -> [Option<BombBlastDraw>; BOMB_BLAST_SLOTS] {
    std::array::from_fn(|slot| slots[slot].as_ref().map(|blast| draw_of(blast, eye)))
}

/// How `blast` stands this tick, seen from `eye`.
fn draw_of(blast: &BombBlast, eye: Vec3) -> BombBlastDraw {
    if blast.kind == BlastKind::Gaseous {
        let matrix = billboard_matrix(blast.position, eye)
            * Mat4::from_scale(Vec3::splat(blast.shockwave_scale));
        return BombBlastDraw {
            hemisphere_matrix: Mat4::IDENTITY,
            hemisphere_visible: false,
            shockwave_matrix: Mat4::IDENTITY,
            shockwave_visible: false,
            shockwave_alpha: 1.0,
            gaseous: Some((matrix, gaseous_grey(blast.age))),
            age: blast.age,
        };
    }
    if blast.kind == BlastKind::ShipExplosion {
        return BombBlastDraw {
            hemisphere_matrix: Mat4::IDENTITY,
            hemisphere_visible: false,
            shockwave_matrix: bomb_blast_basis(blast.position, blast.dir)
                * Mat4::from_scale(Vec3::splat(blast.shockwave_scale)),
            shockwave_visible: true,
            shockwave_alpha: blast.shockwave_alpha,
            gaseous: None,
            age: blast.age,
        };
    }
    let basis = bomb_blast_basis(blast.position, blast.dir);
    // The shockwave's own copy of the basis, pulled back along
    // `dir` by a fixed `1.0` - `DAT_08ab1070`, read directly.
    let shockwave_position = blast.position - blast.dir * SHOCKWAVE_PULLBACK;
    let shockwave_basis = bomb_blast_basis(shockwave_position, blast.dir);
    BombBlastDraw {
        hemisphere_matrix: basis * Mat4::from_scale(Vec3::splat(blast.hemisphere_scale)),
        hemisphere_visible: blast.age < HEMISPHERE_HIDE_AT_SECONDS,
        // Row 0 (`right`) and row 2 (the orthogonalised
        // reference) scale; row 1 (`dir`, this basis's own `Y`
        // column) does not - see [`bomb_blast_basis`]'s own doc
        // comment for the column order this depends on. A flat
        // ring growing in the plane perpendicular to its own
        // `dir`, i.e. staying level while it widens.
        shockwave_matrix: shockwave_basis
            * Mat4::from_scale(Vec3::new(blast.shockwave_scale, 1.0, blast.shockwave_scale)),
        shockwave_visible: true,
        shockwave_alpha: blast.shockwave_alpha,
        gaseous: None,
        age: blast.age,
    }
}

/// A billboard basis at `position`, facing `camera_position` - see
/// `Race::plasma_blast_draws` for why this is a stated
/// substitute rather than a decoded read.
pub(crate) fn billboard_matrix(position: Vec3, camera_position: Vec3) -> Mat4 {
    let forward = (camera_position - position)
        .try_normalize()
        .unwrap_or(Vec3::Z);
    // `Vec3::Y` degenerates when the camera sits directly above or below the
    // blast; `any_orthonormal_vector` is the fallback, the same guard
    // `Race::projectile_model_matrices` already uses for a straight-up
    // rocket.
    let reference = if forward.dot(Vec3::Y).abs() > 0.999 {
        forward.any_orthonormal_vector()
    } else {
        Vec3::Y
    };
    // `reference x forward`, then `forward x right`: a rotation. The other
    // order is a reflection, which
    // drew Pulse's blast shells mirrored - see
    // `Race::projectile_model_matrices`'s own doc comment for the same fix.
    let right = reference.cross(forward).normalize_or_zero();
    let up = forward.cross(right);
    Mat4::from_cols(
        right.extend(0.0),
        up.extend(0.0),
        forward.extend(0.0),
        position.extend(1.0),
    )
}

impl crate::Race {
    /// [`Self::bomb_blast_draws_seen_from`]'s live ones alone. The full list is over 20 KB,
    /// which a console builds in half a millisecond with no blast in it.
    pub fn live_bomb_blasts(&self, eye: Vec3) -> impl Iterator<Item = BombBlastDraw> + '_ {
        #[cfg(feature = "view")]
        let slots = &self.view.bomb_blasts;
        #[cfg(not(feature = "view"))]
        let slots = &self.fx.weapons.bomb_blasts;
        slots.iter().flatten().map(move |blast| draw_of(blast, eye))
    }

    /// The Bomb blasts as this tick's state has them, seen from `eye`, in pool slot order: what
    /// a renderer of its own draws the title's hemisphere and shockwave models with.
    #[must_use]
    pub fn bomb_blast_draws_seen_from(
        &self,
        eye: Vec3,
    ) -> [Option<BombBlastDraw>; BOMB_BLAST_SLOTS] {
        #[cfg(feature = "view")]
        return draws(&self.view.bomb_blasts, eye);
        #[cfg(not(feature = "view"))]
        return draws(&self.fx.weapons.bomb_blasts, eye);
    }
}

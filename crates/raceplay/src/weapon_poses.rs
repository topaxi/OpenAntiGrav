//! Where each weapon model stands: the matrices of the live Rockets, laid Mines and Bombs,
//! Shuriken blades, Plasma bolts and Missile heads. Plain `oag_core::math`, so a renderer of its
//! own draws each model where the desktop does.
//!
//! **The poses are those of the running tick.** With the `view` feature a draw between two ticks
//! blends each from the tick before (`crate::between_ticks`); a port that draws between ticks
//! blends them itself. [`Race`] has one method a kind, one matrix a live model in the pool's slot
//! order, so `matrices[n]` draws with the kind's n-th instance.
//!
//! What a kind's model also takes is the world clock for its own animation (the Mine's and the
//! Bomb's): [`Race::world_clock_seconds`] with the `view` feature. A port takes `world.tick / 60`;
//! the desktop adds the length of its flyby, so the animation's phase can differ, the matrices
//! do not.
//!
//! **Not covered without `view`:** Detonator's own laid objects, whose size follows the music,
//! and the Cannon rounds, whose draw state is the view's. A Missile has a model only where the
//! title authors a head (`oag_title::weapons::WeaponModels::missile_head`); on Pulse it is two
//! particle flares, on [`missile_flare_anchors`].
//!
//! **Nothing here is simulation state.**

use oag_core::math::{Mat4, Vec3};

use crate::{Race, RaceSim};

pub(crate) mod laid;

/// The row lengths of HD's bolt ball matrix, model `X`, `Y`, `Z`: `0.75^2`, `0.75^2` and
/// `0.75^3`, read off the live object on two shots (`plasma.md`, "The bolt's two frames").
pub(crate) const PLASMA_BALL_SCALE: [f32; 3] = [0.5625, 0.5625, 0.421_875];

/// The Missile's own two flare anchors this tick, orbiting its flight line -
/// the primary anchor first, the second in the returned tuple.
///
/// **Recovered, confidence 80.** `Missile_Update` (`0x0885a918`) rebuilds an
/// orthonormal basis every tick a non-degenerate velocity is present -
/// `back = normalize(-velocity)`, `up = normalize(world_up - back *
/// dot(world_up, back))`, `right = cross(up, back)` - then places two
/// points:
///
/// ```text
/// θ        = age * 15.0
/// lateral  = 1.5
/// vertical = min(age * 6.0, 3.0)
/// anchor_a = position + right * lateral * sin(θ) + up * vertical * cos(θ)
/// anchor_b = position + right * lateral * (1 - sin(θ)) + up * vertical * (1 - cos(θ))
/// ```
///
/// **A `sin`/`cos` pair driven by the same angle is a rotation, not a
/// crossfade.** The two anchors orbit the missile's own flight line,
/// growing from a point at launch to a fixed `1.5` x `3.0`-unit ellipse over
/// the first half second, at a constant `15 rad/s` (~2.4 Hz) for the whole
/// flight - `age` is unclamped seconds since launch (`Missile_Update` adds
/// `dt` to it every tick with no `min`), so this runs for the whole
/// `SELF_DETONATE_SECONDS` flight, not just a launch transient. Read from
/// `Missile_Init`'s two `Psys_Spawn_q` calls (one per anchor, both
/// `WO_MISSILE_HEAD`, at entity offsets `+0xf0` and `+0x130`) and
/// `Missile_Update`'s per-tick rewrite of both.
///
/// **Consistent with a description from play** given before any of this was
/// decompiled: "the missile rotates with two trails".
///
/// **What is not settled.** The handedness of `right = cross(up, back)` is
/// cosmetic - it only swaps which of the two visually-interchangeable
/// anchors leads. Whether the basis rebuild is ever skipped mid-flight is
/// not fully chased: the original guards it on the velocity being within
/// about eight degrees of the *previous* tick's up axis
/// (`-0.99 < dot < 0.99`) and keeps flying the stale basis on that one
/// tick, which this engine cannot reproduce without carrying basis state
/// between ticks - a gap that would show as a one-tick pop in an unusual
/// flight, not a wrong steady-state shape.
#[must_use]
pub(crate) fn missile_flare_anchors(position: Vec3, velocity: Vec3, age: f32) -> (Vec3, Vec3) {
    let back = (-velocity).try_normalize().unwrap_or(Vec3::NEG_Z);
    let up_seed = Vec3::Y;
    let up = (up_seed - back * up_seed.dot(back))
        .try_normalize()
        // Ours, for the one case the original's own stale-basis guard
        // covers and this function cannot: flying (anti)parallel to world
        // up. `Vec3::X` stands in for the seed rather than leaving a NaN
        // basis to propagate.
        .unwrap_or_else(|| {
            (Vec3::X - back * Vec3::X.dot(back))
                .try_normalize()
                .unwrap_or(Vec3::X)
        });
    let right = up.cross(back);

    let theta = age * 15.0;
    let (sin_theta, cos_theta) = (theta.sin(), theta.cos());
    let lateral = 1.5;
    let vertical = (age * 6.0).min(3.0);

    let a = position + right * (lateral * sin_theta) + up * (vertical * cos_theta);
    let b = position + right * (lateral * (1.0 - sin_theta)) + up * (vertical * (1.0 - cos_theta));
    (a, b)
}

impl Race {
    /// `current`, the running tick's matrix of the projectile in `slot`, as this draw places it:
    /// blended from the tick before while drawing between ticks, itself without `view`.
    fn drawn_projectile(
        &self,
        slot: usize,
        projectile: &oag_weapons::projectile::Projectile,
        current: Mat4,
    ) -> Mat4 {
        #[cfg(feature = "view")]
        return self.projectile_between(slot, projectile, current);
        #[cfg(not(feature = "view"))]
        {
            let _ = (slot, projectile);
            current
        }
    }

    /// Where each live rocket is and how it is oriented, for the model draw.
    ///
    /// **The basis is recovered, and the quarter-turn is not the model's.**
    /// `Rocket_Update` (`0x0885d2a8`) rebuilds a basis every tick at
    /// `rocket+0x60`: row 0 `n x f`, row 1 the surface normal `n`
    /// re-orthogonalised against `f`, row 2 the normalised velocity `f`, row 3
    /// the position - a rotation, determinant `+1`. That matrix is what it
    /// copies into the model's scene node (`0x08945284`). Only *after* that
    /// does it copy the basis to `rocket+0xa0` and turn the copy `-pi/2`
    /// about its own row 0 (`Math_RotateByAxisAngle`, `0x08a6b6b4`) - and
    /// `+0xa0` is the frame `Rocket_Init` handed `WO_ROCKET_FLARE` by pointer,
    /// so the quarter-turn orients the flare, never the dart. Confidence 85;
    /// see `docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`.
    ///
    /// The original's second basis vector is the surface normal the rocket
    /// rides (`rocket+0x100`), which this engine carries as
    /// `Projectile::surface` - so that is what the side axis is built from,
    /// with world up only as the fallback when the rocket flies along it.
    ///
    /// One entry per live rocket, in slot order, so the caller can zip it
    /// against its drawables.
    ///
    /// # Checking a frame with a rocket in it
    ///
    /// `--race` gives a craft that holds the throttle and never reaches a
    /// pad, so a rocket needs `--give rocket` (`--mode eliminator` for a
    /// Shuriken, with the other grid slots off - a grid-mate takes the blade
    /// on its first tick) or a replayed input script (`--input-script`). Track scenery can read as a volley: compare
    /// against `--mode time_trial`, where no rocket can exist.
    #[must_use]
    pub fn rocket_model_matrices(&self) -> Vec<Mat4> {
        self.projectile_model_matrices(oag_tables::weapons::Weapon::Rocket)
    }

    /// Where each live Cannon round is and how it is turned, for the model draw of a title
    /// whose round is its `WeaponModels::cannon` model for its whole flight.
    #[must_use]
    pub fn cannon_round_model_matrices(&self) -> Vec<Mat4> {
        self.projectile_model_matrices(oag_tables::weapons::Weapon::Cannon)
    }

    /// Where each live mine is and how it is turned, for the model draw: a laid mine carries no
    /// velocity, so [`Self::projectile_model_matrices`] poses it by [`laid`].
    #[must_use]
    pub fn mine_model_matrices(&self) -> Vec<Mat4> {
        #[cfg_attr(not(feature = "view"), allow(unused_mut))]
        let mut matrices = self.projectile_model_matrices(oag_tables::weapons::Weapon::Mine);
        #[cfg(feature = "view")]
        matrices.extend(self.detonator_mine_matrices());
        matrices
    }

    /// Where each live bomb is, for the model draw - the Mine's, one size up.
    ///
    /// Same reading as [`Self::mine_model_matrices`], carried over on the same
    /// terms [`oag_weapons::projectile::mine::frozen_pose`] already applies
    /// [`oag_weapons::projectile::mine::at_rest`] to both weapons: the Bomb's
    /// own spawn helper is unread, so nothing confirms the same matrix-copy
    /// happens there, and nothing rules it out either.
    #[must_use]
    pub fn bomb_model_matrices(&self) -> Vec<Mat4> {
        #[cfg_attr(not(feature = "view"), allow(unused_mut))]
        let mut matrices = self.projectile_model_matrices(oag_tables::weapons::Weapon::Bomb);
        #[cfg(feature = "view")]
        matrices.extend(self.detonator_bomb_matrices());
        matrices
    }

    /// Where each live Shuriken blade is: `Shuriken_Update`'s (`0x08877bdc`)
    /// basis - `n x f`, `n`, `f`, position - handed to the model node
    /// unrotated, with `n` the exact surface normal and `f` the velocity
    /// flattened against it (the Rocket's does the reverse). The update
    /// writes no spin of its own.
    #[must_use]
    pub fn shuriken_model_matrices(&self) -> Vec<Mat4> {
        self.projectile_model_matrices(oag_tables::weapons::Weapon::Shuriken)
    }

    /// Where each live Missile's two heads are, for the model draw: two per
    /// missile, `Missile.cpp`'s constructor builds the model twice
    /// (`docs/ghidra/functions/ps3-hdfury-eu/weapons.md`, "2026-11-07").
    ///
    /// **Chosen, not measured.** Each sits on one of the two orbiting
    /// anchors `WO_MISSILE_HEAD` already rides ([`missile_flare_anchors`]),
    /// on the velocity-built basis every HD body takes; the original's own
    /// per-tick placement of the two nodes (`0x0011e640`, an AltiVec body) is
    /// unread.
    #[must_use]
    pub fn missile_head_model_matrices(&self) -> Vec<Mat4> {
        let kind = oag_tables::weapons::Weapon::Missile;
        self.core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .enumerate()
            .filter(|(_, projectile)| projectile.kind == Some(kind))
            .flat_map(|(slot, projectile)| {
                let age = oag_weapons::projectile::MAX_FLIGHT_SECONDS - projectile.lifetime;
                let (a, b) = missile_flare_anchors(projectile.position, projectile.velocity, age);
                let body = self.drawn_projectile(
                    slot,
                    projectile,
                    self.core.sim.projectile_matrix(kind, slot, projectile),
                );
                [a, b].map(|anchor| {
                    let mut head = body;
                    head.w_axis += (anchor - projectile.position).extend(0.0);
                    head
                })
            })
            .collect()
    }

    /// Where each live Plasma bolt's own head is, for the model draw.
    ///
    /// **HD only** - `oag_gameplay`'s `Projectile` carries no charge/flight
    /// distinction the mesh needs to be hidden during, so this draws
    /// whenever a Plasma is live, charging or flying, the same set
    /// [`crate::RaceView::advance_projectile_flares`] rides the glow on. Velocity-
    /// oriented like the Rocket's and the Cannon round's: `Plasma_PostUpdate`
    /// (`0x00121418`) does place the bolt with a full basis, not a bare
    /// translation, but that function's own second axis (a carried surface
    /// normal, at confidence roughly 55 - not renamed, per `CLAUDE.md`'s
    /// below-70 rule) is not resolved enough to port. **Chosen, not
    /// measured**: this reuses the Rocket's velocity-alone basis rather than
    /// inventing the second vector, and a charging bolt (`velocity ==
    /// Vec3::ZERO`) falls into [`Self::projectile_model_matrices`]'s own
    /// `orientation` branch, which for a projectile that has never flown is
    /// simply the identity - an upright bolt on the craft's nose, not a
    /// measured wind-up pose. See
    /// `docs/ghidra/functions/ps3-hdfury-eu/plasma.md`.
    #[must_use]
    pub fn plasma_ball_model_matrices(&self) -> Vec<Mat4> {
        self.projectile_model_matrices(oag_tables::weapons::Weapon::Plasma)
    }

    /// Where each live projectile of one `kind` is and how it is oriented, for
    /// the model draw - shared by [`Self::rocket_model_matrices`],
    /// [`Self::mine_model_matrices`], [`Self::bomb_model_matrices`] and
    /// [`Self::cannon_model_matrices`].
    ///
    /// **Filters on `kind` specifically.** Filtering on `kind.is_some()` - any live
    /// projectile at all - would draw a live Missile, Plasma, Shuriken, Mine or Bomb
    /// as a **Rocket** mesh whenever one was airborne alongside a
    /// loaded [`ROCKET_MODEL_ENTRY`], because [`Race::rocket_model_matrices`]'s
    /// one caller zips its result against the Rocket's own drawables with no
    /// kind check on either side. See
    /// `a_rocket_and_a_missile_in_flight_do_not_share_a_model_slot`.
    ///
    /// **Neither branch applies a [`MODEL_YAW`]-style correction.** `MODEL_YAW`
    /// exists because `Ship.vex`'s own hull is authored with its nose along a
    /// different axis than [`oag_physics::Body::forward`] uses, found by
    /// measuring which end of the mesh is wider - a **per-model** fact, not a
    /// property of `.vex` as a format. The velocity-built branch above has a
    /// direct check: `the_rocket_model_is_longest_along_the_axis_it_is_flown_down`
    /// measures `Pulse_Rocket.vex` against its own flight direction and needs
    /// no such correction. **The `orientation` branch's model was viewed the
    /// same way `MODEL_YAW` itself was measured** (`oag-view --mesh`,
    /// `Pulse_Mine.vex`) and turns out to be a caltrop - three spikes at
    /// roughly 120° about one axis, not a directional hull - so a yaw error
    /// about that axis has no "wrong way round" to fall into the way a ship's
    /// nose/tail does. Left open is only whether that axis itself agrees with
    /// [`Body::orientation`]'s convention, a coarser question a single static
    /// mesh view cannot settle; `Pulse_Bomb.vex` was not separately viewed.
    ///
    /// **Both branches are rotations (determinant `+1`).**
    /// A reflection (`side = forward x reference`) would draw every Rocket,
    /// Cannon round and HD Plasma head mirrored and block its material's own
    /// back-face cull (`load::weapon_models::cull_as_authored`). It builds
    /// `side = reference x forward`, `up = forward x side`, which is the
    /// original's own `Rocket_Update` basis, measured live, with
    /// `Projectile::surface` as its `n`. The `orientation` branch (the laid
    /// Mine and Bomb) is a rotation too; on Pulse it is the
    /// executable's own measured pose - see `laid`.
    #[must_use]
    pub(crate) fn projectile_model_matrices(&self, kind: oag_tables::weapons::Weapon) -> Vec<Mat4> {
        self.core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .enumerate()
            .filter(|(_, projectile)| projectile.kind == Some(kind))
            .map(|(slot, projectile)| {
                self.drawn_projectile(
                    slot,
                    projectile,
                    self.core.sim.projectile_matrix(kind, slot, projectile),
                )
            })
            .collect()
    }
}

impl RaceSim {
    /// One live projectile's model matrix as the running tick leaves it, never
    /// blended: [`Race::projectile_model_matrices`]'s per-slot body, shared with
    /// the pose history in `between_ticks`.
    pub(crate) fn projectile_matrix(
        &self,
        kind: oag_tables::weapons::Weapon,
        slot: usize,
        projectile: &oag_weapons::projectile::Projectile,
    ) -> Mat4 {
        let forward = projectile.velocity.normalize_or_zero();
        if forward == Vec3::ZERO {
            // Every weapon that reaches this branch lays rather than
            // flies (`oag_weapons::projectile::mine::at_rest`). On
            // Pulse the pose is the executable's own, measured - see
            // `laid`.
            return laid::matrix(slot, projectile, self.laid_poses);
        }
        // `surface` is the normal the projectile rides - the
        // original's own `n` (`rocket+0x100`), seeded to world up at
        // spawn. It, then world up, then any perpendicular, so a
        // projectile flying along one of them still gets a basis.
        if kind == oag_tables::weapons::Weapon::Plasma {
            // HD's bolt ball, the one title that draws one: the live object's visual
            // matrix (`plasma+0x150`) has model `X` down the carried up, `Y` across and
            // `Z` along the firing direction, 0.5625, 0.5625 and 0.4219 long, charging
            // and flying alike (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The
            // bolt's two frames").
            let up = projectile.surface.try_normalize().unwrap_or(Vec3::Y);
            let flat = forward - up * forward.dot(up);
            if let Some(front) = flat.try_normalize() {
                return Mat4::from_cols(
                    (-up * PLASMA_BALL_SCALE[0]).extend(0.0),
                    (up.cross(front) * PLASMA_BALL_SCALE[1]).extend(0.0),
                    (front * PLASMA_BALL_SCALE[2]).extend(0.0),
                    projectile.position.extend(1.0),
                );
            }
        }
        if kind == oag_tables::weapons::Weapon::Shuriken {
            // `Shuriken_Update` (`0x08877bdc`) keeps the carried
            // normal exact as row 1 and flattens the velocity
            // against it (`vdot`/`vscl`/`vsub`, `0x08877f6c`), so a
            // blade lies in its surface even when it flies off it.
            let up = projectile.surface.try_normalize().unwrap_or(Vec3::Y);
            let flat = forward - up * forward.dot(up);
            if let Some(front) = flat.try_normalize() {
                let side = up.cross(front);
                return Mat4::from_cols(
                    side.extend(0.0),
                    up.extend(0.0),
                    front.extend(0.0),
                    projectile.position.extend(1.0),
                );
            }
        }
        let reference = [projectile.surface, Vec3::Y]
            .into_iter()
            .find(|axis| forward.dot(*axis).abs() < 0.999)
            .unwrap_or_else(|| forward.any_orthonormal_vector());
        // `reference x forward`, then `forward x side`: a rotation
        // (determinant `+1`), mapping the model's own `+X` onto
        // `up x forward` - `Rocket_Update`'s own row 0 (`n x f`,
        // `vcrsp.t` at `0x0885d988`). The other order is a
        // reflection, and draws these mirrored.
        let side = reference.cross(forward).normalize_or_zero();
        let up = forward.cross(side);
        Mat4::from_cols(
            side.extend(0.0),
            up.extend(0.0),
            forward.extend(0.0),
            projectile.position.extend(1.0),
        )
    }
}

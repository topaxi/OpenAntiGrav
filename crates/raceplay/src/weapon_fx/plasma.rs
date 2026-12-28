//! The Plasma's own detonation, for every view of a race: the halo and two hemispheres
//! `PlasmaBlast_Construct` loads, aged, eased, tinted and placed here
//! (`docs/ghidra/functions/psp-pulse-usa/plasma.md#the-blast-objects-own-per-tick-animation-plasmablast_update`).
//! The meshes are each renderer's own (`crate::blast_models`, the ports).
//!
//! **View state only**: no determinism hash sees a blast's age.
//!
//! **Pulse** plays each model's authored node and texture tracks at the blast's age
//! and eases each model's scale the way HD does, with its own targets and constants and a grey
//! tint ramp per model. **Wipeout HD** eases a per-model scale too and hides all three at 1.3 s.

use oag_core::math::{Mat4, Quat, Vec3};

use super::bomb::billboard_matrix;
use crate::{Race, RaceSim, SimRace};
use oag_tables::weapons::Weapon;

/// How many render-side Plasma-blast instances can be live at once.
///
/// Matches [`oag_weapons::projectile::MAX_PROJECTILES`], the Plasma bolt
/// pool's own cap - which bounds how many bolts could detonate on the same
/// tick - not a measured figure for how many blasts the original itself
/// keeps around at once (its own object is heap-allocated per detonation, in
/// `Plasma_SpawnDetonation`, with no fixed pool this project has found).
pub(crate) const PLASMA_BLAST_SLOTS: usize = oag_weapons::projectile::MAX_PROJECTILES;

/// `PlasmaBlast_Update`'s hardcoded retire time, per title: `1.5` s on Pulse
/// (confidence 88, a `lui a0,0x3fc0` immediate two instructions before the age
/// comparison; plasma.md, "The bolt's own detonation lasts a hardcoded 1.5
/// seconds"), `2.0` s on Pure. Both are
/// [`oag_title::weapons::PlasmaBlastLaw::life`].
///
/// Pulse's per-model scale ease is `cur += (target - cur) * rate` once per
/// tick from `cur = 0`, in [`crate::PlasmaBlastModels`]'s ordinal order: the halo,
/// then `hemisphere2`, then `hemisphere1`.
///
/// **The rates are `PlasmaBlast_Update`'s three small constants** (`DAT_08ab0f6c`
/// `0.1`, `DAT_08ab0f70` and `DAT_08ab0f74` `0.07`), not anim-time rates: the GE dumps show the node
/// animations and UV tracks play at the blast's age itself (rate 1), and the
/// rates are this ease. **Pulse's targets are fitted, not read from the
/// executable** (`320`, `135.3`, `112.75`): the first ease step puts the model matrix's first-row norm at
/// `target * rate` (9.47, 7.9 and 32.0 at the first drawn tick), and the
/// ticks after follow `target * (1 - (1 - rate)^n)` (26.5 at n = 3, 47.8 at
/// n = 6 on `hemisphere2`; increments of `0.93` of the one before). See
/// plasma.md, "the blast scale is an ease". Confidence 70: the early ticks fit
/// to the dump's precision; the late scale (`hemisphere2` 130.5 at age 1.05
/// against 133.9 here) sits below the ease on the boots whose frames stalled.
/// Pure's are read (`15`, `8`, `7.8`), stored divided by [`PULSE_MODEL_UNIT`].
///
/// What the eased scale multiplies: the GE draws these three models with
/// positions normalised to about a quarter of a unit, where our decoder
/// returns the `.vex`'s own extent (`hemisphere2` 8.65, the halo 10.0,
/// `hemisphere1` 7.6), so the world size is `ease * 0.025 * extent`.
/// Measured on the dumps' world bounding boxes: `hemisphere2` 40.2 predicted
/// against 40.2 at age 0.38, the halo 130.4 against 129.4, `hemisphere1` 29.4
/// against 31.3 (a rotated box reads wide). **Fitted, not read**, confidence
/// 75; one constant for the three models because the three fits agree within
/// 6 %.
pub(crate) const PULSE_MODEL_UNIT: f32 = 0.025;

/// The tint a model carries at `age`, the grey `AMBIENTCOLOR` the GE stream
/// shows (`0x5C`), in [`crate::PlasmaBlastModels`]'s ordinal order.
///
/// Three linear ramps, each a three-key table `255, 255, 0` at `0, hold, end`
/// (`law.tint`), floored at 0: Pulse's halo `min(1, 1.25 (1 - age))`,
/// `hemisphere2` `min(1, (1.5 - age) / 1.2)` and `hemisphere1` `1 - age`, read
/// to the byte in 16 dumps (confidence 85 for the curves, 80 that they are the
/// ramps `PlasmaBlast_Construct` builds); Pure's tables are read from its
/// constructor (`psp-pure-usa/plasma.md`).
#[must_use]
pub(crate) fn plasma_tints(law: &oag_title::weapons::PlasmaBlastLaw, age: f32) -> [f32; 3] {
    law.tint.map(|(hold, end)| {
        if age <= hold {
            1.0
        } else {
            (1.0 - (age - hold) / (end - hold)).clamp(0.0, 1.0)
        }
    })
}

/// Wipeout HD/Fury's own object lifetime for a Plasma detonation -
/// `WeaponExplosions_Update`'s own `age >= 3.5f` reap. **Not the same
/// constant as `PlasmaBlastLaw::life`**; the two titles' objects
/// are unrelated code, read off unrelated executables, and only happen to
/// share a name in this engine's own type. See plasma.md.
pub(crate) const HD_BLAST_LIFETIME_SECONDS: f32 = 3.5;

/// When `WeaponExplosions_Collapse` fires and hides all three models -
/// confidence 85 in plasma.md, independently re-derived by
/// decompiling `0x00127770` itself. See this module's own doc comment for
/// why the ring's own ease keeps running past this point with nothing to
/// show for it.
pub(crate) const HD_BLAST_HIDE_AT_SECONDS: f32 = 1.3;

/// The three models' own `(target, rate)` ease pair, in
/// [`crate::PlasmaBlastModels`]'s own ordinal order - ring, sphere, halo - read off
/// `WeaponExplosions_Construct`/`_Draw`. Confidence 88 for the rates and
/// lifetimes (corroborated byte-for-byte against `ps4-omega-eu`'s own static
/// initialiser); the *targets* are HD's own and not Omega's - see plasma.md's
/// closing hedge on why the PS4's `rcsmodel` re-exports are suspected to
/// carry a different base scale, unverified.
///
/// **A uniform scale on metres-sized models, and the picture is meant to be
/// that big.** The ring and halo are discs of radius 8.8 and 9.0, the sphere
/// a ball of radius 4.1, so at 60 Hz the sphere is a 29-metre bubble within
/// a quarter of a second and the ring a disc of several hundred metres by
/// 1.3 s. The scale alone did not fix the picture; the
/// trio also culls as its materials say (each shell is authored twice,
/// once each way) and the discs take HD's own right-handed basis. See
/// plasma.md and `load::weapon_models::cull_as_authored`.
pub(crate) const HD_BLAST_TARGETS: [f32; 3] = [100.0, 7.1, 7.0];
/// See [`HD_BLAST_TARGETS`].
pub(crate) const HD_BLAST_RATES: [f32; 3] = [0.01, 0.3, 0.2];

/// One live render-side blast: where it detonated, and how long ago.
///
/// **View state, not `World` state** - see this module's own doc comment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlasmaBlast {
    pub(crate) position: Vec3,
    pub(crate) age: f32,
    /// The track's frame at the detonation, `(heading, up, right)`: what
    /// Pulse's two hemispheres keep for their whole life (world-fixed, not
    /// facing the camera) - see [`pulse_frame`]. Unused on HD.
    pub(crate) frame: [Vec3; 3],
    /// Each model's own scale ease, `cur` in
    /// `PlasmaBlastLaw::ease_targets`/`ease_rates` (or, on HD,
    /// [`HD_BLAST_TARGETS`]/[`HD_BLAST_RATES`]'s) own ordinal order.
    ///
    /// **Starts at `0.0`, read on HD.** `WeaponExplosions_Reset` seeds each
    /// `cur` from `0x00994070 + 4n`, which sits in `.bss` with no static
    /// writer - the only other reference to it is a read. Confidence 80: a
    /// runtime write through a computed pointer is not ruled out. See
    /// plasma.md. Pulse's first drawn tick is one ease
    /// step in, matching the first dump (`target * rate`).
    pub(crate) ease: [f32; 3],
}

/// One blast's own transforms, tints and animation clock, for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlasmaBlastDraw {
    /// Each model's own placement with its ease scale folded in, in
    /// [`crate::PlasmaBlastModels`]'s ordinal order (halo, `hemisphere2`,
    /// `hemisphere1`). On HD all three share one basis; on Pulse the halo
    /// takes the camera's orientation and the hemispheres the bolt's frame.
    /// A model that is hidden carries a zero scale.
    pub matrices: [Mat4; 3],
    /// The grey ambient each model draws with, `1.0` on HD (which has no such
    /// ramp read) - see [`plasma_tints`].
    pub tints: [f32; 3],
    /// The blast's age in seconds. On HD every model's animation time
    /// (`WeaponExplosions_Draw` -> `AnimNode_UpdateTransformTree` ->
    /// `MeshImporter_SetTime`) and what each material's `UV_offset` is bound
    /// to; on Pulse the `Node_SetAnimTimeTree` argument of all three models
    /// (`PlasmaBlast_Update` passes the age, not `age * rate`: the node spins
    /// and UV scrolls measured in the dumps are the authored tracks at rate
    /// 1). See plasma.md.
    pub clock: f32,
    /// Which title's mechanism drew it: HD binds the clock to its materials
    /// (`Drawable::write_clocked`), Pulse scrubs node and texture tracks.
    pub hd: bool,
}

/// The live blasts of a race and the title's law for them.
#[derive(Debug, Clone)]
pub(crate) struct PlasmaBlasts {
    /// Whether a detonation plays Wipeout HD's own three-model ease rather than Pulse's.
    pub(crate) hd: bool,
    /// The title's Pulse-mechanism law, `None` for a title with no such blast.
    pub(crate) law: Option<oag_title::weapons::PlasmaBlastLaw>,
    pub(crate) slots: [Option<PlasmaBlast>; PLASMA_BLAST_SLOTS],
    /// Whether `slots` holds any: a race seldom has one, and the pool is large.
    pub(crate) blasting: bool,
}

impl Default for PlasmaBlasts {
    /// No title's mechanism, so no detonation starts a blast.
    fn default() -> Self {
        Self {
            hd: false,
            law: None,
            slots: [None; PLASMA_BLAST_SLOTS],
            blasting: false,
        }
    }
}

impl PlasmaBlasts {
    /// Whether a Plasma bolt ends in `WO_PLASMA_LIGHTNING_EXPAND` rather than Pulse's flash: on HD
    /// and Omega, whose three shells stand in it, and in 2048's own events, which raise the effect
    /// alone (`docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md`, "The Plasma's
    /// detonation").
    pub(crate) fn ends_in_lightning(&self) -> bool {
        self.hd || self.law.is_none()
    }

    /// The second detonation a Pulse Plasma craft hit spawns, at the struck
    /// craft's body position, or `None` when the hit has no second one.
    ///
    /// `Plasma_SweepCraftHit` (`0x0886afb8`) calls `Plasma_SpawnDetonation`
    /// (`0x0886ac88`) at the craft, and `Plasmas_Update`'s teardown
    /// (`0x0886b490`) calls it again at the bolt: two independent blasts in the
    /// same tick (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, confidence
    /// 88). The caller plays the bolt's own blast as for any ending and this
    /// one on top. A wall hit and a timeout have no craft, so exactly one.
    /// **Pulse only:** HD and Omega set a destroy flag on a craft hit and run
    /// their one explosion from the shared destroy path, so
    /// [`Self::ends_in_lightning`] gets none. Pure, unmeasured, inherits Pulse's.
    pub(crate) fn craft_hit_point(
        &self,
        core: &SimRace,
        kind: Weapon,
        struck: Option<usize>,
    ) -> Option<Vec3> {
        let slot = struck?;
        if kind != Weapon::Plasma || self.ends_in_lightning() {
            return None;
        }
        // A craft gone inactive since the hit has no pose to read.
        let ship = core.sim.world.ships.get(slot).filter(|ship| ship.active)?;
        Some(ship.physics.body.position)
    }

    /// Starts a blast at `position`, in the first free slot - dropped silently if all
    /// [`PLASMA_BLAST_SLOTS`] are already live: a running effect is not evicted. The
    /// hemispheres' frame is read off the track here, see [`RaceSim::track_frame_at`].
    ///
    /// Called for every Plasma detonation - a wall hit and a 10 s timeout alike, since
    /// `Plasmas_Update`'s own teardown pass does not branch on which ended the bolt.
    pub(crate) fn spawn(&mut self, core: &SimRace, position: Vec3) {
        // A title with neither mechanism has no blast to play.
        if !self.hd && self.law.is_none() {
            return;
        }
        let frame = core.sim.track_frame_at(position);
        if let Some(slot) = self.slots.iter().position(Option::is_none) {
            self.slots[slot] = Some(PlasmaBlast {
                position,
                age: 0.0,
                frame,
                ease: [0.0; 3],
            });
            self.blasting = true;
        }
    }

    /// Ages every live blast one tick, steps its three scale eases and retires whichever just
    /// crossed its title's own lifetime - `PlasmaBlastLaw::life` on Pulse and Pure,
    /// [`HD_BLAST_LIFETIME_SECONDS`] on HD. Returns where HD's blasts collapsed this tick
    /// (they crossed [`HD_BLAST_HIDE_AT_SECONDS`], `WeaponExplosions_Collapse`'s own trigger).
    pub(crate) fn advance(&mut self, dt: f32) -> Vec<Vec3> {
        let mut collapsed_at = Vec::new();
        if !self.blasting {
            return collapsed_at;
        }
        let hd = self.hd;
        let law = self.law;
        let (targets, rates) = match law {
            Some(law) if !hd => (law.ease_targets, law.ease_rates),
            _ => (HD_BLAST_TARGETS, HD_BLAST_RATES),
        };
        self.blasting = false;
        for slot in &mut self.slots {
            let Some(blast) = slot else { continue };
            let was_visible = blast.age < HD_BLAST_HIDE_AT_SECONDS;
            blast.age += dt;
            for (ease, (target, rate)) in blast.ease.iter_mut().zip(targets.into_iter().zip(rates))
            {
                *ease += (target - *ease) * rate;
            }
            let lifetime = if hd {
                if was_visible && blast.age >= HD_BLAST_HIDE_AT_SECONDS {
                    collapsed_at.push(blast.position);
                }
                HD_BLAST_LIFETIME_SECONDS
            } else {
                law.map_or(0.0, |law| law.life)
            };
            if blast.age >= lifetime {
                *slot = None;
            } else {
                self.blasting = true;
            }
        }
        collapsed_at
    }

    /// This frame's placement, tint and clock for every render-side blast
    /// slot, in slot order - `None` for a slot with nothing live, which the
    /// caller uses to decide what to write and what to draw. `camera` is the
    /// camera's world transform (the inverse of its view matrix).
    ///
    /// **Pulse: the halo follows the camera's orientation, the hemispheres
    /// do not follow the camera at all.** `hemisphere1`'s world basis is
    /// exactly constant over 16 dumps while the view turns, `hemisphere2`
    /// spins about a world axis at the node track's own rate, and the halo's
    /// axis moves only as the camera's own direction does (5 degrees in 0.37
    /// s while the eye travels through the shell): see [`pulse_frame`] and
    /// [`pulse_halo_frame`]. That a one-sided `hemisphere1` is world-fixed is
    /// what lets the craft's own travel carry the eye through its wall, which
    /// is the white-out's cut at age 0.25 (plasma.md; confidence
    /// 80). **Which pose the hemispheres' frame is derived from is chosen**,
    /// see [`pulse_frame`].
    ///
    /// **On HD the basis is read, and is two different ones.**
    /// `WeaponExplosions_Start` gives the ring and the halo a per-viewport
    /// camera-facing basis with `Z` pointing away from the viewer - which
    /// [`facing_away`] reproduces - and the sphere the track-fitted basis
    /// `FUN_000a97f0` returns, unread past its call. The sphere takes the
    /// same camera-facing basis here as a stated substitute for that fit:
    /// it is round, so only where its texture's seam falls differs.
    /// **Chosen, not measured.** Each model is then scaled uniformly by its
    /// own `cur` - read, confidence 90, see plasma.md.
    #[must_use]
    pub(crate) fn draws(&self, camera: Mat4) -> [Option<PlasmaBlastDraw>; PLASMA_BLAST_SLOTS] {
        std::array::from_fn(|slot| {
            self.slots[slot]
                .as_ref()
                .map(|blast| self.draw_of(blast, camera))
        })
    }

    /// The live blasts of [`Self::draws`], in slot order.
    fn live(&self, camera: Mat4) -> impl Iterator<Item = PlasmaBlastDraw> + '_ {
        let slots = if self.blasting { &self.slots[..] } else { &[] };
        slots
            .iter()
            .flatten()
            .map(move |blast| self.draw_of(blast, camera))
    }

    /// How `blast` stands this tick, seen by `camera`.
    fn draw_of(&self, blast: &PlasmaBlast, camera: Mat4) -> PlasmaBlastDraw {
        if self.hd {
            let matrix = facing_away(billboard_matrix(blast.position, camera.w_axis.truncate()));
            let visible = blast.age < HD_BLAST_HIDE_AT_SECONDS;
            PlasmaBlastDraw {
                matrices: blast.ease.map(|ease| {
                    matrix * Mat4::from_scale(Vec3::splat(if visible { ease } else { 0.0 }))
                }),
                tints: [1.0; 3],
                clock: blast.age,
                hd: true,
            }
        } else {
            // [`PlasmaBlasts::spawn`] makes no blast without a law.
            let law = self
                .law
                .expect("a Pulse-mechanism blast has its title's law");
            let drop = blast.frame[1] * -law.hemisphere_drop;
            let hemispheres = pulse_frame(blast.position + drop, blast.frame);
            let halo = pulse_halo_frame(blast.position, camera);
            let halo_scale = if law.halo_hide_at.is_none_or(|hide| blast.age < hide) {
                blast.ease[0]
            } else {
                0.0
            };
            let unit = |ease: f32| Mat4::from_scale(Vec3::splat(ease * PULSE_MODEL_UNIT));
            PlasmaBlastDraw {
                matrices: [
                    halo * unit(halo_scale),
                    hemispheres * unit(blast.ease[1]),
                    hemispheres * unit(blast.ease[2]),
                ],
                tints: plasma_tints(&law, blast.age),
                clock: blast.age,
                hd: false,
            }
        }
    }
}

impl RaceSim {
    /// `(heading, up, right)` of the circuit at the sample nearest `position`:
    /// the tangent, the sample's own up (the negated down axis, made square to
    /// the heading) and `heading x up`. The axes the original's first
    /// hemisphere keeps are those of the track at the detonation (the dumps'
    /// `(0.995, 0.095, 0)`, `(-0.093, 0.968, 0.234)`, `(0.022, -0.232,
    /// 0.972)` against Talon's Junction there); **that this is the
    /// track-fit `PlasmaBlast_Construct` builds is inferred, not read**. A
    /// circuit with no spline gets the world axes.
    pub(crate) fn track_frame_at(&self, position: Vec3) -> [Vec3; 3] {
        let Some((_, sample, _)) = self.spline.nearest(position) else {
            return [Vec3::NEG_Z, Vec3::Y, Vec3::X];
        };
        let up = (-Vec3::from_array(sample.down))
            .try_normalize()
            .unwrap_or(Vec3::Y);
        let tangent = Vec3::from_array(sample.tangent);
        let heading = (tangent - up * tangent.dot(up))
            .try_normalize()
            .unwrap_or_else(|| up.any_orthonormal_vector());
        [heading, up, heading.cross(up)]
    }
}

/// The frame Pulse's two hemispheres are placed in, world-fixed from the
/// detonation: local `x` along the track's heading, `y` its up and `z` its
/// right, translated to `position` ([`RaceSim::track_frame_at`] has what this
/// frame is read off and what is inferred).
fn pulse_frame(position: Vec3, [heading, up, right]: [Vec3; 3]) -> Mat4 {
    Mat4::from_cols(
        heading.extend(0.0),
        up.extend(0.0),
        right.extend(0.0),
        position.extend(1.0),
    )
}

/// The halo's frame: the camera's own orientation and nothing of its
/// position - local `z` along the way the camera looks, `y` its up, `x` its
/// left (the dumps' rows `(0.043, -0.012, -0.999)`, `(0.050, 0.999, -0.010)`,
/// `(0.998, -0.049, 0.044)` while the camera heads along `+x`). Confidence
/// 70: one capture heading, and the orientation-only reading is the one
/// `PlasmaBlast_Update`'s read of the camera's `+0x48/+0x58/+0x68` (three
/// `z` components, negated and normalised) fits (plasma.md).
pub(crate) fn pulse_halo_frame(position: Vec3, camera: Mat4) -> Mat4 {
    let look = camera.transform_vector3(Vec3::NEG_Z).normalize_or_zero();
    let up = camera.transform_vector3(Vec3::Y).normalize_or_zero();
    Mat4::from_cols(
        up.cross(look).extend(0.0),
        up.extend(0.0),
        look.extend(0.0),
        position.extend(1.0),
    )
}

/// `billboard_matrix`'s basis rebuilt the way Wipeout HD builds its own for
/// the two discs: `Z` pointing **away** from the camera, the billboard's up
/// kept, and `X = Y x Z` - a rotation, as `billboard_matrix` itself now is
/// too. The handedness matters once back
/// faces are culled: a reflection reverses every triangle's winding on
/// screen, so the cull would hide exactly the faces the original draws.
///
/// The cross product is the original's too: `Start` rebuilds the first row
/// from the other two (`0x001281b4`..`0x001281cc`, a `vperm`/`vmaddfp`/
/// `vnmsubfp` cross).
///
/// `WeaponExplosions_Start` (`0x00127cd0`) writes each viewport's basis with
/// its third row the **negated** vector it read out of that viewport's camera
/// matrix (`vsubfp` from zero at `0x001280e8`), and the halo is authored as a
/// single-sided disc whose normals all point down `-Z` under a material that
/// culls back faces - so the only orientation in which the original can show
/// it at all is `-Z` towards the viewer. Confidence 80: which camera column
/// the vector is was not traced element by element, and the disc's own
/// authoring is what settles the sign. See plasma.md.
pub(crate) fn facing_away(matrix: Mat4) -> Mat4 {
    let up = matrix.y_axis.truncate();
    let away = -matrix.z_axis.truncate();
    Mat4::from_cols(
        up.cross(away).extend(0.0),
        matrix.y_axis,
        away.extend(0.0),
        matrix.w_axis,
    )
}

impl Race {
    /// This frame's placement, tint and clock of every live Plasma blast, for the camera at
    /// `camera` (its world transform). What the desktop and a port draw the three models from.
    #[must_use]
    pub fn plasma_blast_draws(
        &self,
        camera: Mat4,
    ) -> [Option<PlasmaBlastDraw>; PLASMA_BLAST_SLOTS] {
        #[cfg(feature = "view")]
        return self.view.plasma.draws(camera);
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.plasma.draws(camera);
    }

    /// [`Self::plasma_blast_draws`]'s live ones alone ([`Self::live_bomb_blasts`] says why).
    pub fn live_plasma_blasts(&self, camera: Mat4) -> impl Iterator<Item = PlasmaBlastDraw> + '_ {
        #[cfg(feature = "view")]
        return self.view.plasma.live(camera);
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.plasma.live(camera);
    }

    /// A Pulse Plasma craft hit detonates twice in the same tick: the bolt's own blast, and
    /// this one at the struck craft.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn explode_at_struck_craft(
        &mut self,
        kind: Weapon,
        struck: Option<usize>,
        orientation: Quat,
    ) {
        if let Some(at) = self.plasma_craft_hit_point(kind, struck) {
            self.explode(kind, at, struck, orientation);
        }
    }

    /// Where a bolt's craft hit throws its second blast, for the view or the port that plays it.
    pub(crate) fn plasma_craft_hit_point(
        &self,
        kind: Weapon,
        struck: Option<usize>,
    ) -> Option<Vec3> {
        #[cfg(feature = "view")]
        return self.view.plasma.craft_hit_point(&self.core, kind, struck);
        #[cfg(not(feature = "view"))]
        return self
            .fx
            .weapons
            .plasma
            .craft_hit_point(&self.core, kind, struck);
    }
}

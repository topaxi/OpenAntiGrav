//! What the Rocket, the Mine and the Bomb share on the GPU side: one
//! [`Drawable`] list per kind, built the same way and written the same way
//! every frame.
//!
//! Split out under the 1,000-line rule the moment a second and third weapon
//! needed the Rocket's own pattern (`scripts/check-file-size.py`); `scene.rs`
//! was at 985 of 1,000 and `frame.rs` at 978, with no room to triple the
//! Rocket's inline blocks in place. A move plus a genuine narrowing: before
//! [`Race::rocket_model_matrices`] filtered `kind.is_some()` rather than
//! `kind == Some(Weapon::Rocket)`, so every live projectile of *every* kind
//! drew as a Rocket mesh whenever one was airborne alongside a loaded
//! [`ROCKET_MODEL_ENTRY`] - see that function's doc comment.

use super::super::*;
use super::motion::Snapshot;
use oag_weapons::projectile::repulser::POOL_SIZE;

/// One kind's own drawables, one per pool slot - the Rocket's, the Mine's or
/// the Bomb's, built identically.
///
/// Empty when `model` is `None` or decoded to no geometry, same terms
/// [`super::Scene::new`] used for the Rocket alone before this existed.
///
/// A mine's hull is opaque - a painted shell, not a glow - which is why this
/// takes the same transparent blend and protected glow mask the Rocket's
/// drawables do; nothing here is Rocket-specific.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    model: Option<Model>,
    format: wgpu::TextureFormat,
    store: oag_display::scene_store::SceneStore,
    anisotropy: Anisotropy,
    sample_count: u32,
    scene_depth: mesh_render::Depth,
    zone_art: &mesh_render::zone::StageArt,
    shadow_maps: mesh_render::ShadowMaps<'_>,
    slots: usize,
) -> Result<Vec<Drawable>> {
    let mut drawables: Vec<Drawable> = Vec::new();
    if let Some(model) = model.filter(|model| !model.indices.is_empty()) {
        let first = Drawable::new(
            device,
            queue,
            model,
            mesh_render::BuildOptions {
                store,
                anisotropy,
                sample_count,
                depth: scene_depth,
                zone: zone_art,
                shadow_maps,
                velocity: mesh_render::Velocity::Write,
                bindless: true,
                ..mesh_render::BuildOptions::new(format)
            },
        )?;
        // Every slot but the first is another name for the first's GPU resources - see
        // `Drawable::instances` for what it shares.
        let rest = first.instances(device, slots - 1);
        drawables.push(first);
        drawables.extend(rest);
    }
    Ok(drawables)
}

/// Builds every weapon's own drawable pool in one call - the Rocket's, the
/// Mine's, the Bomb's, the Cannon round's, the Plasma blast's three and the
/// Bomb blast's two - each with [`build`], on `Scene::new`'s own terms.
///
/// One function rather than one `let` per kind in `scene.rs`, for the same
/// line-budget reason [`super::super::load::weapon_models::load_bodies`]
/// exists on the loading side.
/// [`build_all`]'s own return: one drawable pool per kind, the Plasma's own
/// (the bolt's head included) grouped as [`blast_models::PlasmaBlastDrawables`]
/// already are, and the Bomb's own two grouped as
/// [`bomb_blast::BombBlastDrawables`].
type WeaponBodies = (
    Vec<Drawable>,
    Vec<Drawable>,
    Vec<Drawable>,
    Vec<Drawable>,
    blast_models::PlasmaBlastDrawables,
    bomb_blast::BombBlastDrawables,
);

/// [`Scene::write_weapon_models`]'s own return: one matrix list per kind, in
/// the same order [`WeaponBodies`] builds its drawable pools.
type WeaponMatrices = (Vec<Mat4>, Vec<Mat4>, Vec<Mat4>, Vec<Mat4>, Vec<Mat4>);

#[allow(clippy::too_many_arguments)]
pub(super) fn build_all(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rocket_model: Option<Model>,
    mine_model: Option<Model>,
    bomb_model: Option<Model>,
    cannon_model: Option<Model>,
    plasma_blast_models: blast_models::PlasmaBlastModels,
    bomb_blast_models: bomb_blast::BombBlastModels,
    format: wgpu::TextureFormat,
    store: oag_display::scene_store::SceneStore,
    anisotropy: Anisotropy,
    sample_count: u32,
    scene_depth: mesh_render::Depth,
    zone_art: &mesh_render::zone::StageArt,
    shadow_maps: mesh_render::ShadowMaps<'_>,
) -> Result<WeaponBodies> {
    let sized = |model, slots| {
        build(
            device,
            queue,
            model,
            format,
            store,
            anisotropy,
            sample_count,
            scene_depth,
            zone_art,
            shadow_maps,
            slots,
        )
    };
    let one = |model| sized(model, oag_weapons::projectile::MAX_PROJECTILES);
    Ok((
        one(rocket_model)?,
        // A Detonator field lays more mines than a race can have in the air.
        sized(mine_model, crate::detonator_models::MINE_POOL)?,
        one(bomb_model)?,
        one(cannon_model)?,
        blast_models::PlasmaBlastDrawables::build(plasma_blast_models, one)?,
        bomb_blast::BombBlastDrawables::build(bomb_blast_models, one, sized)?,
    ))
}

impl super::Scene {
    /// Each of the four projectile pools' length, and whether every slot in it
    /// draws from the first slot's own vertex and index buffers.
    #[cfg(test)]
    pub(crate) fn weapon_pool_sharing(&self) -> [(usize, bool); 4] {
        [&self.rockets, &self.mines, &self.bombs, &self.cannon_rounds].map(|pool| {
            let shared = pool.iter().all(|slot| {
                pool.first()
                    .is_some_and(|first| first.shares_geometry_with(slot))
            });
            (pool.len(), shared)
        })
    }

    /// Writes this tick's matrices onto the Rocket's, the Plasma bolt's, the
    /// Mine's, the Bomb's and the Cannon round's drawables, and hands back
    /// every matrix list so the caller can bound its own draw loops the same
    /// way it already does for the ships - a drawable past the live count
    /// keeps last frame's uniforms and must not be drawn.
    ///
    /// One matrix per live projectile of that kind. `zip` bounds the write the
    /// same way for all three: nothing in the air writes nothing, and a
    /// drawable whose uniform buffer went unwritten this frame is exactly the
    /// one the caller must not draw.
    ///
    /// A projectile that just spawned has no previous pose; this frame's is
    /// zero object velocity, so it takes camera blur alone for one frame
    /// rather than a smear from another slot. Indexed previous matrices do
    /// drift for one frame when a mid-list projectile despawns - bounded by
    /// the pass's own reach cap and accepted, same as the Rocket's own
    /// [ADR-0030](../../../../../docs/architecture/adr/0030-a-bounded-drift-in-motion-vectors-is-accepted.md).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn write_weapon_models(
        &self,
        race: &Race,
        prev: &Snapshot,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        prev_vp: Mat4,
        seconds: f32,
        weapon_scene: &mesh_render::Scene,
    ) -> WeaponMatrices {
        let rocket_matrices = race.rocket_model_matrices();
        let plasma_ball_matrices = race.plasma_ball_model_matrices();
        let mine_matrices = race.mine_model_matrices();
        let bomb_matrices = race.bomb_model_matrices();
        let cannon_matrices = race.cannon_model_matrices(&self.weapon_quads.draw);
        write_one_kind(
            &self.rockets,
            weapon_scene,
            &rocket_matrices,
            &prev.rockets,
            queue,
            view_projection,
            prev_vp,
            None,
        );
        write_one_kind(
            &self.plasma_blast.ball,
            weapon_scene,
            &plasma_ball_matrices,
            &prev.plasma_balls,
            queue,
            view_projection,
            prev_vp,
            None,
        );
        write_one_kind(
            &self.plasma_blast.shuriken,
            weapon_scene,
            &race.shuriken_model_matrices(),
            &prev.shurikens,
            queue,
            view_projection,
            prev_vp,
            // `Shuriken_Init` pins the node's anim time to 0 and nothing
            // advances it: the blade does not spin.
            None,
        );
        write_one_kind(
            &self.plasma_blast.missile_head,
            weapon_scene,
            &race.missile_head_model_matrices(),
            &prev.missile_heads,
            queue,
            view_projection,
            prev_vp,
            None,
        );
        write_one_kind(
            &self.mines,
            weapon_scene,
            &mine_matrices,
            &prev.mines,
            queue,
            view_projection,
            prev_vp,
            Some(seconds),
        );
        write_one_kind(
            &self.bombs,
            weapon_scene,
            &bomb_matrices,
            &prev.bombs,
            queue,
            view_projection,
            prev_vp,
            Some(seconds),
        );
        write_one_kind(
            &self.cannon_rounds,
            weapon_scene,
            &cannon_matrices,
            &prev.cannon_rounds,
            queue,
            view_projection,
            prev_vp,
            None,
        );
        self.write_detonator_looks(race, queue, seconds, bomb_matrices.len());
        self.write_ammo_gauge(race, queue);
        self.write_hull_charge(race, queue, seconds);
        self.write_detonator_parts(
            (race, &race.mine_spike_matrices(), &bomb_matrices),
            prev,
            queue,
            (view_projection, prev_vp),
            seconds,
            weapon_scene,
        );
        (
            rocket_matrices,
            plasma_ball_matrices,
            mine_matrices,
            bomb_matrices,
            cannon_matrices,
        )
    }
}

impl super::Scene {
    /// Writes Detonator's own object parts: each laid mine's and bomb's other parts take the
    /// matrix the part in the Mine's and the Bomb's own pool took, and every pad carries its
    /// model at the pad's own transform ([`crate::detonator_models`]).
    fn write_detonator_parts(
        &self,
        (race, mines, bombs): (&Race, &[Mat4], &[Mat4]),
        prev: &Snapshot,
        queue: &Uploads<'_>,
        (view_projection, prev_vp): (Mat4, Mat4),
        seconds: f32,
        weapon_scene: &mesh_render::Scene,
    ) {
        let parts = &self.bomb_blast.detonator;
        let (rounds, flashes) = (
            race.detonator_round_matrices(),
            race.detonator_flash_matrices(&self.weapon_quads.draw),
        );
        // A round or a flash has no pose to blur against: drawn without a previous one.
        let none: Vec<Mat4> = Vec::new();
        let rings = race.mine_visualiser_matrices(race.view.camera_position(&race.core));
        for (pool, matrices, previous) in [
            (&parts.mine_spikes, mines, &prev.mine_spikes),
            (&parts.mine_visualiser, &rings[..], &none),
            (&parts.bomb_equalisers, bombs, &prev.bombs),
            (&parts.bomb_glow_edges, bombs, &prev.bombs),
            (&parts.cannon_bolt, &rounds[..], &none),
            (&parts.muzzle_flash, &flashes[..], &none),
            (&parts.pad, &parts.pads[..], &parts.pads),
        ] {
            write_one_kind(
                pool,
                weapon_scene,
                matrices,
                previous,
                queue,
                view_projection,
                prev_vp,
                Some(seconds),
            );
        }
    }

    /// Draws what [`Self::write_detonator_parts`] wrote: the parts of `mines` laid mines and
    /// `bombs` laid bombs, and every pad.
    pub(super) fn draw_detonator_parts<'a>(
        &'a self,
        race: &Race,
        (mines, bombs): (usize, usize),
        list: &mut super::record::DrawList<'a>,
    ) {
        let parts = &self.bomb_blast.detonator;
        for drawable in parts.mine_spikes.iter().take(mines) {
            list.mesh(drawable);
        }
        let rings = race
            .mine_visualiser_matrices(race.view.camera_position(&race.core))
            .len();
        for drawable in parts.mine_visualiser.iter().take(rings) {
            list.mesh(drawable);
        }
        for pool in [&parts.bomb_equalisers, &parts.bomb_glow_edges] {
            for drawable in pool.iter().take(bombs) {
                list.mesh(drawable);
            }
        }
        let rounds = race.detonator_round_matrices().len();
        for drawable in parts.cannon_bolt.iter().take(rounds) {
            list.mesh(drawable);
        }
        let flashes = race.detonator_flash_matrices(&self.weapon_quads.draw).len();
        for drawable in parts.muzzle_flash.iter().take(flashes) {
            list.mesh(drawable);
        }
        for drawable in &parts.pad {
            list.mesh(drawable);
        }
    }

    /// Draws the `live` Shuriken blades [`Self::write_weapon_models`] wrote.
    pub(super) fn draw_shurikens<'a>(
        &'a self,
        live: usize,
        list: &mut super::record::DrawList<'a>,
    ) {
        for drawable in self.plasma_blast.shuriken.iter().take(live) {
            list.mesh(drawable);
        }
    }

    /// Draws the `live` Missile heads [`Self::write_weapon_models`] wrote.
    pub(super) fn draw_missile_heads<'a>(
        &'a self,
        live: usize,
        list: &mut super::record::DrawList<'a>,
    ) {
        for drawable in self.plasma_blast.missile_head.iter().take(live) {
            list.mesh(drawable);
        }
    }

    /// Writes this tick's transform and anim-time scrub onto every live
    /// Plasma blast's three drawables, and hands back which slots are live
    /// so the caller knows which to draw.
    ///
    /// **Sparse, unlike [`Self::write_weapon_models`]'s four pools.** A
    /// projectile pool swap-removes to keep its live entries packed from
    /// slot 0, so those four are bounded by a simple live *count*; a blast
    /// frees its own slot the moment its title's `PlasmaBlastLaw::life`
    /// runs out, independent of every other slot, so this hands back which
    /// slots are live rather than how many.
    ///
    /// **Each drawable takes its own matrix and tint**, see
    /// [`blast_models::PlasmaBlastDraw`]; the clock is the blast's age for
    /// all three.
    ///
    /// **No previous-frame matrix is tracked for this pool**, so a blast
    /// draws with no motion blur of its own: `prev_mvp` is passed as this
    /// frame's own `view_projection * matrix`, which zeroes the shader's
    /// velocity term rather than smearing from a frame this pool never
    /// recorded. **Chosen, not measured** - a short-lived effect the camera
    /// is rarely tracking directly, against the cost of a second matrix
    /// array only this pool would need.
    pub(super) fn write_plasma_blasts(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        weapon_scene: &mesh_render::Scene,
    ) -> [bool; blast_models::PLASMA_BLAST_SLOTS] {
        let draws = race.plasma_blast_draws(race.view.view(&race.core).inverse());
        let mut active = [false; blast_models::PLASMA_BLAST_SLOTS];
        for (slot, draw) in draws.iter().enumerate() {
            let Some(draw) = draw else { continue };
            active[slot] = true;
            for (index, drawables) in [
                &self.plasma_blast.halo,
                &self.plasma_blast.hemisphere2,
                &self.plasma_blast.hemisphere1,
            ]
            .into_iter()
            .enumerate()
            {
                let Some(drawable) = drawables.get(slot) else {
                    continue;
                };
                let matrix = draw.matrices[index];
                let mvp = view_projection * matrix;
                write_fog(drawable, queue, weapon_scene);
                if draw.hd {
                    drawable.write_clocked(queue, view_projection, matrix, mvp, draw.clock);
                } else {
                    drawable.write(queue, view_projection, matrix, mvp);
                    drawable.write_node_anims(queue, draw.clock);
                    // `Node_SetAnimTimeTree` hands the one scrubbed time to
                    // the `Anim Transform` and `Mesh` nodes of the tree alike
                    // (anim-transform.md), so the texture offsets ride the
                    // same clock. `hemisphere1` has no node animation at
                    // all: this is the only thing it writes.
                    drawable.write_anims(queue, draw.clock);
                    // The model's grey ambient, which multiplies its texture
                    // in the original (lighting on, no light lit). Rewrites
                    // the vertex colours from the authored ones every frame,
                    // so a slot's next blast starts at full again.
                    let tint = draw.tints[index];
                    drawable.tint(queue, [tint, tint, tint, 1.0], &mut Vec::new());
                }
            }
        }
        active
    }

    /// Writes this tick's matrix and grey tint onto every live Disruptor
    /// halo's drawable and hands back which slots are live.
    pub(super) fn write_disruptor_halos(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        weapon_scene: &mesh_render::Scene,
    ) -> [bool; blast_models::PLASMA_BLAST_SLOTS] {
        let mut active = [false; blast_models::PLASMA_BLAST_SLOTS];
        for (slot, draw) in race
            .disruptor_halo_draws(race.view.view(&race.core).inverse())
            .into_iter()
            .enumerate()
        {
            let (Some((matrix, tint, age)), Some(drawable)) =
                (draw, self.plasma_blast.disruptor_halo.get(slot))
            else {
                continue;
            };
            active[slot] = true;
            write_fog(drawable, queue, weapon_scene);
            drawable.write(queue, view_projection, matrix, view_projection * matrix);
            drawable.write_node_anims(queue, age);
            drawable.write_anims(queue, age);
            drawable.tint(queue, [tint, tint, tint, 1.0], &mut Vec::new());
        }
        active
    }

    /// Writes this tick's matrix and grey tint onto every disrupted craft's on-craft effect and
    /// hands back which ship slots are live.
    pub(super) fn write_disruptor_craft_fx(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        seconds: f32,
        weapon_scene: &mesh_render::Scene,
    ) -> [bool; oag_gameplay::MAX_SHIPS] {
        let mut active = [false; oag_gameplay::MAX_SHIPS];
        for (slot, draw) in race.disruptor_craft_draws().into_iter().enumerate() {
            let (Some((matrix, tint)), Some(drawable)) =
                (draw, self.plasma_blast.disruptor_craft.get(slot))
            else {
                continue;
            };
            active[slot] = true;
            write_fog(drawable, queue, weapon_scene);
            drawable.write(queue, view_projection, matrix, view_projection * matrix);
            drawable.write_node_anims(queue, seconds);
            drawable.write_anims(queue, seconds);
            drawable.tint(queue, [tint, tint, tint, 1.0], &mut Vec::new());
        }
        active
    }

    /// Draws the on-craft effects [`Self::write_disruptor_craft_fx`] wrote.
    pub(super) fn draw_disruptor_craft_fx<'a>(
        &'a self,
        active: &[bool; oag_gameplay::MAX_SHIPS],
        list: &mut super::record::DrawList<'a>,
    ) {
        for (slot, _) in active.iter().enumerate().filter(|(_, live)| **live) {
            if let Some(drawable) = self.plasma_blast.disruptor_craft.get(slot) {
                list.mesh(drawable);
            }
        }
    }

    /// Draws the live Disruptor halos [`Self::write_disruptor_halos`] wrote.
    pub(super) fn draw_disruptor_halos<'a>(
        &'a self,
        active: &[bool; blast_models::PLASMA_BLAST_SLOTS],
        list: &mut super::record::DrawList<'a>,
    ) {
        for (slot, _) in active.iter().enumerate().filter(|(_, live)| **live) {
            if let Some(drawable) = self.plasma_blast.disruptor_halo.get(slot) {
                list.mesh(drawable);
            }
        }
    }

    /// Draws every live blast's three models - `active` is
    /// [`Self::write_plasma_blasts`]'s own return, sparse rather than a
    /// leading count the way the four kinds above are bounded.
    pub(super) fn draw_plasma_blasts<'a>(
        &'a self,
        active: &[bool; blast_models::PLASMA_BLAST_SLOTS],
        list: &mut super::record::DrawList<'a>,
    ) {
        let pools = [
            &self.plasma_blast.halo,
            &self.plasma_blast.hemisphere2,
            &self.plasma_blast.hemisphere1,
        ];
        for (slot, _) in active.iter().enumerate().filter(|(_, live)| **live) {
            for pool in pools {
                if let Some(drawable) = pool.get(slot) {
                    list.mesh(drawable);
                }
            }
        }
    }
}

impl super::Scene {
    /// Writes this tick's transform onto every live Bomb blast's two
    /// drawables, and hands back which slots are live *and visible*, per
    /// model - the same sparse shape [`Self::write_plasma_blasts`] takes,
    /// two arrays rather than one because the hemisphere and the shockwave
    /// hide on two different schedules (`bomb_blast::HEMISPHERE_HIDE_AT_SECONDS`
    /// against the whole object's own retire).
    ///
    /// **No per-tick node scrub, unlike the Plasma's.** `BombBlast_Update`
    /// scales the basis directly rather than scrubbing a baked node animation
    /// (see `bomb_blast`'s own module doc comment), so [`Drawable::write`]
    /// carries the geometry. The *texture* tracks play on the blast's own age
    /// (`Drawable::write_anims`): `BombBlast_Construct` and `Repulser_Init`
    /// seed each model with `Node_SetAnimTimeTree(0.0)` and `Mesh`'s per-frame
    /// update then adds the clock's delta, so the texture time is the object's
    /// age at rate 1 (measured live on PPSSPP, `scenery-animation.md`).
    ///
    /// The magstrip effect's pair rides here too, on the container's terms
    /// (`bomb_blast::BombBlastModels::mag_floor`). It does scrub: MagEffect2
    /// authors an `Anim Transform`, played on the one animation clock
    /// `seconds`.
    pub(super) fn write_bomb_blasts(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        seconds: f32,
        weapon_scene: &mesh_render::Scene,
    ) -> BlastsActive {
        let draws = race.bomb_blast_draws();
        let mut hemisphere_active = [false; bomb_blast::BOMB_BLAST_SLOTS];
        let mut shockwave_active = [false; bomb_blast::BOMB_BLAST_SLOTS];
        let mut gaseous_active = [false; bomb_blast::BOMB_BLAST_SLOTS];
        for (slot, draw) in draws.iter().enumerate() {
            let Some(draw) = draw else { continue };
            if let (Some((matrix, grey)), Some(drawable)) =
                (draw.gaseous, self.bomb_blast.gaseous.get(slot))
            {
                drawable.write(queue, view_projection, matrix, view_projection * matrix);
                drawable.write_anims(queue, draw.age);
                drawable.tint(queue, [grey, grey, grey, 1.0], &mut Vec::new());
                gaseous_active[slot] = true;
            }
            if let (true, Some(drawable)) = (
                draw.hemisphere_visible,
                self.bomb_blast.hemisphere.get(slot),
            ) {
                let mvp = view_projection * draw.hemisphere_matrix;
                drawable.write(queue, view_projection, draw.hemisphere_matrix, mvp);
                drawable.write_anims(queue, draw.age);
                hemisphere_active[slot] = true;
            }
            if let (true, Some(drawable)) =
                (draw.shockwave_visible, self.bomb_blast.shockwave.get(slot))
            {
                let mvp = view_projection * draw.shockwave_matrix;
                drawable.write(queue, view_projection, draw.shockwave_matrix, mvp);
                drawable.write_anims(queue, draw.age);
                // The ambient light's alpha the blast's update eases (`bomb_blast`'s doc): the
                // vertex colours times white with that alpha. Per live shockwave, so a scratch of
                // its own rather than the scene's.
                drawable.tint(
                    queue,
                    [1.0, 1.0, 1.0, draw.shockwave_alpha],
                    &mut Vec::new(),
                );
                shockwave_active[slot] = true;
            }
        }
        let mut repulser_active = [false; POOL_SIZE];
        for (slot, draw) in race.repulser_field_draws().iter().enumerate() {
            let (Some((matrix, alpha, age)), Some(drawable)) =
                (draw, self.bomb_blast.repulser_field.get(slot))
            else {
                continue;
            };
            drawable.write(queue, view_projection, *matrix, view_projection * *matrix);
            drawable.write_anims(queue, *age);
            // `Image_SetVertexColours(model, alpha << 24 | 0xffffff)`, the
            // shockwave's own mechanism above.
            drawable.tint(queue, [1.0, 1.0, 1.0, *alpha], &mut Vec::new());
            repulser_active[slot] = true;
        }
        let hd = self.write_hd_bomb_blasts(race, queue, view_projection, weapon_scene);
        let halos = self.write_hd_bomb_halos(race, queue, view_projection, weapon_scene);
        let missiles = self.write_hd_missile_blasts(race, queue, view_projection, weapon_scene);
        BlastsActive {
            hd,
            halos,
            missiles,
            hemisphere: hemisphere_active,
            shockwave: shockwave_active,
            gaseous: gaseous_active,
            repulser_field: repulser_active,
            mag_floor: self.write_mag_floor_fx(race, queue, view_projection, seconds),
        }
    }

    /// Draws every live Bomb blast's two models - the two arrays are
    /// [`Self::write_bomb_blasts`]'s own return.
    pub(super) fn draw_bomb_blasts<'a>(
        &'a self,
        active: &BlastsActive,
        list: &mut super::record::DrawList<'a>,
    ) {
        self.draw_hd_bomb_blasts(&active.hd, list);
        for drawable in self.bomb_blast.hd.halo.iter().take(active.halos) {
            list.mesh(drawable);
        }
        for (drawable, _) in self
            .bomb_blast
            .hd
            .missile
            .iter()
            .zip(&active.missiles)
            .filter(|(_, live)| **live)
        {
            list.mesh(drawable);
        }
        for (slot, _) in active.mag_floor.iter().enumerate().filter(|(_, l)| **l) {
            for pool in &self.bomb_blast.mag_floor {
                if let Some(drawable) = pool.get(slot) {
                    list.mesh(drawable);
                }
            }
        }
        for (slot, _) in active
            .repulser_field
            .iter()
            .enumerate()
            .filter(|(_, live)| **live)
        {
            if let Some(drawable) = self.bomb_blast.repulser_field.get(slot) {
                list.mesh(drawable);
            }
        }
        for (slot, _) in active
            .hemisphere
            .iter()
            .enumerate()
            .filter(|(_, live)| **live)
        {
            if let Some(drawable) = self.bomb_blast.hemisphere.get(slot) {
                list.mesh(drawable);
            }
        }
        for (slot, _) in active.gaseous.iter().enumerate().filter(|(_, live)| **live) {
            if let Some(drawable) = self.bomb_blast.gaseous.get(slot) {
                list.mesh(drawable);
            }
        }
        for (slot, _) in active
            .shockwave
            .iter()
            .enumerate()
            .filter(|(_, live)| **live)
        {
            if let Some(drawable) = self.bomb_blast.shockwave.get(slot) {
                list.mesh(drawable);
            }
        }
    }
}

/// [`super::Scene::write_bomb_blasts`]'s return: which slots of each eased
/// view-side model are live and visible this frame.
pub(super) struct BlastsActive {
    /// What each live HD blast shows - see `bomb_blast::hd`.
    hd: [Option<bomb_blast::hd::Pieces>; bomb_blast::hd::SLOTS],
    /// How many laid-bomb halos were written, from the pool's first slot.
    halos: usize,
    /// Which of `missile_blast::SLOTS` wrote an HD Missile explosion.
    missiles: [bool; crate::missile_blast::SLOTS],
    hemisphere: [bool; bomb_blast::BOMB_BLAST_SLOTS],
    shockwave: [bool; bomb_blast::BOMB_BLAST_SLOTS],
    /// Per pool slot - see `BombBlastModels::gaseous`.
    gaseous: [bool; bomb_blast::BOMB_BLAST_SLOTS],
    /// Per Repulser pool slot - see `repulser_field`.
    repulser_field: [bool; POOL_SIZE],
    /// Per ship slot - see `mag_floor_fx`.
    mag_floor: [bool; oag_weapons::MAX_SHIPS],
}

impl super::Scene {
    /// Writes every live HD Bomb blast's models and hands back what each shows,
    /// which [`Self::draw_hd_bomb_blasts`] draws from.
    ///
    /// **Each model's clock is its materials' `AlphaAnim`, `V_Anim` and
    /// `Shockwave_scalar`; the fireballs' `ColourAnim` is the blast's own
    /// float** - `Drawable::write_blast`. The circuit's scene block goes on
    /// every drawable written, since all three programs fog. No previous-frame
    /// matrix is tracked, so a blast draws with no motion blur of its own,
    /// like the Plasma's (**chosen, not measured**).
    fn write_hd_bomb_blasts(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        weapon_scene: &mesh_render::Scene,
    ) -> [Option<bomb_blast::hd::Pieces>; bomb_blast::hd::SLOTS] {
        let pools = &self.bomb_blast.hd;
        let draws = race.hd_bomb_blast_draws();
        let write = |drawable: Option<&Drawable>, piece: Option<bomb_blast::hd::Piece>| {
            let (Some(drawable), Some(piece)) = (drawable, piece) else {
                return;
            };
            let mvp = view_projection * piece.matrix;
            write_fog(drawable, queue, weapon_scene);
            drawable.write_blast(
                queue,
                view_projection,
                piece.matrix,
                mvp,
                piece.clock,
                piece.colour,
            );
        };
        for (slot, pieces) in draws.iter().enumerate() {
            let Some(pieces) = pieces else { continue };
            write(pools.fireball.get(slot), pieces.fireball);
            write(pools.core.get(slot), pieces.core);
            write(pools.bloom.get(slot), pieces.bloom);
            let first = slot * (bomb_blast::hd::RIPPLES + 1);
            write(pools.rings.get(first), pieces.ring);
            for (k, ripple) in pieces.ripples.into_iter().enumerate() {
                write(pools.rings.get(first + 1 + k), ripple);
            }
        }
        draws
    }

    /// Writes a halo onto each laid Bomb (HD only) and returns how many.
    ///
    /// The matrix is the bomb's translation scaled by
    /// `bomb_blast::hd::halo_scale`. The halo carries no clock of its own: its
    /// program declares no animated parameter, and the `Speed` it reads is a
    /// constant folded into the mesh's texture coordinates at load.
    fn write_hd_bomb_halos(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        weapon_scene: &mesh_render::Scene,
    ) -> usize {
        let matrices = race.hd_bomb_halo_matrices();
        let mut written = 0;
        for (drawable, matrix) in self.bomb_blast.hd.halo.iter().zip(&matrices) {
            write_fog(drawable, queue, weapon_scene);
            drawable.write_blast(
                queue,
                view_projection,
                *matrix,
                view_projection * *matrix,
                0.0,
                0.0,
            );
            written += 1;
        }
        written
    }

    /// Writes each live HD Missile explosion: its placement, and the one clock
    /// its keyed nodes (`sphere` and `bloom` scale 1 to 18 over a second) and
    /// its three materials' `UV_offset`/`Shockwave_scalar` all run on, the
    /// blast's age.
    fn write_hd_missile_blasts(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        weapon_scene: &mesh_render::Scene,
    ) -> [bool; crate::missile_blast::SLOTS] {
        let mut live = [false; crate::missile_blast::SLOTS];
        for (slot, draw) in race.hd_missile_blast_draws().iter().enumerate() {
            let (Some((matrix, age)), Some(drawable)) =
                (draw, self.bomb_blast.hd.missile.get(slot))
            else {
                continue;
            };
            write_fog(drawable, queue, weapon_scene);
            drawable.write_blast(
                queue,
                view_projection,
                *matrix,
                view_projection * *matrix,
                *age,
                0.0,
            );
            drawable.write_node_anims(queue, *age);
            live[slot] = true;
        }
        live
    }

    /// Draws what [`Self::write_hd_bomb_blasts`] wrote: the cut-out fireball
    /// and its core first, then the additive disc and rings.
    fn draw_hd_bomb_blasts<'a>(
        &'a self,
        shown: &[Option<bomb_blast::hd::Pieces>; bomb_blast::hd::SLOTS],
        list: &mut super::record::DrawList<'a>,
    ) {
        let pools = &self.bomb_blast.hd;
        let mut draw = |drawable: Option<&'a Drawable>, shown: bool| {
            if let (Some(drawable), true) = (drawable, shown) {
                list.mesh(drawable);
            }
        };
        for (slot, pieces) in shown.iter().enumerate() {
            let Some(pieces) = pieces else { continue };
            draw(pools.fireball.get(slot), pieces.fireball.is_some());
            draw(pools.core.get(slot), pieces.core.is_some());
            draw(pools.bloom.get(slot), pieces.bloom.is_some());
            let first = slot * (bomb_blast::hd::RIPPLES + 1);
            draw(pools.rings.get(first), pieces.ring.is_some());
            for (k, ripple) in pieces.ripples.iter().enumerate() {
                draw(pools.rings.get(first + 1 + k), ripple.is_some());
            }
        }
    }
}

impl super::Scene {
    /// Writes each shown magstrip effect's two models and hands back which
    /// ship slots drew - see `mag_floor_fx` for the two matrices. No tint:
    /// the original stamps both with opaque white.
    ///
    /// Both play their authored animation on `seconds`: MagEffect2's `Anim
    /// Transform` (the halo's spin) through [`Drawable::write_node_anims`] and
    /// both meshes' texture-offset tracks (the lightning scrolls `v` about
    /// 1.2 per second) through [`Drawable::write_anims`]. Both are
    /// needed or the streaks hold one texture phase.
    fn write_mag_floor_fx(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        seconds: f32,
    ) -> [bool; oag_weapons::MAX_SHIPS] {
        let mut active = [false; oag_weapons::MAX_SHIPS];
        for (slot, draw) in race.mag_floor_fx_draws().iter().enumerate() {
            let Some(matrices) = draw else { continue };
            for (pool, matrix) in self.bomb_blast.mag_floor.iter().zip(matrices) {
                if let Some(drawable) = pool.get(slot) {
                    drawable.write(queue, view_projection, *matrix, view_projection * *matrix);
                    drawable.write_node_anims(queue, seconds);
                    drawable.write_anims(queue, seconds);
                    active[slot] = true;
                }
            }
        }
        active
    }
}

/// One kind's own write loop - the shared body of
/// [`super::Scene::write_weapon_models`]'s five calls.
///
/// `anim_seconds` is the one animation clock (`g_ingame->0x40`, see
/// `anim-transform.md`) for a model whose own `Anim Transform` nodes play, or
/// `None` to leave the identity table `mesh_render::build` initialised. The
/// Mine and the Bomb pass it: the Bomb's `orbit` ring tumbles about its own `X`
/// and its `bomb` body about `Y`, driven by the same clock. Their texture-offset tracks ride it
/// (`Drawable::write_anims`).
#[allow(clippy::too_many_arguments)]
fn write_one_kind(
    drawables: &[Drawable],
    weapon_scene: &mesh_render::Scene,
    matrices: &[Mat4],
    previous: &[Mat4],
    queue: &Uploads<'_>,
    view_projection: Mat4,
    prev_vp: Mat4,
    anim_seconds: Option<f32>,
) {
    for (index, (drawable, matrix)) in drawables.iter().zip(matrices).enumerate() {
        let previous = previous.get(index).copied().unwrap_or(*matrix);
        drawable.write(queue, view_projection, *matrix, prev_vp * previous);
        write_fog(drawable, queue, weapon_scene);
        if let Some(seconds) = anim_seconds {
            drawable.write_node_anims(queue, seconds);
            drawable.write_anims(queue, seconds);
        }
    }
}

/// Puts the circuit's scene block on a weapon drawable whose programs read it.
pub(super) fn write_fog(
    drawable: &Drawable,
    queue: &dyn oag_gpu::writes::Writes,
    scene: &mesh_render::Scene,
) {
    if drawable.reads_weapon_scene() {
        drawable.write_scene(queue, scene);
    }
}

impl super::Scene {
    /// `scene` - the circuit's fog, light rig and eye - with the Zone half
    /// switched off, which [`write_fog`] puts on every *live* weapon drawable
    /// whose programs read it. Each weapon's own writer calls it, so a pool slot
    /// nothing draws this frame costs no write: on HD that was some 600 writes
    /// and 4,200 allocations a frame, 1.6 ms of a 2.0 ms `Scene::render`.
    ///
    /// **A drawable nothing writes holds `Scene::off`**: fog off, the stand-in
    /// light and `Fog::camera = (0, 0, 0)`. Every HD weapon program reads
    /// those globals the way a hull's does, so the unwritten drawables were
    /// shaded from an eye at the world's origin and a light that was never the
    /// circuit's: the Plasma bolt's head and the LeachBall's rim, the Plasma
    /// explosion's shells (`rim`-driven too), the Mine's halo spikes, the
    /// Rocket's body (flat black without the rig) all drew wrong. The Zone half
    /// is off because the disc's 39 weapon materials carry no Zone variant, as
    /// the craft's twelve do not (see the call site).
    ///
    /// **Gated on [`Drawable::reads_weapon_scene`] in [`write_fog`], not on a title**: a Pulse
    /// weapon's materials are the GE's fixed pipeline, its stand-in light was
    /// never measured against a scene block, and that is another lane's.
    ///
    /// **Written**: HD's Bomb blast (`write_hd_bomb_blasts`),
    /// framed with `--force-bomb-trip`. **Not written, and open**: the Bomb
    /// blast's Pulse pair (Pulse draws no scene block), the Repulser field and
    /// the mag floor.
    pub(super) fn weapon_scene(scene: &mesh_render::Scene) -> mesh_render::Scene {
        mesh_render::Scene {
            zone: mesh_render::Zone::default(),
            ..*scene
        }
    }
}

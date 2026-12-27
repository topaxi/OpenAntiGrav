//! What a Cannon round draws: its model, its bolt streak and its muzzle
//! flash, on whichever title's own terms the loaded [`CannonDraw`] names.
//!
//! **Two readings, one per executable, and they do not agree on the model.**
//! Pulse hangs `pulse_muzzleflash.vex` on the round for its whole flight and
//! centres its flash quad on the round
//! (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`). Wipeout
//! HD's `CannonBullet` (`docs/ghidra/functions/ps3-hdfury-eu/cannon.md`)
//! instead re-places `hd_muzzleflash` at the firing craft's `cannon_flash`
//! locator every tick the round is under `0.1` s old and hides it after, and
//! centres the flash quad on the same locator - so on HD the round in flight
//! is the bolt streak alone. `oag_title::weapons::CannonLook` carries which.

use oag_title::weapons::{CannonBody, CannonLook};

use super::*;
use crate::cannon_quads::Style;

/// The Cannon's loaded textures and its title's own reading, in one value:
/// `crate::load::weapon_models::cannon_quads`' result, unnamed as a
/// tuple for the line budget the loader's own file has none of.
pub(crate) type CannonAssets = (
    Option<FlareTexture>,
    Option<FlareTexture>,
    Option<CannonLook>,
);

/// What drawing a Cannon round needs beyond the simulation: the title's own
/// reading and, for a title that flashes at the muzzle, every slot's two
/// `cannon_flash` locators in its hull's model space.
///
/// Built once from the loaded liveries; see `oag_livery::Livery`'s own
/// `cannon_flash` field.
#[derive(Debug, Clone, Default)]
pub(crate) struct CannonDraw {
    /// `None` draws on Pulse's terms - see
    /// `oag_title::weapons::WeaponModels::cannon_look`.
    pub(crate) look: Option<CannonLook>,
    /// Per slot, `[left, right]`.
    pub(crate) muzzles: Vec<[Option<Mat4>; 2]>,
}

impl CannonDraw {
    /// Whether the two quads write depth. Pulse's do not
    /// (`cannon-quake-leachbeam.md`, "What draws a Cannon round").
    pub(crate) fn writes_depth(&self) -> bool {
        self.look.is_some_and(|look| look.quad_depth_write)
    }
}

impl Race {
    /// Where each Cannon model is drawn this frame.
    ///
    /// **On Pulse, one per live round, riding it.** `Cannon_Construct`
    /// (`0x088651d8`) loads [`CANNON_MODEL_ENTRY`] into every round instance's
    /// own scene node, velocity-oriented like the Rocket's: a round is a body
    /// in flight with a direction of travel, and
    /// `oag_weapons::projectile::cannon::launch` gives it no independent
    /// orientation to read.
    ///
    /// **On Wipeout HD, one per round under the flash window, at the muzzle** -
    /// see [`Self::cannon_muzzle_matrix`].
    #[must_use]
    pub(crate) fn cannon_model_matrices(&self, draw: &CannonDraw) -> Vec<Mat4> {
        let Some(look) = draw.look else {
            let mut matrices = self.projectile_model_matrices(oag_tables::weapons::Weapon::Cannon);
            matrices.extend(self.detonator_cannon_matrices());
            return matrices;
        };
        let CannonBody::Muzzle { stretch_range } = look.body else {
            return self.projectile_model_matrices(oag_tables::weapons::Weapon::Cannon);
        };
        use oag_fx::weapon_quads::{geometry, random};
        let tick = self.core.sim.world.tick as u32;
        self.core
            .sim
            .flashing_cannon_rounds()
            .filter_map(|(slot, projectile)| {
                let (position, axes) = self.cannon_muzzle_matrix(draw, projectile)?;
                let (_, half_size, _) = random::ranged_flash_roll(
                    slot as u32,
                    tick,
                    self.core.sim.flash_size_range(&look, projectile.owner),
                );
                let scale = half_size / geometry::FLASH_SIZE_SCALE;
                let stretch = random::stretch_roll(slot as u32, tick, stretch_range);
                Some(Mat4::from_cols(
                    (axes[0] * scale).extend(0.0),
                    (axes[1] * scale).extend(0.0),
                    (axes[2] * (scale * stretch)).extend(0.0),
                    position.extend(1.0),
                ))
            })
            .collect()
    }

    /// [`crate::cannon_quads`] on this title's terms: all of them, none culled.
    pub(crate) fn cannon_quad_vertices(
        &self,
        draw: &CannonDraw,
        right: Vec3,
        up: Vec3,
        bolt: &mut Vec<oag_mesh::mesh::GpuVertex>,
        flash: &mut Vec<oag_mesh::mesh::GpuVertex>,
    ) {
        let style = Style {
            look: draw.look,
            detonator: self.view.detonator_rounds_as_cannon,
            muzzle: |projectile: &oag_weapons::projectile::Projectile| {
                self.cannon_muzzle_matrix(draw, projectile)
                    .map(|(position, _)| position)
            },
        };
        self.core
            .sim
            .cannon_quads(&style, (right, up), |_| true, bolt, flash);
    }
}

impl Race {
    /// Detonator's live pulse cannon rounds, on a title that draws them as its own Cannon's
    /// (`Detonator::objects` names no round model); empty otherwise.
    pub(crate) fn detonator_rounds_drawn_as_cannon(
        &self,
    ) -> impl Iterator<Item = &oag_weapons::detonator::cannon::Round> {
        let as_cannon = self.view.detonator_rounds_as_cannon;
        self.core
            .sim
            .world
            .detonator
            .cannon
            .rounds
            .iter()
            .filter(move |round| as_cannon && round.live)
    }

    /// One matrix per such round, posed as an ordinary Cannon round's model is: its basis from
    /// the velocity and the surface normal it rides.
    fn detonator_cannon_matrices(&self) -> Vec<Mat4> {
        self.detonator_rounds_drawn_as_cannon()
            .map(|round| {
                let projectile = oag_weapons::projectile::Projectile {
                    kind: Some(oag_tables::weapons::Weapon::Cannon),
                    position: round.pos,
                    velocity: round.vel,
                    surface: round.normal,
                    ..Default::default()
                };
                self.core.sim.projectile_matrix(
                    oag_tables::weapons::Weapon::Cannon,
                    usize::from(round.slot),
                    &projectile,
                )
            })
            .collect()
    }
}

impl Race {
    /// [`RaceView::cannon_port_matrix`] over the draw's locators.
    pub(crate) fn cannon_muzzle_matrix(
        &self,
        draw: &CannonDraw,
        projectile: &oag_weapons::projectile::Projectile,
    ) -> Option<(Vec3, [Vec3; 3])> {
        self.view
            .cannon_port_matrix(&self.core, &draw.muzzles, projectile)
    }
}

impl RaceView {
    /// The muzzle a round left from, in world space: its position and its
    /// three unit axes, orthonormalised the way `CannonBullet`'s update does
    /// before it scales them (`0x001320e8`: X normalised, Y made orthogonal
    /// to it and normalised, Z their cross product).
    ///
    /// **The muzzle is the firing craft's `cannon_flash` locator, carried by
    /// the craft's live pose**, as `FUN_00130b50` reads its node's world
    /// matrix every tick rather than the pose at the shot.
    ///
    /// **Which of the two is chosen, not measured.** `CannonManager` picks it
    /// off one bit of the craft's own round count (`0x0010fc4c`), and this
    /// engine's spawn already picked a side off the same parity when it laid
    /// the round a quarter-hull to the left or right of the nose
    /// (`oag_weapons::projectile::cannon::launch`). The side is read back
    /// from which side of the craft the round is on rather than carried as
    /// new simulation state, so the flash sits on the side the round's own
    /// streak starts from; whether this engine's left is the original's
    /// `left` node is not checked against a capture.
    ///
    /// Z keeps the locator's own handedness: the cross product is flipped
    /// when it disagrees with the authored Z, rather than trusting that the
    /// authored basis and this engine's hull matrix are both right-handed.
    pub(crate) fn cannon_port_matrix(
        &self,
        core: &SimRace,
        muzzles: &[[Option<Mat4>; 2]],
        projectile: &oag_weapons::projectile::Projectile,
    ) -> Option<(Vec3, [Vec3; 3])> {
        let slot = usize::from(projectile.owner);
        let body = &core.sim.world.ships.get(slot)?.physics.body;
        let left = (projectile.position - body.position).dot(body.right()) < 0.0;
        let local = muzzles.get(slot)?[usize::from(!left)]?;
        let world = self.ship_model_matrix_of(core, slot) * local;
        let x = world.x_axis.truncate().normalize_or_zero();
        let authored_y = world.y_axis.truncate();
        let y = (authored_y - x * x.dot(authored_y)).normalize_or_zero();
        let z = x.cross(y);
        let z = if z.dot(world.z_axis.truncate()) < 0.0 {
            -z
        } else {
            z
        };
        Some((world.w_axis.truncate(), [x, y, z]))
    }
}

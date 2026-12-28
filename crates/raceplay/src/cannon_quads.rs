//! Which Cannon rounds are drawn this picture, and their two quads each: the bolt streak
//! and, for the first moments of a round, the muzzle flash (`oag_fx::weapon_quads`). The
//! desktop and the console ports call the same builder.

use oag_core::TickRate;
use oag_core::math::Vec3;
use oag_fx::psys::ViewCone;
use oag_fx::weapon_quads::{geometry, random};
use oag_mesh::mesh::GpuVertex;
use oag_title::weapons::CannonLook;
use oag_weapons::projectile::Projectile;

use crate::{Race, RaceSim};

/// A `sees` for [`Race::port_cannon_quads`] that refuses a quad with no part in `cone`.
pub fn in_view(cone: ViewCone) -> impl Fn(&[GpuVertex]) -> bool {
    move |quad| {
        let corners = || quad.iter().map(|vertex| Vec3::from(vertex.position));
        let centre = corners().sum::<Vec3>() / quad.len().max(1) as f32;
        let radius = corners().fold(0.0_f32, |most, corner| most.max(corner.distance(centre)));
        cone.sees(centre, radius)
    }
}

/// How one title draws its rounds.
pub(crate) struct Style<M> {
    /// `None` draws on Pulse's terms.
    pub(crate) look: Option<CannonLook>,
    /// Whether Detonator's rounds are drawn as the Cannon's.
    pub(crate) detonator: bool,
    /// Where a title with a `look` centres a round's flash, `None` for no flash.
    pub(crate) muzzle: M,
}

impl RaceSim {
    /// Appends every live round's quads to `bolt` and `flash`, facing a camera whose basis is
    /// `(right, up)`, but for the quads `sees` refuses.
    ///
    /// **The flash's rotation, size and alpha are rolled from [`oag_fx::weapon_quads::random`],
    /// seeded from the round's own slot index and the tick, not from the race's `Rng`**, which
    /// would move every state hash for a value nothing reads back.
    ///
    /// The previous tick's position, the bolt's other end, is `position - velocity * dt`.
    pub(crate) fn cannon_quads<M: Fn(&Projectile) -> Option<Vec3>>(
        &self,
        style: &Style<M>,
        (right, up): (Vec3, Vec3),
        sees: impl Fn(&[GpuVertex]) -> bool,
        bolt: &mut Vec<GpuVertex>,
        flash: &mut Vec<GpuVertex>,
    ) {
        let dt = TickRate::DEFAULT.dt();
        let tick = self.world.tick as u32;
        let (bolt_start, flash_start) = (bolt.len(), flash.len());
        let add = |to: &mut Vec<GpuVertex>, quads: &[GpuVertex]| {
            for quad in quads.as_chunks::<6>().0 {
                if sees(quad) {
                    to.extend_from_slice(quad);
                }
            }
        };
        for projectile in &self.world.projectiles.slots {
            if projectile.kind != Some(oag_tables::weapons::Weapon::Cannon) {
                continue;
            }
            let curr = projectile.position;
            let prev = curr - projectile.velocity * dt;
            let quads = match style.look {
                Some(look) => geometry::shaped_bolt_vertices(
                    prev,
                    curr,
                    right,
                    up,
                    look.bolt_half_width,
                    look.bolt_near_fraction,
                ),
                None => geometry::bolt_vertices(prev, curr, right, up),
            };
            add(bolt, &quads);
        }
        let rounds = &self.world.detonator.cannon.rounds;
        for round in rounds.iter().filter(|round| style.detonator && round.live) {
            add(
                bolt,
                &geometry::bolt_vertices(round.prev, round.pos, right, up),
            );
            if round.age < geometry::FLASH_WINDOW_SECONDS {
                let (rotation, half_size, alpha) = random::flash_roll(u32::from(round.slot), tick);
                add(
                    flash,
                    &geometry::flash_vertices(round.pos, right, up, half_size, rotation, alpha),
                );
            }
        }
        for (slot, projectile) in self.flashing_cannon_rounds() {
            let (centre, (rotation, half_size, alpha)) = match style.look {
                Some(look) => {
                    let Some(position) = (style.muzzle)(projectile) else {
                        continue;
                    };
                    let range = self.flash_size_range(&look, projectile.owner);
                    let roll = random::ranged_flash_roll(slot as u32, tick, range);
                    (position, roll)
                }
                None => (projectile.position, random::flash_roll(slot as u32, tick)),
            };
            add(
                flash,
                &geometry::flash_vertices(centre, right, up, half_size, rotation, alpha),
            );
        }
        if let Some(look) = style.look {
            geometry::scale_rgb(&mut bolt[bolt_start..], look.quad_rgb_scale);
            geometry::scale_rgb(&mut flash[flash_start..], look.quad_rgb_scale);
            if look.bolt_u_from_rear {
                geometry::mirror_u(&mut bolt[bolt_start..]);
            }
        }
    }

    /// The flash's size range for a round `owner` fired: the gifted magazine's where the title
    /// reads one.
    #[doc(hidden)]
    #[must_use]
    pub fn flash_size_range(&self, look: &CannonLook, owner: u8) -> (f32, f32) {
        look.gift_flash_size_range
            .filter(|_| self.gift_cannon_of(usize::from(owner)).is_some())
            .unwrap_or(look.flash_size_range)
    }

    /// Every live Cannon round still inside the flash window, with its slot.
    pub(crate) fn flashing_cannon_rounds(&self) -> impl Iterator<Item = (usize, &Projectile)> {
        self.world
            .projectiles
            .slots
            .iter()
            .enumerate()
            .filter(|(_, projectile)| {
                projectile.kind == Some(oag_tables::weapons::Weapon::Cannon)
                    && oag_weapons::projectile::MAX_FLIGHT_SECONDS - projectile.lifetime
                        < geometry::FLASH_WINDOW_SECONDS
            })
    }
}

impl Race {
    /// Pulse's rounds as a console port draws them: centred on the round, `sees` culling a
    /// quad that is off the picture.
    pub fn port_cannon_quads(
        &self,
        right: Vec3,
        up: Vec3,
        sees: impl Fn(&[GpuVertex]) -> bool,
        bolt: &mut Vec<GpuVertex>,
        flash: &mut Vec<GpuVertex>,
    ) {
        let style = Style {
            look: None,
            detonator: false,
            muzzle: |_: &Projectile| None,
        };
        self.core
            .sim
            .cannon_quads(&style, (right, up), sees, bolt, flash);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quad ahead of an eye looking down -Z is built; one behind it is not.
    #[test]
    fn a_quad_out_of_the_cone_is_refused() {
        let cone = ViewCone::new(Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::NEG_Z, [1.0, 1.0]);
        let sees = in_view(cone);
        let quad = |z: f32| {
            geometry::flash_vertices(Vec3::new(0.0, 0.0, z), Vec3::X, Vec3::Y, 1.0, 0.0, 1.0)
        };
        assert!(sees(&quad(-10.0)));
        assert!(!sees(&quad(10.0)));
    }
}

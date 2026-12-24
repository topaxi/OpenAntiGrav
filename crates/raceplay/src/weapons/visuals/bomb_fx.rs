//! A Bomb's effects on a title that names its own law for them
//! ([`oag_title::Effects::bomb_effects`]): the glow it wears while it lies and the swap to the
//! fast one, the smoke ring started under the blast, and the rays on the ring's own tick; and the
//! two glows of a laid Mine ([`oag_title::Effects::mine_glow`])
//! (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`).

use super::super::*;
use super::flares::{flare_effect_for, late_attach};
use oag_tables::weapons::Weapon;
use oag_title::BombEffects;
use oag_weapons::projectile::Projectile;

/// The bomb's up: its stored road normal, which both the glow's and the ring's matrix carry.
fn up_of(orientation: Quat) -> Vec3 {
    (orientation * Vec3::Y).try_normalize().unwrap_or(Vec3::Y)
}

/// The glow a laid charge wears.
struct Glow {
    worn: Trigger,
    /// Seconds after the drop it is worn from.
    from: f32,
    /// The length of the rows its particles are placed through.
    frame: f32,
}

impl RaceView {
    /// The glow `projectile` wears now, `None` for anything but a Bomb or a Mine on a title that
    /// names a law for it.
    fn laid_glow(&self, projectile: &Projectile) -> Option<Glow> {
        match projectile.kind? {
            Weapon::Bomb => {
                let law = self.bomb_effects?;
                let fast = projectile.age > law.fast_glow_after;
                Some(Glow {
                    worn: if fast {
                        Trigger::BombGlowFast
                    } else {
                        Trigger::BombGlow
                    },
                    from: if fast { law.fast_glow_after } else { 0.0 },
                    frame: law.glow_frame,
                })
            }
            Weapon::Mine => {
                let law = self.mine_glow?;
                let fast = projectile.lifetime < law.fast_under;
                Some(Glow {
                    worn: if fast {
                        Trigger::MineGlowFast
                    } else {
                        Trigger::MineGlow
                    },
                    from: if fast {
                        projectile.age + projectile.lifetime - law.fast_under
                    } else {
                        0.0
                    },
                    frame: 1.0,
                })
            }
            _ => None,
        }
    }

    /// Which effect `slot`'s projectile rides now. A charge past its first glow's time lets
    /// that glow go here, its live particles fading, so the caller attaches the other.
    pub(super) fn flare_due(&mut self, slot: usize, projectile: &Projectile) -> Option<Trigger> {
        self.end_gone_mine_glows(slot, projectile);
        let Some(Glow { worn, .. }) = self.laid_glow(projectile) else {
            return flare_effect_for(projectile.kind);
        };
        if let (Some(riding), Some(effect)) = (self.projectile_flare[slot], self.handles.get(worn))
            && !self.stage.plays(riding, effect)
        {
            self.stage.release(riding);
            self.projectile_flare[slot] = None;
            if projectile.kind == Some(Weapon::Mine) {
                self.mine_glow_faded[slot] = Some(riding);
            }
        }
        Some(worn)
    }

    /// `Mine_Update` (`0x811f329a`) destroys both of a gone Mine's glows, live particles and
    /// all: the one it wears and the one still fading from the swap
    /// (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "A Mine going").
    fn end_gone_mine_glows(&mut self, slot: usize, projectile: &Projectile) {
        if self.mine_glow.is_none() || projectile.kind == Some(Weapon::Mine) {
            return;
        }
        if let Some(faded) = self.mine_glow_faded[slot].take() {
            self.stage.kill_surface(faded);
        }
        let Some(riding) = self.projectile_flare[slot] else {
            return;
        };
        let glows = [Trigger::MineGlow, Trigger::MineGlowFast];
        if glows.iter().any(|&glow| {
            let effect = self.handles.get(glow);
            effect.is_some_and(|effect| self.stage.plays(riding, effect))
        }) {
            self.stage.kill(riding);
            self.projectile_flare[slot] = None;
        }
    }

    /// [`late_attach`], counting a charge's fast glow from the swap and not from the drop.
    pub(crate) fn late_flare(&self, projectile: &Projectile, dt: f32) -> Option<(u32, Vec3)> {
        let worn_from = self.laid_glow(projectile).map_or(0.0, |glow| glow.from);
        late_attach(projectile, worn_from, dt)
    }

    /// Sets a laid charge's glow in the charge's own frame: its particles rise along the road's
    /// normal and stand off it by the matrix's row length.
    pub(super) fn pose_laid_glow(&mut self, slot: usize, projectile: &Projectile) {
        let (Some(law), Some(glow)) = (self.laid_glow(projectile), self.projectile_flare[slot])
        else {
            return;
        };
        self.stage.set_rides_frame(glow, true);
        self.stage.set_ride_scale(glow, law.frame);
        self.stage.orient(glow, up_of(projectile.orientation));
    }

    /// A detonation at `at`: the smoke ring, [`BombEffects::ring_drop`] under it and square to
    /// the road, and the rays at the blast itself, in the frame that faces the camera. Returns
    /// the ring; `age_ticks` is how long ago it went off, which the rays are aged by here and
    /// the ring by the caller.
    pub(super) fn play_bomb_blast(
        &mut self,
        core: &SimRace,
        law: BombEffects,
        at: Vec3,
        orientation: Quat,
        age_ticks: u32,
    ) -> Option<psys::Playing> {
        let up = up_of(orientation);
        if let Some(effect) = self.handles.get(Trigger::BombRays).cloned()
            && let Some(rays) = self.stage.play(&effect, at, 1.0)
        {
            let back = self.view(core).inverse().z_axis.truncate();
            let [_, facing, _] = crate::bomb_blast::hd::camera_frame(up, back);
            self.stage.orient_surface(rays, facing);
            self.stage
                .pre_age(rays, age_ticks, core.sim.dt, &mut self.stage_rng);
        }
        let effect = self.handles.get(Trigger::BombSmokering).cloned()?;
        let ring = self.stage.play(&effect, at - up * law.ring_drop, 1.0)?;
        self.stage.orient_surface(ring, up);
        Some(ring)
    }
}

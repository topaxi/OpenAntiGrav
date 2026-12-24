//! The glow a laid Bomb or Mine wears, on a title that names its own law for it
//! ([`oag_title::Effects::bomb_effects`], [`oag_title::Effects::mine_glow`]): the glow it wears
//! while it lies and the swap to the fast one
//! (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`).

use super::{WeaponFacts, WeaponStage, flare_effect_for, late_attach};
use oag_core::math::{Quat, Vec3};
use oag_fx::psys;
use oag_tables::weapons::Weapon;
use oag_title::Trigger;
use oag_weapons::projectile::Projectile;

/// The bomb's up: its stored road normal, which both the glow's and the ring's matrix carry.
pub(crate) fn up_of(orientation: Quat) -> Vec3 {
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

impl WeaponFacts {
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

    /// [`late_attach`], counting a charge's fast glow from the swap and not from the drop.
    pub(crate) fn late_flare(&self, projectile: &Projectile, dt: f32) -> Option<(u32, Vec3)> {
        let worn_from = self.laid_glow(projectile).map_or(0.0, |glow| glow.from);
        late_attach(projectile, worn_from, dt)
    }
}

impl WeaponStage<'_> {
    /// Which effect `projectile` rides now. A charge past its first glow's time lets that glow
    /// go here, its live particles fading, so the caller attaches the other.
    pub(super) fn flare_due(
        &mut self,
        projectile: &Projectile,
        riding: &mut Option<psys::Playing>,
        faded: &mut Option<psys::Playing>,
    ) -> Option<Trigger> {
        self.end_gone_mine_glows(projectile, riding, faded);
        let Some(Glow { worn, .. }) = self.facts.laid_glow(projectile) else {
            return flare_effect_for(projectile.kind);
        };
        if let (Some(instance), Some(effect)) = (*riding, self.handles.get(worn))
            && !self.stage.plays(instance, effect)
        {
            self.stage.release(instance);
            *riding = None;
            if projectile.kind == Some(Weapon::Mine) {
                *faded = Some(instance);
            }
        }
        Some(worn)
    }

    /// `Mine_Update` (`0x811f329a`) destroys both of a gone Mine's glows, live particles and
    /// all: the one it wears and the one still fading from the swap
    /// (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "A Mine going").
    fn end_gone_mine_glows(
        &mut self,
        projectile: &Projectile,
        riding: &mut Option<psys::Playing>,
        faded: &mut Option<psys::Playing>,
    ) {
        if self.facts.mine_glow.is_none() || projectile.kind == Some(Weapon::Mine) {
            return;
        }
        if let Some(faded) = faded.take() {
            self.stage.kill_surface(faded);
        }
        let Some(worn) = *riding else {
            return;
        };
        let glows = [Trigger::MineGlow, Trigger::MineGlowFast];
        if glows.iter().any(|&glow| {
            let effect = self.handles.get(glow);
            effect.is_some_and(|effect| self.stage.plays(worn, effect))
        }) {
            self.stage.kill(worn);
            *riding = None;
        }
    }

    /// Sets a laid charge's glow in the charge's own frame: its particles rise along the road's
    /// normal and stand off it by the matrix's row length.
    pub(super) fn pose_laid_glow(
        &mut self,
        projectile: &Projectile,
        riding: Option<psys::Playing>,
    ) {
        let (Some(law), Some(glow)) = (self.facts.laid_glow(projectile), riding) else {
            return;
        };
        self.stage.set_rides_frame(glow, true);
        self.stage.set_ride_scale(glow, law.frame);
        self.stage.orient(glow, up_of(projectile.orientation));
    }
}

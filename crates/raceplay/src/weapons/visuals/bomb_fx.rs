//! A Bomb's effects on a title that names its own law for them
//! ([`oag_title::Effects::bomb_effects`]): the glow it wears while it lies and the swap to the
//! fast one, the smoke ring started under the blast, and the rays on the ring's own tick
//! (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`).

use super::super::*;
use super::flares::{flare_effect_for, late_attach};
use oag_title::BombEffects;
use oag_weapons::projectile::Projectile;

/// The bomb's up: its stored road normal, which both the glow's and the ring's matrix carry.
fn up_of(orientation: Quat) -> Vec3 {
    (orientation * Vec3::Y).try_normalize().unwrap_or(Vec3::Y)
}

/// Which glow a Bomb that has lain `age` seconds wears.
fn bomb_glow(law: BombEffects, age: f32) -> Trigger {
    if age > law.fast_glow_after {
        Trigger::BombGlowFast
    } else {
        Trigger::BombGlow
    }
}

impl RaceView {
    /// Which effect `slot`'s projectile rides now. A Bomb past its glow's time lets the first
    /// glow go here, its live particles fading, so the caller attaches the other.
    pub(super) fn flare_due(&mut self, slot: usize, projectile: &Projectile) -> Option<Trigger> {
        let (Some(law), Some(oag_tables::weapons::Weapon::Bomb)) =
            (self.bomb_effects, projectile.kind)
        else {
            return flare_effect_for(projectile.kind);
        };
        let due = bomb_glow(law, projectile.age);
        if let (Some(riding), Some(effect)) = (self.projectile_flare[slot], self.handles.get(due))
            && !self.stage.plays(riding, effect)
        {
            self.stage.release(riding);
            self.projectile_flare[slot] = None;
        }
        Some(due)
    }

    /// [`late_attach`], counting a Bomb's fast glow from the swap and not from the drop.
    pub(super) fn late_flare(&self, projectile: &Projectile, dt: f32) -> Option<(u32, Vec3)> {
        let worn_from = match (self.bomb_effects, projectile.kind) {
            (Some(law), Some(oag_tables::weapons::Weapon::Bomb))
                if bomb_glow(law, projectile.age) == Trigger::BombGlowFast =>
            {
                law.fast_glow_after
            }
            _ => 0.0,
        };
        late_attach(projectile, worn_from, dt)
    }

    /// Sets a Bomb's glow in the bomb's own frame: its particles rise along the road's normal
    /// and stand off it by the bomb matrix's row length.
    pub(super) fn pose_bomb_glow(&mut self, slot: usize, projectile: &Projectile) {
        let (Some(law), Some(oag_tables::weapons::Weapon::Bomb), Some(glow)) = (
            self.bomb_effects,
            projectile.kind,
            self.projectile_flare[slot],
        ) else {
            return;
        };
        self.stage.set_rides_frame(glow, true);
        self.stage.set_ride_scale(glow, law.glow_frame);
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

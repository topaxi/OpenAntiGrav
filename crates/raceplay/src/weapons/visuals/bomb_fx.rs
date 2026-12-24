//! A Bomb's detonation on a title that names its own law for it
//! ([`oag_title::Effects::bomb_effects`]): the smoke ring started under the blast, and the rays
//! on the ring's own tick (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`).

use super::super::*;
use crate::weapon_fx::up_of;
use oag_title::BombEffects;

impl RaceView {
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

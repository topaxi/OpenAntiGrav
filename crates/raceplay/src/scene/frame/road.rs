//! The road's own per-frame vertex writes: the Quake's ripple through the
//! track and both pad models, then the pads' uniforms and the weapon pads'
//! tint. Split out of `frame.rs` under the 1,000-line rule; the pad half is a
//! move, with no behaviour change.

use super::super::super::*;
use super::super::Scene;
use crate::quake_ripple::Ripple;

impl Scene {
    /// Hands each model the road spans a Quake ripples through it - see
    /// [`crate::Ripples`]. A model with none, and every model on a race
    /// that is not Pulse off a PSP disc, keeps still.
    pub fn attach_ripples(&mut self, ripples: crate::Ripples) {
        let attach = |drawable: Option<&mut super::super::Drawable>, ripple: Option<Ripple>| {
            if let Some(drawable) = drawable {
                drawable.set_ripple(ripple);
            }
        };
        attach(Some(&mut self.track), ripples.track);
        attach(self.pads.as_mut(), ripples.pads);
        attach(self.weapon_pads.as_mut(), ripples.weapon_pads);
    }

    /// The Quake's ripple, then the pads.
    ///
    /// **The ripple goes first**: a weapon pad's tint rewrites the pad's
    /// whole node from its authored vertices, adding the ripple's
    /// displacement back itself, so ordering it after the tint would flatten
    /// a pad the bump is crossing for one frame in every frame.
    pub(crate) fn write_road(
        &self,
        queue: &Uploads<'_>,
        race: &Race,
        seconds: f32,
        (view_projection, prev_vp): (Mat4, Mat4),
        pads_ready: &mut Vec<bool>,
        recoloured: &mut Vec<oag_mesh::mesh::GpuVertex>,
    ) {
        // The simulation's own wave, drawn between ticks - `Race::advance_quake` retires it
        // at five seconds, which is also where the bump's envelope reaches
        // nothing, so the road is flat again by the tick it goes.
        let wave = race.view.ripple_wave(&race.core);
        for drawable in [
            Some(&self.track),
            self.pads.as_ref(),
            self.weapon_pads.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            drawable.write_ripple(queue, wave, recoloured);
        }

        for pads in [self.pads.as_ref(), self.weapon_pads.as_ref()]
            .into_iter()
            .flatten()
        {
            pads.write(queue, view_projection, Mat4::IDENTITY, prev_vp);
        }
        // Ready-to-collect vs cooling down - see `Drawable::tint_weapon_pads`
        // and `oag_mesh::weapon_pad` for the recovered mechanism this
        // reproduces. Gameplay state, driven off `seconds` like the scenery.
        pads_ready.extend(
            race.core
                .sim
                .weapon_pad_refresh_left()
                .iter()
                .map(|&left| left <= 0.0),
        );
        // 2048's and Omega's weapon pads are drawn with their circuit, one glow entry per pad.
        if let oag_title::weapon_pad::WeaponPadGlow::ByClass(classes) =
            race.core.sim.weapon_pad_glow
        {
            // A track file's borrowed pads are the weapon pad model, not the track's.
            for drawable in [Some(&self.track), self.weapon_pads.as_ref()]
                .into_iter()
                .flatten()
            {
                drawable.glow_pad_bars(queue, seconds, classes, pads_ready);
            }
        }
        if let Some(weapon_pads) = &self.weapon_pads {
            // A disc circuit's sets carry classes too, and keep its own colours.
            let marked = race.core.sim.weapon_pad_sets
                == Some(oag_title::weapon_pad::WeaponPadSets::AUTHORED);
            let class_of = |i: usize| {
                let pad = marked.then(|| race.core.sim.weapon_pads.get(i)).flatten();
                pad.map_or_else(Default::default, |pad| pad.set.class)
            };
            match race.core.sim.weapon_pad_glow {
                oag_title::weapon_pad::WeaponPadGlow::Cycle(cycle) => {
                    weapon_pads.glow_weapon_pads(queue, seconds, cycle, pads_ready);
                }
                oag_title::weapon_pad::WeaponPadGlow::Authored
                | oag_title::weapon_pad::WeaponPadGlow::ByClass(_) => {
                    weapon_pads.tint_weapon_pads(queue, seconds, pads_ready, class_of, recoloured);
                }
            }
        }
    }
}

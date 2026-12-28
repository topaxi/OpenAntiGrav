//! What the view half and a replay read of a race's modules, on the race types themselves.

use super::*;

impl crate::RaceSim {
    /// `slot`'s view's `screen-fill` this tick as straight-alpha `RGBA` in `0..=1`, or
    /// `None` with none (and in a race without a module).
    #[must_use]
    pub fn extension_fill(&self, slot: usize) -> Option<[f32; 4]> {
        #[cfg(feature = "extensions")]
        {
            let (rgba, shader) = (*self.extensions.on.fill.get(slot)?)?;
            (shader.is_none() && rgba.a > 0).then(|| unit(rgba))
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            None
        }
    }

    /// `slot`'s view's `screen-fill` this tick where a shader draws it: the sending mod, the
    /// shader's place in its `[shaders]`, the colour. A wash of alpha 0 still runs: the
    /// shader says what the colour means.
    #[cfg(feature = "view")]
    #[must_use]
    pub(crate) fn extension_shaded_fill(&self, slot: usize) -> Option<(&str, u16, [f32; 4])> {
        #[cfg(feature = "extensions")]
        {
            let on = &self.extensions.on;
            let (rgba, shader) = (*on.fill.get(slot)?)?;
            let (module, shader) = shader?;
            Some((on.module_id(module), shader, unit(rgba)))
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            None
        }
    }

    /// This tick's `draw-beam`s, with the sending mod.
    #[cfg(feature = "view")]
    pub(crate) fn extension_beams(&self) -> impl Iterator<Item = (&str, Beam)> {
        #[cfg(feature = "extensions")]
        {
            let on = &self.extensions.on;
            on.beams
                .iter()
                .map(|(module, beam)| (on.module_id(*module), *beam))
        }
        #[cfg(not(feature = "extensions"))]
        {
            std::iter::empty()
        }
    }

    /// This tick's `portal-view` for `slot`'s view.
    #[cfg(feature = "view")]
    pub(crate) fn extension_portal_view(&self, slot: usize) -> Option<PortalRequest> {
        #[cfg(feature = "extensions")]
        {
            self.extensions.on.portal_views[slot]
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            None
        }
    }

    /// This tick's `set-shader-param`s for `slot`'s view: mod, shader place, scalar, value.
    #[cfg(feature = "view")]
    pub(crate) fn extension_shader_params(
        &self,
        slot: usize,
    ) -> impl Iterator<Item = (&str, u16, u8, f32)> {
        #[cfg(feature = "extensions")]
        {
            let on = &self.extensions.on;
            on.shader_params
                .iter()
                .filter(move |sent| sent.slot == slot)
                .map(|sent| {
                    (
                        on.module_id(sent.module),
                        sent.shader,
                        sent.index,
                        sent.value,
                    )
                })
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            std::iter::empty()
        }
    }

    /// `slot`'s view's `fov-offset` this tick, degrees: `0.0` with none.
    #[must_use]
    pub fn extension_fov_offset(&self, slot: usize) -> f32 {
        #[cfg(feature = "extensions")]
        {
            self.extensions.on.fov.get(slot).copied().unwrap_or(0.0)
        }
        #[cfg(not(feature = "extensions"))]
        {
            let _ = slot;
            0.0
        }
    }

    /// The race-wide outputs of the modules this tick (`set-sun`, `grade-sky`,
    /// `set-weather`): [`Sky::default`] in a race without a module.
    #[must_use]
    pub fn extension_sky(&self) -> Sky {
        self.extensions.sky()
    }

    /// The modules' numbers for the dev overlay ([`Report`]).
    #[must_use]
    pub fn extension_reports(&self) -> Vec<Report> {
        self.extensions.reports()
    }

    /// Module `index`'s state blob ([`Extensions::state`]).
    #[must_use]
    pub fn extension_state(&self, index: usize) -> Option<&[u8]> {
        self.extensions.state(index)
    }
}

impl crate::Race {
    /// When what gives an animation its clock began, on the scene's clock, which reads
    /// `seconds`: its channel's last event, or for one that moves collision the moment that has
    /// it where the simulation has it at this draw.
    #[cfg(feature = "view")]
    pub(crate) fn anim_started(&self, cue: oag_mesh::mesh::Cue, seconds: f32) -> Option<f32> {
        match cue {
            oag_mesh::mesh::Cue::Channel(start) => self.channel_started(start),
            oag_mesh::mesh::Cue::Mover { animation, .. } => {
                let sim = &self.core.sim;
                let share = self.world_alpha().unwrap_or(1.0);
                let into = sim.movers.seconds_into(animation, sim.world.tick, share)?;
                Some(seconds - into)
            }
        }
    }

    /// The world-clock reading at which `start.channel` (`oag_ext_abi::channel_key`) last
    /// fired, with `start.value` if it names one (any value if not), the clock the scenery's animations ride: `None` before it has fired.
    #[cfg(feature = "view")]
    #[must_use]
    pub fn channel_started(&self, start: oag_mesh::mesh::Start) -> Option<f32> {
        let tick = self
            .core
            .sim
            .extensions
            .last_fired(start.channel, start.value)?;
        Some(tick as f32 / 60.0 + self.flyby_seconds() + self.world_clock_offset())
    }
}

impl crate::RaceSim {
    /// Whether a simulation module runs in this race (MODDED: no ghost; the input recording is
    /// kept and names the modules, README 4.4. Records do not ask this).
    #[must_use]
    pub fn is_modded(&self) -> bool {
        self.extensions.any()
    }

    /// The simulation modules this race runs, as a replay names them.
    #[must_use]
    pub fn mods_used(&self) -> &[oag_replay::header::ModUse] {
        self.extensions.uses()
    }
}

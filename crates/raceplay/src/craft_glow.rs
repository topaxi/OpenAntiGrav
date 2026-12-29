//! Which craft wear a hull overlay or show a boost plume this tick, and how strong: what the
//! desktop's scene and the console ports' drawing both ask, so neither decides it. The
//! overlay's picture is [`oag_fx::hull_overlay`]'s, the plume's reveal
//! [`oag_fx::exhaust::Exhaust::plume_visible`]'s.

use oag_vex::vex::TexTransform;

use crate::Race;

/// One of the two hull overlays, one draw law over two textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// `absorb_surface.mip`, for the second after a craft absorbs a pickup.
    Absorb,
    /// `leachbeam_surface.mip`, while a craft's own LeachBeam pulses.
    LeachBeam,
}

impl Overlay {
    /// Both, in draw order.
    pub const ALL: [Self; 2] = [Self::Absorb, Self::LeachBeam];
}

/// How an overlay is drawn this tick: the vertex colour its texels are weighed by and how far
/// its texture has slid along `v`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullGlow {
    pub tint: [f32; 4],
    pub scroll: f32,
}

/// A boost plume's authored texture transform now: `uv * scale + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlumeUv {
    pub scale: (f32, f32),
    pub offset: (f32, f32),
}

/// Whether `title`'s hulls wear each overlay, in the order of [`Overlay::ALL`]: the absorb
/// one where the title's looks say so, the LeachBeam one only if it has that weapon too.
#[must_use]
pub fn overlays_worn(title: &oag_title::Title) -> [bool; 2] {
    let absorb = oag_fx::hull_overlay::DRAWN && title.looks.hull_overlay.applies_everywhere();
    let leach = absorb
        && title
            .effect_on(oag_title::Trigger::LeachbeamEnergy)
            .is_some();
    [absorb, leach]
}

impl Race {
    /// The absorb overlay's pulse on `slot` this tick - see [`oag_fx::hull_overlay::pulse`] -
    /// or `None` when it draws nothing.
    #[must_use]
    pub fn absorb_overlay_pulse(&self, slot: usize) -> Option<f32> {
        #[cfg(feature = "view")]
        let windows = &self.view.absorb_overlay;
        #[cfg(not(feature = "view"))]
        let windows = &self.fx.absorb;
        windows
            .get(slot)
            .and_then(|window| window.elapsed())
            .and_then(oag_fx::hull_overlay::pulse)
    }

    /// The firing craft's LeachBeam hull-overlay pulse on `slot` this tick, or `None` when it
    /// draws nothing: `Mesh_DrawBatchSet` gates `HullOverlay_SubmitLeachBeamBatched` on a live
    /// beam (`DAT_08b317ac == 2`) and on the craft's weapon record `+0` being positive, and
    /// `LeachBeam_UpdatePool` writes that `+0` with `LeachBeam_PulseStrength` every tick -
    /// measured in play, linger included. See [`oag_fx::beam::Ribbon::pulse_strength`].
    #[must_use]
    pub fn leach_overlay_pulse(&self, slot: usize) -> Option<f32> {
        #[cfg(feature = "view")]
        let leeches = &self.view.leeches;
        #[cfg(not(feature = "view"))]
        let leeches = self.fx.weapons.leeches();
        let (at, _) = self
            .core
            .sim
            .world
            .leach_beams
            .iter()
            .enumerate()
            .find(|(_, beam)| beam.is_some_and(|beam| usize::from(beam.owner) == slot))?;
        leeches.ribbons[at].as_ref()?.pulse_strength()
    }

    /// Whether `slot`'s own hull is left out of the picture: the person's in the cockpit or
    /// looking back.
    fn hull_left_out(&self, slot: usize) -> bool {
        #[cfg(feature = "view")]
        return self.view.hides_hull_of(&self.core, slot);
        #[cfg(all(feature = "camera", not(feature = "view")))]
        return slot == self.core.player_slot() && !self.draws_own_ship();
        #[cfg(not(any(feature = "camera", feature = "view")))]
        {
            // A race without a camera has no view to leave a hull out of.
            let _ = slot;
            false
        }
    }

    /// How `which` overlay is drawn over `slot`'s hull this tick, `None` when it draws
    /// nothing there.
    #[must_use]
    pub fn hull_glow(&self, slot: usize, which: Overlay) -> Option<HullGlow> {
        if !self.core.sim.world.ships[slot].in_world() || self.hull_left_out(slot) {
            return None;
        }
        let pulse = match which {
            Overlay::Absorb => self.absorb_overlay_pulse(slot),
            Overlay::LeachBeam => self.leach_overlay_pulse(slot),
        }?;
        Some(HullGlow {
            tint: oag_fx::hull_overlay::tint(oag_fx::hull_overlay::alpha(pulse)),
            scroll: oag_fx::hull_overlay::scroll(pulse),
        })
    }

    /// Whether `slot` shows a boost plume this tick, the reveal of
    /// [`oag_fx::exhaust::Exhaust::plume_visible`]. HD's plume has its own gate.
    #[must_use]
    pub fn plume_shown(&self, slot: usize) -> bool {
        self.core.sim.world.ships[slot].in_world() && self.exhaust_of(slot).plume_visible()
    }

    /// The plume's own timer on `slot`, in seconds: what its texture track is sampled at.
    #[must_use]
    pub fn plume_clock(&self, slot: usize) -> f32 {
        self.exhaust_of(slot).plume_timer()
    }

    /// The plume's texture transform on `slot` now, sampled from `authored` at the plume's own
    /// timer in 60 Hz frames; the plain transform where the file authors none.
    #[must_use]
    pub fn plume_uv(&self, slot: usize, authored: Option<&TexTransform>) -> PlumeUv {
        match authored {
            Some(transform) => {
                let t = self.plume_clock(slot) * 60.0;
                PlumeUv {
                    scale: transform.scale.sample(t),
                    offset: transform.offset.sample(t),
                }
            }
            None => PlumeUv {
                scale: (1.0, 1.0),
                offset: (0.0, 0.0),
            },
        }
    }
}

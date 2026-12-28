//! The static a weapon hit throws over the player's cockpit view: `CockpitHitFx`
//! (`oag_fx::cockpit_hit`) armed where the camera shake is.
//!
//! `Ship_Damage` (`0x088439ac`) arms both at the end of its `source == 2`
//! block, on every weapon hit to the human (`+0x368 == 0`), outside game modes 2
//! and 12 - this port races in neither. The node runs in every camera view and
//! is only *drawn* in the internal one (`CockpitHitFx_Enqueue` tests
//! `*(g_race_manager + 0x2c0) + 0x6d`), so a hit in the chase view and a switch
//! to the cockpit inside the next 0.6 s shows the rest of the run.
//!
//! The node is the camera's ([`crate::race_camera::RaceCamera`]), so the desktop and
//! both consoles arm, age and build it alike.
//!
//! **Chosen, not measured:** the player's view alone wears it, as the screen
//! flash does (`Race::screen_wash`): an extra seat's view is a chase camera and
//! has no internal view to draw it in. The offsets are drawn from a seeded
//! generator of this race's own once a tick, where the original draws them every
//! frame from the particle system's. A title with no
//! [`oag_title::weapons::WeaponModels::cockpit_hit`], or whose noise failed to
//! load, holds no node and draws nothing.

use oag_core::Rng;
use oag_fx::cockpit_hit::{Node, VERTICES, Vertex};
use oag_fx::exhaust::FlareTexture;

use super::Race;

/// Seed for the offset draws. View-side, like every other effect seed.
pub const COCKPIT_HIT_SEED: u64 = 0x5_9a_2b_05;

/// The node, its generator and the noise it is drawn from.
#[derive(Debug, Clone)]
pub(crate) struct CockpitHit {
    node: Node,
    rng: Rng,
    noise: FlareTexture,
}

impl CockpitHit {
    pub(crate) fn new(noise: FlareTexture) -> Self {
        Self {
            node: Node::default(),
            rng: Rng::new(COCKPIT_HIT_SEED),
            noise,
        }
    }

    /// `CockpitHitFx_Arm`: an arm while a run is going is ignored by the node.
    pub(crate) fn arm(&mut self) {
        self.node.arm();
    }

    /// `CockpitHitFx_Update`, once a drawn tick.
    pub(crate) fn advance(&mut self, dt: f32) {
        self.node.advance(dt, &mut self.rng);
    }
}

/// The noise the cockpit view's hit static is drawn from,
/// `WeaponModels::cockpit_hit`.
///
/// `None` on a title that binds none (HD, 2048, Omega): nothing is requested,
/// so nothing is reported absent. A named entry that is missing, or is not the
/// 64 by 64 the draw's extents divide by, is reported and the static draws
/// nothing.
pub fn load_noise(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> Option<FlareTexture> {
    let what = "the cockpit view's hit static";
    let entry = title.weapon_models.cockpit_hit?.entry;
    let texture = match crate::assets::exhaust_texture(archives, entry) {
        Ok((texture, note)) => {
            report.push(format!("{note} - {what}'s own texture"));
            texture
        }
        Err(why) => {
            report.push(format!("{why} - {what} draws nothing"));
            return None;
        }
    };
    let side = oag_fx::cockpit_hit::TEXELS;
    if texture.width != side || texture.height != side {
        report.push(format!(
            "the cockpit hit static's noise is {}x{}, not {side}x{side} - it draws nothing",
            texture.width, texture.height
        ));
        return None;
    }
    Some(texture)
}

impl Race {
    /// Gives the camera the static's noise, or none with no noise: it then draws nothing.
    pub fn set_cockpit_hit(&mut self, noise: Option<FlareTexture>) {
        self.rig_mut().cockpit_hit = noise.map(|noise| Box::new(CockpitHit::new(noise)));
    }

    /// The static to draw in the view being drawn, or `None` with none: no
    /// node, no run, an extra seat's view, the view through a portal pair, or any
    /// camera but the internal one.
    #[must_use]
    pub fn cockpit_hit_strips(&self) -> Option<[Vertex; VERTICES]> {
        #[cfg(feature = "view")]
        if self.view.extra_viewpoint().is_some() || self.view.viewpoints.through_portal() {
            return None;
        }
        let camera = self.rig();
        if camera.view != oag_display::display::CameraView::Internal {
            return None;
        }
        camera.cockpit_hit.as_ref()?.node.strips()
    }

    /// The noise [`Self::cockpit_hit_strips`] are drawn with: `None` on a title
    /// that draws no static.
    #[must_use]
    pub fn cockpit_hit_noise(&self) -> Option<&FlareTexture> {
        Some(&self.rig().cockpit_hit.as_ref()?.noise)
    }

    /// Whether a run is going, in any camera view, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn cockpit_hit_running_for_tests(&self) -> bool {
        self.rig()
            .cockpit_hit
            .as_ref()
            .is_some_and(|hit| hit.node.running())
    }
}

#[cfg(feature = "view")]
impl crate::RaceView {
    /// `CockpitHitFx_Arm` for a weapon hit on `slot`: the human's own craft only.
    pub(super) fn arm_cockpit_hit(&mut self, core: &crate::SimRace, slot: usize) {
        if slot == core.player_slot()
            && let Some(hit) = &mut self.rig.cockpit_hit
        {
            hit.arm();
        }
    }
}

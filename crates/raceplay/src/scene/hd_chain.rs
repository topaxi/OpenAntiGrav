//! Building Wipeout HD's post chain for [`super::Scene::new`].
//!
//! Split out for the 1,000-line rule in `scripts/check-file-size.py`; a
//! move, with no behaviour change - `Scene::new` had this inline before the
//! Cannon's own two quads needed a field, a parameter and a construction
//! call there and left it with nowhere to put them.

use super::*;

/// Wipeout HD's post chain: its scene target (the original's 8-bit one by default), the read
/// FunkLayerBloom passes and the encode. Present exactly when the circuit
/// authors an `HDR and Bloom` block - see `oag_post::hd_bloom` for
/// what of it is the microcode's. A failure is reported and dropped the way
/// the PSP bloom's is: a race without it is the pre-HDR picture, not a
/// broken one.
///
/// **The glow always draws.** There is no bloom setting: the original offers
/// none in any title, so the only faithful strength is the title's own. The one
/// way to `Glow::Suppressed` is the debug variable [`GLOW_OFF_VARIABLE`], which
/// isolates the glow when a picture is measured against the original's (the
/// downsample ladder and the exposure still run).
///
/// Returns the chain itself (or `None`), the caller's own surface format -
/// **the format is the statement about colour space**: with the chain in
/// place every pipeline built after this call switches to the chain's scene
/// target and its own linear output, see `mesh_render::is_linear_target` -
/// and that caller format again, unshadowed, for the one pass that runs
/// after every chain has already encoded into the caller's view (see
/// `motion_blur` in `Scene::new`).
pub(super) fn build(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    hd_bloom: Option<oag_post::hd_bloom::Params>,
) -> (
    Option<oag_post::hd_bloom::Chain>,
    wgpu::TextureFormat,
    wgpu::TextureFormat,
) {
    let glow = glow(std::env::var_os(GLOW_OFF_VARIABLE).is_some());
    let hd = match hd_bloom
        .map(|params| oag_post::hd_bloom::Chain::new(device, format, size, params, glow))
        .transpose()
    {
        Ok(hd) => hd,
        Err(e) => {
            warn!("hd post chain unavailable ({e}) - the frame draws without it");
            None
        }
    };
    let caller_format = format;
    let format = hd
        .as_ref()
        .map_or(format, oag_post::hd_bloom::Chain::scene_format);
    (hd, format, caller_format)
}

/// Set (to anything) to draw HD's chain with its glow suppressed, for measuring a picture
/// against the original's with the glow isolated.
pub const GLOW_OFF_VARIABLE: &str = "OAG_DEBUG_HD_GLOW_OFF";

/// The glow [`build`] asks for: drawn unless the debug variable is set.
fn glow(off: bool) -> oag_post::hd_bloom::Glow {
    if off {
        oag_post::hd_bloom::Glow::Suppressed
    } else {
        oag_post::hd_bloom::Glow::Drawn
    }
}

/// Omega's tone map (`oag_post::omega_tonemap`), built when the
/// circuit authors a `Tonemap` block and no HD chain already owns the scene
/// target (`owned`). Returns it and the scene format, switched to the linear float one
/// when it is there - the same statement [`build`] makes. A failure is
/// reported and dropped: the race then draws the pre-tonemap picture.
pub(super) fn build_omega(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    caller_format: wgpu::TextureFormat,
    owned: bool,
    size: (u32, u32),
    params: Option<oag_post::omega_tonemap::Params>,
) -> (Option<oag_post::omega_tonemap::Chain>, wgpu::TextureFormat) {
    let omega = match params
        .filter(|_| !owned)
        .map(|params| oag_post::omega_tonemap::Chain::new(device, caller_format, size, params))
        .transpose()
    {
        Ok(omega) => omega,
        Err(e) => {
            warn!("omega tone map unavailable ({e}) - the frame draws without it");
            None
        }
    };
    let format = if omega.is_some() {
        oag_gpu::formats::SCENE_FORMAT
    } else {
        format
    };
    (omega, format)
}

/// Wipeout 2048's `wo_*` chain (`oag_post::wo_composite`), built when the
/// title runs it and the circuit authors its keys, and no other chain already
/// owns the scene target (`owned`). Returns it and the scene format, switched to the
/// linear float one when it is there - the same statement [`build`] makes. A
/// failure is reported and dropped: the race then draws without it.
pub(super) fn build_wo(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    caller_format: wgpu::TextureFormat,
    owned: bool,
    size: (u32, u32),
    params: Option<oag_post::wo_composite::Params>,
) -> (Option<oag_post::wo_composite::Chain>, wgpu::TextureFormat) {
    let wo = match params
        .filter(|_| !owned)
        .map(|params| oag_post::wo_composite::Chain::new(device, caller_format, size, params))
        .transpose()
    {
        Ok(wo) => wo,
        Err(e) => {
            warn!("2048's composite unavailable ({e}) - the frame draws without it");
            None
        }
    };
    let format = if wo.is_some() {
        oag_gpu::formats::SCENE_FORMAT
    } else {
        format
    };
    (wo, format)
}

/// What the scene target stores, given the chains built: HD's and Omega's say, 2048's
/// stores its gamma-2 space, and anything else the value as computed.
pub(super) fn store(
    hd: Option<&oag_post::hd_bloom::Chain>,
    omega: Option<&oag_post::omega_tonemap::Chain>,
    wo: bool,
) -> oag_gpu::formats::SceneStore {
    match (hd, omega) {
        (Some(hd), _) => hd.store(),
        (None, Some(omega)) => omega.store(),
        (None, None) if wo => oag_gpu::formats::SceneStore::Squared,
        (None, None) => oag_gpu::formats::SceneStore::Computed,
    }
}

impl Scene {
    /// The scene target the race pass draws into under any post chain,
    /// or `None` when it draws straight into the caller's view.
    pub(super) fn linear_scene_view(&self) -> Option<&wgpu::TextureView> {
        match (&self.hd, &self.omega, &self.wo) {
            (Some(hd), _, _) => Some(hd.scene_view()),
            (None, Some(omega), _) => Some(omega.scene_view()),
            (None, None, Some(wo)) => Some(wo.scene_view()),
            (None, None, None) => None,
        }
    }

    /// What the scene target stores - see `oag_gpu::formats::SceneStore`.
    pub(crate) fn store(&self) -> oag_gpu::formats::SceneStore {
        store(self.hd.as_ref(), self.omega.as_ref(), self.wo.is_some())
    }

    /// The format the scene's pipelines were built against: the chain's scene target's
    /// under a post chain (HD's may be the 8-bit one), else `caller_format`.
    pub(super) fn scene_format(&self, caller_format: wgpu::TextureFormat) -> wgpu::TextureFormat {
        match (&self.hd, self.draws_linear()) {
            (Some(hd), _) => hd.scene_format(),
            (None, true) => oag_gpu::formats::SCENE_FORMAT,
            (None, false) => caller_format,
        }
    }

    /// Whether the scene's pipelines were built against a post chain's scene
    /// target - see [`build`], [`build_omega`] and [`build_wo`].
    pub(super) fn draws_linear(&self) -> bool {
        self.hd.is_some() || self.omega.is_some() || self.wo.is_some()
    }
}

/// The borrowed zoom-streak ring (`graphics.boost_zoom`): built at the first frame that
/// asks for it, in the caller's frame format, so a race that borrows nothing builds
/// nothing. See [`oag_post::hd_zoom::Host`].
#[derive(Debug)]
pub(super) struct BoostZoom {
    host: std::cell::RefCell<Option<oag_post::hd_zoom::Host>>,
    format: wgpu::TextureFormat,
}

impl BoostZoom {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            host: std::cell::RefCell::new(None),
            format,
        }
    }
}

impl Scene {
    /// Has HD's chain take the next frame's own luminance as its adapted one, as its first
    /// frame does.
    pub(super) fn settle_hd_exposure(&self) {
        if let Some(hd) = &self.hd {
            hd.settle_again();
        }
    }

    /// Wipeout HD's chain over this frame, with the zoom-streak ring's pulse (stepped
    /// once a tick; `None` draws none).
    pub(super) fn run_hd(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        zoom: Option<oag_post::hd_zoom::Frame>,
        timestamps: Option<oag_post::hd_bloom::ChainTimestamps<'_>>,
    ) {
        let Some(hd) = &self.hd else {
            return;
        };
        if oag_gpu::skip::skipped("bloom") {
            return;
        }
        hd.set_zoom_frame(zoom);
        hd.run(
            queue,
            encoder,
            view,
            (viewport.0, viewport.1),
            (viewport.2 as u32, viewport.3 as u32),
            timestamps,
        );
    }

    /// Runs the borrowed zoom-streak ring over `view`, building its host at the first
    /// frame that has a pulse to draw. Nothing is built, bound or encoded for a race
    /// that borrows no ring, which is every race with `graphics.boost_zoom` off.
    pub(super) fn run_boost_zoom(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        race: &Race,
    ) {
        // HD's own chain draws its ring (`Self::run_hd`); a second one over it would double it.
        if self.hd.is_some() {
            return;
        }
        let Some(tuning) = race.borrowed_zoom_tuning() else {
            return;
        };
        let Some(frame) = race.hd_zoom_frame() else {
            return;
        };
        let mut host = self.boost_zoom.host.borrow_mut();
        let host = host
            .get_or_insert_with(|| oag_post::hd_zoom::Host::new(tuning, self.boost_zoom.format));
        let size = self.depth.size();
        host.run(
            device,
            queue,
            encoder,
            view,
            (size.width, size.height),
            (viewport.0 as u32, viewport.1 as u32),
            (viewport.2 as u32, viewport.3 as u32),
            &frame,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_draws_unless_the_debug_variable_turns_it_off() {
        assert_eq!(glow(false), oag_post::hd_bloom::Glow::Drawn);
        assert_eq!(glow(true), oag_post::hd_bloom::Glow::Suppressed);
    }
}

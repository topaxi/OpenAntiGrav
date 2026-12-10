//! The four render flags applied to one profile - its own file so `cli.rs`
//! stays under the size ratchet, which it had a `--fury-path` of headroom to.

use super::Cli;

impl Cli {
    /// Applies `--render-scale`, `--upscaler`, `--anti-aliasing`,
    /// `--motion-blur`, `--shadows`, `--screen-filter`, `--lod`, `--texture-detail` and `--trail-order`'s preset
    /// to one render profile.
    ///
    /// **One function because there are two callers and they disagreed.**
    /// `app.rs` applies these by walking `settings.render_profiles`, which is
    /// keyed by title - and a headless `--race` capture has no title in hand,
    /// so it built a `RenderProfile::default()` instead and every one of these
    /// four flags was silently discarded. That made `just compare-upscalers`
    /// produce three byte-identical images, which is exactly the failure a
    /// comparison instrument cannot survive: it reported "these upscalers look
    /// the same" and nobody could tell that from "the flag did nothing".
    ///
    /// `render_scale` is parsed by the caller because it is the one of the four
    /// that can fail.
    pub(crate) fn apply_render_overrides(
        &self,
        profile: &mut crate::settings::RenderProfile,
        render_scale: Option<oag_display::display::Scale>,
    ) {
        if let Some(render_scale) = render_scale {
            profile.render_scale = render_scale;
            profile.render_scale_chosen = true;
        }
        if let Some(reconstruction) = self.render.reconstruction {
            profile.reconstruction = reconstruction;
        }
        if let Some(msaa) = self.render.msaa {
            profile.msaa = msaa;
        }
        if let Some(motion_blur) = self.render.blur.motion_blur {
            profile.motion_blur = motion_blur;
        }
        if let Some(resolution) = self.render.blur.motion_blur_resolution {
            profile.motion_blur_resolution = resolution;
        }
        if let Some(shadows) = self.render.shadows {
            profile.shadows = shadows;
        }
        if let Some(resolution) = self.render.shadow_resolution {
            profile.shadow_resolution = resolution;
        }
        if let Some(precision) = self.render.scene_precision {
            profile.scene_precision = precision;
        }
        if let Some(lighting) = self.render.circuit_lighting {
            profile.circuit_lighting = lighting;
        }
        if let Some(resolution) = self.render.reflection_resolution {
            profile.reflection_resolution = resolution;
        }
        if let Some(bloom) = self.render.bloom {
            profile.bloom = bloom;
        }
        if let Some(screen_filter) = &self.render.screen_filter {
            profile.screen_filter = screen_filter.clone();
        }
        if let Some(detail) = self.render.lod {
            profile.model_detail = detail;
        }
        if let Some(detail) = self.render.texture_detail {
            profile.texture_detail = detail;
        }
        if let Some(offset) = self.render.glow_offset {
            profile.glow_offset = offset;
        }
        if let Some(order) = self.render.trail_order {
            profile.trail_order = order;
        }
        if let Some(sort) = self.render.scenery_sort {
            profile.scenery_sort = sort;
        }
        if let Some(length) = self.render.trail_length {
            profile.trail_length = length;
        }
        if let Some(weather) = self.render.weather {
            profile.weather = weather;
        }
        if self.capture_view.photo_profile {
            *profile = profile.for_a_photo();
        }
    }
}

//! Which devices keep a persisted driver pipeline cache (`oag_gpu::driver_cache`;
//! `docs/architecture/load-time.md`, "The persisted pipeline cache").

use oag_gpu::driver_cache::{self, Installed};

/// Whether a device gets the cache: a windowed game does, a headless capture only when
/// `OAG_PIPELINE_CACHE=1` asks, and `OAG_PIPELINE_CACHE=0` turns it off for both.
fn wanted(setting: Option<&str>, windowed: bool) -> bool {
    match setting {
        Some("0") => false,
        Some("1") => true,
        _ => windowed,
    }
}

/// Installs the cache on `device` if this run wants one and the device can keep one. Keep the
/// returned value as long as the device draws: dropping it saves and forgets the cache.
pub(crate) fn install(
    device: &wgpu::Device,
    adapter: &wgpu::Adapter,
    windowed: bool,
) -> Option<Installed> {
    let setting = std::env::var("OAG_PIPELINE_CACHE").ok();
    if !wanted(setting.as_deref(), windowed) {
        return None;
    }
    // The build script's digest of every shader source.
    let shaders = env!("OAG_SHADER_DIGEST").parse().unwrap_or_default();
    driver_cache::install(
        device,
        &adapter.get_info(),
        shaders,
        &oag_source::cache::default_pipeline_cache_dir(),
    )
}

#[cfg(test)]
mod tests {
    use super::wanted;

    #[test]
    fn a_window_keeps_a_cache_and_a_capture_only_on_request() {
        assert!(wanted(None, true));
        assert!(!wanted(None, false));
        assert!(wanted(Some("1"), false));
        assert!(!wanted(Some("0"), true));
        assert!(wanted(Some("yes"), true));
    }
}

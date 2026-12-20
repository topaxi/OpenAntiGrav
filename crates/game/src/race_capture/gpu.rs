//! The adapter, device and queue a headless capture draws with.
//!
//! Split out so a caller can open them **before** the circuit loads and hand
//! the load a [`super::TextureSink`] over the same device, which is what keeps
//! the whole circuit's decoded textures off the CPU at once. A capture given no
//! [`CaptureGpu`] opens its own after the load, as it always did.

use anyhow::{Context, Result};

/// The format a capture's scene is drawn into, `Rgba8Unorm` on both paths, because every shader
/// in this pipeline writes gamma-space values and nothing may encode them again
/// ([ADR-0020](../../../../docs/architecture/adr/0020-gamma-authoritative-colour-space.md)).
/// `--presented` used to be `Rgba8UnormSrgb`; the window stopped encoding in the same change,
/// which made two captures of one frame differ by up to 73/255. The non-sRGB twin keeps FSR 1
/// working (`remove_srgb_suffix`).
pub(crate) const CAPTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The adapter a capture chose and the device opened on it.
#[derive(Debug, Clone)]
pub struct CaptureGpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The persisted pipeline cache, when `OAG_PIPELINE_CACHE=1` asks a capture for one.
    pub(super) pipeline_cache: Option<std::sync::Arc<oag_gpu::driver_cache::Installed>>,
}

impl CaptureGpu {
    /// The adapter `renderer` names, or the default one, with a device on it.
    ///
    /// The same adapter the window would have drawn with, so a screenshot is a
    /// picture of what a player sees; there is no surface to be compatible
    /// with, which is the only difference.
    ///
    /// # Errors
    ///
    /// No usable adapter, or the device request failing.
    pub fn request(renderer: &oag_display::display::Renderer) -> Result<Self> {
        let instance = crate::adapter::instance();
        let adapter = crate::adapter::choose(&instance, None, renderer)?.adapter;
        let (device, queue) = pollster::block_on(adapter.request_device(
            &oag_mesh_render::mesh_render::device_descriptor("oag-game race offscreen", &adapter),
        ))
        .context("requesting the device")?;
        let pipeline_cache =
            crate::pipeline_cache::install(&device, &adapter, false).map(std::sync::Arc::new);
        Ok(Self {
            adapter,
            device,
            queue,
            pipeline_cache,
        })
    }

    /// The sink a load opens to upload through this device, asking for the pipelines of a
    /// scene built with `scene` where it is given.
    #[must_use]
    pub fn texture_sink(&self, scene: Option<oag_raceplay::SceneTarget>) -> super::TextureSink {
        super::TextureSink {
            device: self.device.clone(),
            queue: self.queue.clone(),
            scene,
        }
    }
}

impl super::CaptureOptions {
    /// The device this capture draws with: the one the load streamed through,
    /// or a fresh one.
    pub(super) fn open_gpu(&self) -> Result<CaptureGpu> {
        match &self.gpu {
            Some(gpu) => Ok(gpu.clone()),
            None => CaptureGpu::request(&self.renderer),
        }
    }
}

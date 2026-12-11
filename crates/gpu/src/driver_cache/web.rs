//! The browser's half of `driver_cache`: WebGPU has no pipeline cache, so no device has one.

use std::path::Path;

/// Never made: no device here has a cache.
#[derive(Debug)]
pub enum Installed {}

/// Always `None`.
pub fn install(
    _device: &wgpu::Device,
    _adapter: &wgpu::AdapterInfo,
    _shaders: u64,
    _directory: &Path,
) -> Option<Installed> {
    None
}

/// How a device's cache began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warmth {
    /// With a file's pipelines.
    Warm,
    /// Empty, or none.
    Cold,
    /// The load has not ended yet.
    Loading,
}

/// Always [`Warmth::Cold`]: no device here has a cache.
#[must_use]
pub fn warmth(_device: &wgpu::Device) -> Warmth {
    Warmth::Cold
}

/// Always `None`.
#[must_use]
pub fn handle(_device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
    None
}

/// Nothing to write.
pub fn save(_device: &wgpu::Device) {}

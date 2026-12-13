//! What this renderer asks of a device: the optional features it uses and the
//! limits it raises, in the one descriptor every `request_device` shares.

/// The optional device features this renderer uses when the adapter has them.
///
/// **Intersected with the adapter's own, never demanded.** Wipeout HD's
/// textures are DXT blocks on the disc and binding them as such is worth ~250
/// MiB in a race, but `TEXTURE_COMPRESSION_BC` is not universal - the GL
/// backend and WebGL do not have it - and asking a device for a feature it
/// lacks fails the request outright rather than degrading. So this is what
/// every `request_device` in the workspace asks for, and `texture::upload`
/// decodes back to RGBA8 for whatever comes back without it.
///
/// `TIMESTAMP_QUERY` rides along on the same terms, for
/// [`oag_gpu::timing::PassTimer`] - how long the scene pass took, which is the
/// signal dynamic resolution is controlled on
/// ([dynamic-resolution.md](../../../../docs/rendering/dynamic-resolution.md)).
/// **Only the portable bit**, and deliberately not
/// [`oag_gpu::timing::Timing::features`], which would bring
/// `TIMESTAMP_QUERY_INSIDE_ENCODERS` and `TIMESTAMP_QUERY_INSIDE_PASSES` with
/// it: neither is WebGPU-portable, both are a driver behaviour change, and
/// bracketing a pass through its own descriptor needs neither. A device that
/// comes back without the bit gets no timer at all - [`oag_gpu::timing::PassTimer::new`]
/// checks the device rather than trusting the probe.
///
/// `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` rides along for FSR 3.1: it lets wgpu validate a
/// storage binding on `R16Float`, `Rg16Float` and `R8Unorm` against what the adapter really
/// supports, and those are the formats upstream holds the chain's intermediates in
/// (`oag_post::fsr3::Formats::probe` asks the device whether it can). It only widens what
/// validation accepts, so nothing that built before stops building; it also makes
/// sample counts 2, 8 and 16 valid on adapters that report them ([`msaa_sample_counts`]).
/// Native only: WebGPU has no such feature, and the intersection drops it.
///
/// `SHADER_F16` likewise, for the passes FSR 3.1 computes in halves where upstream does
/// (`Formats::probe`); the shaders that use it say `enable f16;`.
///
/// `PIPELINE_CACHE` (Vulkan alone) lets [`oag_gpu::driver_cache`] keep the driver's compiled
/// pipelines between launches. Asking for it changes nothing on a device no cache is installed on.
///
/// `UNRESTRICTED_BYTES_PER_ROW` lets buffer-texture copies align rows to the texel block size
/// instead of 256 bytes where the adapter supports it (Vulkan, Metal, GL, and DX12 with
/// `UnrestrictedBufferTextureCopyPitchSupported`; dropped by intersection on WebGPU).
///
/// This reaches **every** `request_device` in the workspace, the captures and
/// the viewer included, which is why it is one line here rather than a
/// per-site decision: a device descriptor that differs between the window and
/// the capture is how a screenshot stops being comparable with what a player
/// sees. Byte-identity of the `--presented` captures was checked either side
/// of adding it.
#[must_use]
pub fn optional_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    let probe = probe_features();
    // The binding arrays are the `bindless` mesh variant's (`super::bindless`):
    // both or neither, since the variant needs the two together.
    let arrays = if adapter.features().contains(super::bindless::FEATURES) {
        super::bindless::FEATURES
    } else {
        wgpu::Features::empty()
    };
    adapter.features()
        & (wgpu::Features::TEXTURE_COMPRESSION_BC
            | astc_where_no_bc(adapter.features())
            | wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | wgpu::Features::SHADER_F16
            | wgpu::Features::PIPELINE_CACHE
            | wgpu::Features::UNRESTRICTED_BYTES_PER_ROW
            | probe)
        | arrays
}

/// `TEXTURE_COMPRESSION_ASTC`, **only on an adapter without BC**, for the
/// ASTC re-encode (`super::astc`): an adapter with BC keeps the disc's blocks and
/// asks for exactly what it always did. The web build has no cache, so it never asks.
fn astc_where_no_bc(features: wgpu::Features) -> wgpu::Features {
    if cfg!(not(target_arch = "wasm32"))
        && !features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        wgpu::Features::TEXTURE_COMPRESSION_ASTC
    } else {
        wgpu::Features::empty()
    }
}

/// Inside-pass timestamps and fragment counts, only for `perfprobe::marks`: a default build asks
/// a device for exactly what it always did, so a timestamp in a pass could not even validate
/// there, and a normal frame writes none.
fn probe_features() -> wgpu::Features {
    if cfg!(feature = "perf-probe") {
        wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES | wgpu::Features::PIPELINE_STATISTICS_QUERY
    } else {
        wgpu::Features::empty()
    }
}

/// Every format a race scene multisamples: its colour target (a window's own
/// format, or a post chain's), its velocity, its depth and the particle
/// distortion offsets.
const MULTISAMPLED_FORMATS: [wgpu::TextureFormat; 8] = [
    wgpu::TextureFormat::Rgba8Unorm,
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Bgra8Unorm,
    wgpu::TextureFormat::Bgra8UnormSrgb,
    wgpu::TextureFormat::Rgb10a2Unorm,
    oag_gpu::formats::SCENE_FORMAT,
    oag_gpu::formats::VELOCITY_FORMAT,
    super::DEPTH_FORMAT,
];

/// The sample counts WebGPU guarantees, one bit per count.
const GUARANTEED_SAMPLES: u32 = 1 | 4;

/// The sample counts of the last adapter [`device_descriptor`] saw, one bit per count.
/// Process-wide for the reason [`BASE_VERTEX_MISSING`] is.
static SAMPLE_COUNTS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(GUARANTEED_SAMPLES);

/// The sample counts a device made by [`device_descriptor`] on `adapter` can multisample a
/// race with: 1 and 4, and 2, 8 and 16 where the device gets
/// `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` and every multisampled format takes them.
fn sample_count_bits(adapter: &wgpu::Adapter) -> u32 {
    if !optional_features(adapter)
        .contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
    {
        return GUARANTEED_SAMPLES;
    }
    [2, 8, 16]
        .into_iter()
        .filter(|&count| {
            MULTISAMPLED_FORMATS.iter().all(|&format| {
                adapter
                    .get_texture_format_features(format)
                    .flags
                    .sample_count_supported(count)
            })
        })
        .fold(GUARANTEED_SAMPLES, |bits, count| bits | count)
}

/// The sample counts this process's device can multisample with, lowest first: 1 and 4
/// until a [`device_descriptor`] has asked an adapter.
#[must_use]
pub fn msaa_sample_counts() -> Vec<u32> {
    let bits = SAMPLE_COUNTS.load(std::sync::atomic::Ordering::Relaxed);
    [1, 2, 4, 8, 16]
        .into_iter()
        .filter(|count| bits & count != 0)
        .collect()
}

/// Set once a [`device_descriptor`] met an adapter without `DownlevelFlags::BASE_VERTEX`.
///
/// Process-wide because a `wgpu::Device` carries no downlevel flags of its own; conservative when
/// two adapters differ, which no run does.
static BASE_VERTEX_MISSING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Whether an adapter this process asked a device of cannot draw with a base vertex.
pub(super) fn base_vertex_missing() -> bool {
    BASE_VERTEX_MISSING.load(std::sync::atomic::Ordering::Relaxed)
}

/// The device descriptor every `request_device` in this workspace uses.
///
/// One place that knows what this renderer wants of a device, rather than
/// eight that have to be kept agreeing - which they were not: the block-texture
/// feature had to reach the window, both offscreen captures, the loading
/// screen and all three of the viewer's paths, and a site that missed it would
/// have quietly decoded every HD texture back to RGBA8 with nothing to say so.
/// A caller with a further requirement of its own spreads this and overrides
/// that one field, as `oag_game::main::gpu` does with `memory_hints`.
///
/// **Notes an adapter that cannot draw with a non-zero base vertex** (OpenGL below 3.2, ES below
/// 3.2): wgpu-core does not check the flag at `draw_indexed`, so a model whose vertex data is cut
/// across buffers ([`super::geometry::Geometry`]) is refused at load instead, by
/// [`base_vertex_missing`]. `docs/rendering/vertex-buffers.md`.
#[must_use]
pub fn device_descriptor<'a>(
    label: &'a str,
    adapter: &wgpu::Adapter,
) -> wgpu::DeviceDescriptor<'a> {
    if !adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::BASE_VERTEX)
        && !BASE_VERTEX_MISSING.swap(true, std::sync::atomic::Ordering::Relaxed)
    {
        log::warn!(
            "{}: this adapter cannot draw with a base vertex, so a circuit whose vertex data is \
             larger than the device's maximum buffer size will not load",
            adapter.get_info().name
        );
    }
    SAMPLE_COUNTS.store(
        sample_count_bits(adapter),
        std::sync::atomic::Ordering::Relaxed,
    );
    #[cfg(not(target_arch = "wasm32"))]
    super::astc::note_adapter(adapter.features());
    wgpu::DeviceDescriptor {
        label: Some(label),
        required_features: optional_features(adapter),
        required_limits: required_limits(adapter),
        ..Default::default()
    }
}

/// wgpu's default limits with the **texture-dimension limits raised to the
/// adapter's own**, and the binding-array limits to what the `bindless` mesh
/// variant needs where the adapter has them (`super::bindless::with_limits`).
///
/// The default `max_texture_dimension_2d` is 8,192, and Wipeout Omega's Talon's
/// Junction ships `ds_floor_cs.gnf` 16,384 texels wide: `create_texture` on it
/// was a validation error and, with wgpu's errors fatal, a panic that ended the
/// race load. Desktop adapters and lavapipe report 16,384 or more, so asking for
/// the adapter's number is enough there. Only the resolution limits move
/// (`Limits::using_resolution`), so nothing else about what the device promises
/// changes. An adapter that is still below a texture's size is handled where
/// the texture is uploaded - see `texture::first_fitting_level`.
///
/// It also raises the ceiling `oag_game::upscale::target_size` clamps a render
/// target to, because that reads the device's own limit. `Scale::RANGE` tops out
/// at 200 %, so only a display wider than 4,096 pixels at that scale (an 8K
/// panel) could ever have been clamped at 8,192, and it is now allowed what the
/// adapter allows.
#[must_use]
pub fn required_limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
    let mut limits = super::bindless::with_limits(
        wgpu::Limits::default().using_resolution(adapter.limits()),
        adapter,
    );
    if let Some(side) = forced_texture_side() {
        limits.max_texture_dimension_2d = limits.max_texture_dimension_2d.min(side);
    }
    limits
}

/// `OAG_MAX_TEXTURE_SIDE=<n>`: the device is made with `max_texture_dimension_2d` at most `n`,
/// so a Steam Deck's 16,384 or a phone's 8,192 can be tried on a desktop adapter that allows
/// more. Unset, or not a number, changes nothing.
fn forced_texture_side() -> Option<u32> {
    std::env::var("OAG_MAX_TEXTURE_SIDE")
        .ok()?
        .trim()
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::probe_features;

    #[test]
    fn a_default_build_asks_for_no_timestamp_inside_a_pass() {
        assert_eq!(
            probe_features().is_empty(),
            !cfg!(feature = "perf-probe"),
            "the probe's device features belong to `perf-probe` alone"
        );
    }
}

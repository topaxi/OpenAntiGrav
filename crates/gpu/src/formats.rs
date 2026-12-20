//! The formats of the offscreen targets the scene pass draws into and the
//! post chain reads.
//!
//! Defined here rather than beside the pass that owns each, because the other
//! side of the pair needs the value in real code (`oag-mesh` gates its bloom
//! output on [`SCENE_FORMAT`]; `oag-post`'s FSR 3 readback samples
//! [`VELOCITY_FORMAT`]) and neither crate may depend on the other.

use oag_display::scene_store::SceneStore;

/// The screen-space velocity target's format. `Rg16Float` is enough for a uv
/// delta and is multisample-renderable at 4x - pinned by
/// `rg16float_is_multisample_renderable_at_4x_on_this_adapter` in
/// `oag_post::motion_blur`'s tests, with `Rgba16Float` as the documented
/// fallback should an adapter ever fail that pin.
pub const VELOCITY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// The offset target blend class 8 draws into and the Omega composite reads.
///
/// **Chosen, not measured.** The executable's target is `R8G8_SNORM` (Gnm word
/// `0x22c103`, `docs/ghidra/functions/ps4-omega-eu/heat-haze.md`, confidence
/// 75) and WebGPU cannot render to `rg8snorm`, so the offsets are summed in
/// half floats and the reader clamps what it reads to the `[-1, 1]` an SNORM
/// write would have left.
pub const DISTORTION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// The float scene target's format: linear, and wide enough for the bloom gate to
/// see luminance above 1.0. HD's scene is in [`SCENE_FORMAT_8BIT`] by default. Drawing into it is what tells every mesh pipeline
/// to output linear light - see `oag_mesh_render::mesh_render::is_linear_target`.
pub const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The 8-bit scene target's format, as the race draws into it: Wipeout HD's own
/// `A8R8G8B8` (`docs/rendering/hd-track-tone.md`, "HD's blends combine encoded
/// values"). Only a scene that stores encoded values ([`SceneStore::Encoded`]) is
/// drawn into it: every draw writes the encoded byte, a blend combines encoded
/// bytes and the attachment clamps each to `[0, 1]`, as the console's does. The
/// format alone says nothing about colour space here (every gamma target is
/// `Rgba8Unorm` too), so the store goes with it: see `is_scene_target`.
pub const SCENE_FORMAT_8BIT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The view the post chain reads the 8-bit scene through: the texture unit decodes
/// each texel with the sRGB curve before it filters, as the console's units do on a
/// fetch with gamma nibble 7, so a bilinear tap averages light in one hardware tap.
pub const SCENE_READ_8BIT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The format a race's scene target is drawn in: [`SCENE_FORMAT_8BIT`] when the scene
/// stores encoded values and the player keeps the original's precision, else
/// [`SCENE_FORMAT`].
#[must_use]
pub fn scene_format(store: SceneStore, eight_bit: bool) -> wgpu::TextureFormat {
    if eight_bit && store == SceneStore::Encoded {
        SCENE_FORMAT_8BIT
    } else {
        SCENE_FORMAT
    }
}

/// Whether a pipeline drawing into `format` with `store` draws into a race's scene
/// target, and so computes in linear light: [`SCENE_FORMAT`] whatever it stores, or
/// [`SCENE_FORMAT_8BIT`] holding encoded values.
#[must_use]
pub fn is_scene_target(format: wgpu::TextureFormat, store: SceneStore) -> bool {
    format == SCENE_FORMAT || (format == SCENE_FORMAT_8BIT && store == SceneStore::Encoded)
}

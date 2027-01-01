//! Recovered constants of the PSP's bloom pass, shared by `oag-post` and
//! CPU-side HUD glow renderers without linking a GPU backend.

/// Width of the original's bloom scratch buffers, `g_bloom_buffer_width`
/// (`DAT_08a84cf0`), exactly half of the PSP's 480.
pub const BLOOM_WIDTH: u32 = 240;

/// Height of the same, `g_bloom_buffer_height` (`DAT_08a84cf4`), half of 272.
pub const BLOOM_HEIGHT: u32 = 136;

/// The blur kernel, `g_bloom_blur_weights` (`DAT_08ab2348`), eleven bytes
/// verbatim.
///
/// **Deliberately not normalised.** They sum to `472`, i.e. `472/255 = 1.85`
/// per axis and `3.43x` over both, and that gain is the original's - it is a
/// large part of why its glow is as strong as the exhaust measurement on
/// `exhaust.md` found. Dividing it out would be a different effect.
pub const BLUR_WEIGHTS: [u8; 11] = [20, 30, 40, 50, 64, 64, 64, 50, 40, 30, 20];

/// How far the outermost tap reaches, in texels of the bloom buffer. The
/// original's offsets run `i - 5` for `i` in `0..11`.
pub const BLUR_RADIUS: i32 = 5;

/// `g_bloom_composite_strength` (`DAT_08ab2344`), the byte `0xaf` the
/// composite's `GU_FIX` source factor carries on every channel.
pub const COMPOSITE_STRENGTH: u8 = 0xaf;

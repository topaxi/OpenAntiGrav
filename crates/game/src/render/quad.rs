//! What of a quad instance is the GPU's: its vertex layout, the shared uniforms and the
//! instance buffer. The quad itself and how a draw list becomes quads are [`oag_ui::quads`].

use oag_ui::quads::Quad;

use super::Renderer;

/// The vertex attributes of a [`Quad`] instance, in field order.
pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32,
    5 => Float32,
    6 => Float32x2,
    7 => Float32x2,
    8 => Float32x4
];

/// Shared with both shaders.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Uniforms {
    pub(super) viewport: [f32; 2],
    pub(super) screen: [f32; 2],
    pub(super) atlas: [f32; 2],
    /// The sprite sheet's size, for normalising its pixel-space UVs. This took
    /// the slot a padding pair held, so the struct is still 32 bytes.
    pub(super) sprites: [f32; 2],
    /// Where the movie sits in screen space: `[x, y, width, height]`. Only
    /// `video.wesl` reads this; `ui.wesl` still declares the field so the two
    /// shaders agree on the buffer's layout.
    pub(super) video_rect: [f32; 4],
    /// The face atlas's size, for normalising `Draw::FacedText`'s pixel-space
    /// UVs - `ui.wesl` alone reads this; `video.wesl` does not declare the
    /// field at all, the same way it already stops short of `sprites`.
    pub(super) face_atlas: [f32; 2],
    /// The buttons atlas's own size, the same idiom one field up -
    /// `ui.wesl` alone reads this too. Occupies the 8 bytes a `_padding`
    /// field held before `Draw::FacedText { role: "Buttons" }` existed:
    /// WGSL still rounds `Uniforms` to 64 bytes either way (`vec4`
    /// alignment), so this has to be *this* field and not one appended
    /// after it - appending would leave `ui.wesl`'s own `buttons_atlas`
    /// reading whatever the real padding held instead.
    pub(super) buttons_atlas: [f32; 2],
    /// `[pixels per grid unit, sharp-bilinear flag, 0, 0]`: the HUD stretch
    /// `ui.wesl` reads to blend only the last pixel of each texel. Zero flag
    /// for everything but a raster HUD asked for `sharp-bilinear`.
    pub(super) hud: [f32; 4],
    /// [`super::Renderer::set_movie_warp`], which `video.wesl` alone reads.
    pub(super) movie_warp: [f32; 4],
}

impl Renderer {
    /// Gives the next [`Self::render_with`] a quad buffer of its own.
    ///
    /// Each call fills the buffer with `queue.write_buffer`, which lands before
    /// the encoder's passes run, so two calls into one encoder share one
    /// buffer and both passes draw the *second* call's quads - the first
    /// call's rules and bullet vanished from `Grid Selection` that way, and a
    /// flyer card between two calls is the only place this crate records two.
    /// The old buffer stays alive in the encoder until it is submitted.
    pub fn renew_quad_buffer(&mut self, device: &wgpu::Device) {
        self.quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("oag-game quads"),
            size: (self.quad_capacity * std::mem::size_of::<Quad>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
    }
}

//! Rasterises a [`Draw`] list with wgpu.
//!
//! Two pipelines and nothing else: one for colour-modulated quads, which covers
//! text, solid fills and the front end's own images, and one for a movie frame
//! out of three 8-bit planes. Everything is positioned in the grid its source's
//! XML places widgets in - the PSP's 480x272, the PS2's 640x448 - and
//! letterboxed into whatever the window is, so those coordinates can be used
//! untouched. See [`Space`], and note that a grid and the aspect it is *shown*
//! as are two different numbers on the PS2.
//!
//! The same code path serves the window and the headless screenshot. That is
//! deliberate: a screenshot that went through a different pipeline would not
//! prove anything about what the window shows.

use anyhow::{Context, Result};

use oag_display::space::{SCREEN, Space};
use oag_ui::font::{self, Atlas};
use oag_ui::frontend::{Align, Draw};

mod backdrop;
mod face;
mod glow;
mod hud_scale;
pub mod inset;
mod quad;
mod resources;
mod scene;
mod text;
mod video;
mod warp;

use face::{face_atlas_size, face_sampler, fit_to_device, upload_face};
use resources::{
    sampler_entry, sampler_kind, texture_entry, ui_bind_group, uniform_entry, upload_rg8,
    upload_rgba,
};

use hud_scale::HudStretch;

/// Screen pixels per unit of `space`'s grid once it is letterboxed into `viewport`, as the
/// renderer measures it for the HUD stretch.
#[must_use]
pub fn hud_pixels_per_grid(space: Space, viewport: (f32, f32, f32, f32)) -> f32 {
    HudStretch::measure(space, viewport)
}

/// The mods' vector icons, rasterised at the pixels `hud` is drawn at in `viewport` (the
/// window rasterises them on another thread, as it is resized); a refusal is warned.
pub fn rasterise_hud_icons(
    hud: &mut oag_hud::Assets,
    viewport: (f32, f32, f32, f32),
    safe_area: Option<u8>,
) {
    let mut notes = Vec::new();
    let pixels = hud_pixels_per_grid(hud.space, viewport) * hud.art.safe_area_scale(safe_area);
    hud.rasterise_vector_icons(pixels, &mut notes);
    for note in notes {
        log::warn!("{note}");
    }
}
use quad::{
    MODE_ATLAS, MODE_BUTTONS_ATLAS, MODE_FACE_ATLAS, MODE_SPRITE, MODE_SPRITE_ADDITIVE,
    MODE_SPRITE_GRADIENT, Quad, Uniforms,
};
use text::GlyphSlot;
use video::{Video, upload_planes};

pub use backdrop::{DrawSceneLayer, FuryBackdrop, SCENE_LAYER_FORMAT, SceneLayer};
pub use scene::SceneBackdrop;
pub use warp::Warp;

/// What a glyph's baked outline is drawn in when nothing supplies a colour.
///
/// Fully transparent, so the outline drops out and only the body draws. See the
/// `Draw::Text` arm in [`Renderer::render_with`] for why this rather than the body
/// colour or an invented black.
const TRANSPARENT: [f32; 4] = [0.0, 0.0, 0.0, 0.0];

/// How many quads the instance buffer holds before it is grown.
const INITIAL_QUADS: usize = 1024;

/// A movie's plane geometry, so textures can be sized once.
#[derive(Debug, Clone, Copy)]
pub struct VideoFormat {
    /// Luma width.
    pub width: u32,
    /// Luma height.
    pub height: u32,
    /// Chroma width.
    pub chroma_width: u32,
    /// Chroma height.
    pub chroma_height: u32,
}

impl VideoFormat {
    /// The plane geometry `movie`'s cached frames need, or `None` when it has
    /// no frames to show.
    ///
    /// Three callers ask the same question - the front end's intro, the menus'
    /// backdrop, and the offscreen capture of either - so it is one function.
    /// `None` covers a source that carries no such movie, `--no-video`, and a
    /// refused decode, and every one of those has to end in a renderer built
    /// **without** the video pipeline: building it and never filling it draws a
    /// green rectangle rather than nothing, the planes being zeroed rather than
    /// absent.
    #[must_use]
    pub fn of(movie: &crate::movie::Movie) -> Option<Self> {
        movie.frames.as_ref().map(|frames| Self {
            width: movie.width,
            height: movie.height,
            chroma_width: frames.chroma_width,
            chroma_height: frames.chroma_height,
        })
    }

    /// The same question, asked of a movie whose frames have moved onto a
    /// decode thread.
    ///
    /// [`crate::movie::Feed::spawn`] consumes the [`crate::movie::FrameStore`],
    /// so [`VideoFormat::of`] cannot answer for a movie that is being played in a
    /// window - `frames` is `None` there and the honest reading of that is "no
    /// picture", which would build a renderer with no video pipeline and draw the
    /// menus on black. The feed carries the four numbers across instead.
    #[must_use]
    pub fn of_feed(feed: &crate::movie::Feed) -> Self {
        Self {
            width: feed.width,
            height: feed.height,
            chroma_width: feed.chroma_width,
            chroma_height: feed.chroma_height,
        }
    }
}

/// The renderer.
pub struct Renderer {
    ui_pipeline: wgpu::RenderPipeline,
    ui_bind_group: wgpu::BindGroup,
    /// What [`Self::ui_bind_group`] was built against, kept so
    /// [`Self::set_sprites`] can rebuild it around a new sheet without
    /// touching the atlas half.
    ui_layout: wgpu::BindGroupLayout,
    atlas_view: wgpu::TextureView,
    atlas_sampler: wgpu::Sampler,
    /// Kept, like [`Self::atlas_view`], so [`Self::set_face_atlas`] can
    /// rebuild [`Self::ui_bind_group`] without losing the sprite sheet.
    sprite_view: wgpu::TextureView,
    sprite_sampler: wgpu::Sampler,
    sprite_format: wgpu::TextureFormat,
    /// The second glyph texture, for `Draw::FacedText` - a 1x1 placeholder
    /// until [`Self::set_face_atlas`] loads a real one; see [`face`].
    face_view: wgpu::TextureView,
    face_sampler: wgpu::Sampler,
    /// `Some` once a role has loaded; see [`Self::push_text`]'s `face`.
    face_atlas: Option<Atlas>,
    /// The role name [`Self::face_atlas`] was loaded for - `"Title"` for
    /// Wipeout HD's chrome, `"Default"` for Pulse's body face loaded beside
    /// its own `menu`-role primary. A `Draw::FacedText` whose own `role`
    /// does not match this (case-insensitively), or a `face_atlas` still
    /// `None`, falls back to [`Self::atlas`] - see [`Self::push_text`]'s
    /// `face` argument.
    face_role: Option<&'static str>,
    /// The third glyph texture, for `Draw::FacedText { role: "Buttons" }` -
    /// a 1x1 placeholder until `Renderer::set_buttons_atlas` loads
    /// `ps_buttons.fnt`/`PS_BUTTONS.fnt`. Reuses `Self::face_sampler`
    /// (identical linear descriptor) rather than a second one - see
    /// `render::resources::ui_bind_group`'s own doc.
    buttons_view: wgpu::TextureView,
    /// `Some` once `Renderer::set_buttons_atlas` has loaded a real atlas.
    /// Unlike `Self::face_atlas`, there is no role name to check and no
    /// fallback to `Self::atlas` when this is `None` - a `Draw::FacedText`
    /// asking for `"Buttons"` with nothing loaded draws **nothing**, per
    /// `CLAUDE.md`'s "never invent" rule: the plain codepoint this would
    /// otherwise fall back to is a Greek letter, not a button glyph. See
    /// `render::text::atlas_for`.
    buttons_atlas: Option<Atlas>,
    /// [`Self::set_movie_warp`].
    movie_warp: [f32; 4],
    /// The role [`Self::buttons_atlas`] answers to: `Buttons`, or `Title` on
    /// a title whose body face holds the other slot. See
    /// [`Renderer::set_buttons_atlas`].
    buttons_role: &'static str,
    /// Which substitute glyph each of the title's button stand-ins draws as
    /// right now; empty draws the disc's own. See [`oag_ui::prompt`].
    prompt_substitution: oag_ui::prompt::Substitution,
    /// The hints the last cleared pass and the passes over it drew; see [`Self::hints`].
    hints: Vec<oag_ui::hints::Hint>,
    uniform_buffer: wgpu::Buffer,
    quad_buffer: wgpu::Buffer,
    quad_capacity: usize,
    /// Where a draw list's views start, and the pixel rectangle each is clipped to:
    /// see [`Self::set_scissors`]. Empty draws the list unclipped, the common case.
    scissors: Vec<(usize, [u32; 4])>,
    /// Per-draw horizontal text clips `(index, left, right)`, spent by the next
    /// draw like [`Self::scissors`].
    clips: Vec<(usize, f32, f32)>,
    /// The `Dynamic HUD` warp for the next draw, spent by it like [`Self::scissors`].
    warp: Option<Warp>,
    atlas: Atlas,
    /// The sprite sheet's pixel size, which the shader needs to normalise UVs.
    sprites: (u32, u32),
    video: Option<Video>,
    /// The selection screen's fly-by clip: a plane set of its own, sized to
    /// the clip, with the uniform buffer that carries its rect - see
    /// [`Self::set_fly_by`]. The front end's `video` is sized once from its
    /// boot movie, and a clip of another shape in it would be a garbled
    /// picture rather than an error.
    fly_by: Option<(Video, wgpu::Buffer)>,
    /// Whether the fly-by planes hold a frame of the clip on screen. A quad over
    /// planes nothing has filled is a green rectangle, so until this is set (and
    /// after [`Self::clear_fly_by`]) a fly-by draw draws nothing.
    fly_by_filled: bool,
    /// The Fury menu backdrop's clouds and passes, once a boot has loaded
    /// them - see [`Self::set_fury_backdrop`]. `None` draws a
    /// `Draw::FuryBackdrop` as nothing, which is the honest absence.
    fury: Option<FuryBackdrop>,
    /// The HD-style scene backdrop - see [`Self::set_scene_backdrop`].
    scene: Option<SceneBackdrop>,
    /// What the pipelines were built for, kept so the backdrop's composite
    /// can be built later against the same target.
    target_format: wgpu::TextureFormat,
    quads: Vec<Quad>,
    /// The grid the draw lists it is given are in, and what that grid is shown
    /// as. [`Space::PSP`] until someone says otherwise, which is what every
    /// caller that draws our own layouts - the loading screen, the menus, the HUD.
    space: Space,
    /// The scale the widgets of a list are drawn at about the grid's centre: a title's
    /// `Safe Area Setting` on its front end, `1.0` everywhere else. See [`inset`].
    inset: f32,
    /// How a raster HUD is stretched - see [`hud_scale`].
    hud: HudStretch,
    /// The frame-end bloom, built the first time a list carries a [`Draw::GlowStamp`].
    glow: Option<glow::Glow>,
    /// Where the PS2 front end's glow is added back ([`Self::set_glow_offset`]).
    glow_offset: oag_display::display::GlowOffset,
    /// Whether a list drawn over what the target already holds (`LoadOp::Load`) blooms its stamps
    /// too; see [`Self::set_glow_over_scene`].
    glow_over_scene: bool,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("quad_capacity", &self.quad_capacity)
            .field("has_video", &self.video.is_some())
            .finish()
    }
}

impl Renderer {
    /// The face this renderer sets text in.
    #[must_use]
    pub fn face(&self) -> &Atlas {
        &self.atlas
    }

    /// Tells the renderer which grid the draw lists it is given are in.
    ///
    /// Set from the front end's own [`Space`] whenever a stage draws a source's
    /// XML rather than one of our layouts. Nothing calls this for the loading
    /// screen or the menus, whose rects this project authors at 480x272.
    pub fn set_space(&mut self, space: Space) {
        self.space = space;
    }

    /// Lets a list drawn over the target's existing picture bloom its [`Draw::GlowStamp`]s, as one
    /// drawn on a cleared target does. Off by default: only a front-end page over a parked race
    /// is known to end its frame in the front end's `Bloom_Draw` (`docs/ui/pause-menu.md`,
    /// "Pulse's pause rows bloom"); the overlays, the results table's stamp and the track panel
    /// also draw with `Load` and stay unbloomed.
    pub fn set_glow_over_scene(&mut self, on: bool) {
        self.glow_over_scene = on;
    }

    /// Adds the PS2 front end's glow back where `offset` says (`graphics.glow_offset`) from
    /// the next list on. No other title's front end has an offset to move.
    pub fn set_glow_offset(&mut self, offset: oag_display::display::GlowOffset) {
        self.glow_offset = offset;
    }

    /// Draws every widget of the lists it is given at `scale` about the grid's centre; the
    /// pictures behind them are not moved. `1.0` (the default) draws as authored. See [`inset`].
    pub fn set_inset(&mut self, scale: f32) {
        self.inset = scale;
    }

    /// The scale set by [`Self::set_inset`].
    #[must_use]
    pub fn inset(&self) -> f32 {
        self.inset
    }

    /// Builds the pipelines for a target of `format`.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        video: Option<VideoFormat>,
        atlas: Atlas,
        sprites: &oag_hud::sprite::Sheet,
    ) -> Result<Self> {
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("oag-game uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("oag-game quads"),
            size: (INITIAL_QUADS * std::mem::size_of::<Quad>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // The built-in 5x7 glyphs are hard-edged pixel art and smoothing them
        // turns crisp shapes into mush; the disc's fonts are antialiased and
        // drawn at fractional scales, where nearest sampling combs them. So the
        // filter follows the atlas rather than being fixed.
        let filter = if atlas.is_real() {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        };
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas"),
            mag_filter: filter,
            min_filter: filter,
            ..Default::default()
        });

        let atlas = fit_to_device(device, "glyph atlas", atlas);
        let atlas_texture = upload_rg8(
            device,
            queue,
            "glyph atlas",
            atlas.width,
            atlas.height,
            &atlas.luma,
            &atlas.coverage,
        );
        let atlas_view = atlas_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // The disc's images are authored at screen resolution and drawn at it,
        // so linear filtering here only softens what should be a 1:1 blit. It is
        // linear anyway because nothing guarantees 1:1 once a screen scales an
        // image, and a magnified nearest sample is the worse failure.
        let sprite_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprites"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        // **The sheet's format has to follow the target's colour space**, and
        // getting this wrong is not subtle. A `.mip` palette holds sRGB bytes.
        // Declaring the texture sRGB makes sampling return linear, which is
        // right when the target is sRGB and encodes on write - the window - and
        // wrong when it is not: the headless capture targets `Rgba8Unorm` on
        // purpose, so linear values would go into the PNG unencoded. Measured
        // rather than reasoned: the logo's dominant teal is `(36, 147, 153)` in
        // the texture and came out `(5, 74, 81)` in a capture, which is that
        // colour linearised exactly once.
        //
        // Text and fills are not affected either way - they write their colour
        // straight through with no sRGB source - so this is the only draw kind
        // that can differ between the window and a screenshot.
        let sprite_format = if format.has_srgb_suffix() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        let sprite_texture = upload_rgba(
            device,
            queue,
            "sprite sheet",
            sprite_format,
            sprites.width,
            sprites.height,
            &sprites.rgba,
        );
        let sprite_view = sprite_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // No title has loaded a role yet at construction - see
        // `Self::set_face_atlas`, which every menu-drawing caller reaches
        // once it knows whether this title named one. Always linear-filtered
        // and always bound, the same way `sprite_sampler` is, so loading a
        // real face later needs no layout change.
        let face_view = upload_face(device, queue, None);
        let face_sampler = face_sampler(device);
        // The buttons atlas, uploaded through the same helper `face_view`
        // is - it is the identical shape (a two-channel glyph texture, 1x1
        // placeholder until a title's boot loads a real one) - see
        // `Renderer::buttons_view`'s own doc for why this is a separate
        // texture rather than a second use of `face_view`.
        let buttons_view = upload_face(device, queue, None);

        let ui_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                uniform_entry(0),
                texture_entry(1),
                sampler_entry(2, sampler_kind(atlas.is_real())),
                texture_entry(3),
                sampler_entry(4, wgpu::SamplerBindingType::Filtering),
                texture_entry(5),
                sampler_entry(6, wgpu::SamplerBindingType::Filtering),
                texture_entry(7),
                sampler_entry(8, wgpu::SamplerBindingType::Filtering),
            ],
        });

        let ui_bind_group = ui_bind_group(
            device,
            &ui_layout,
            &uniform_buffer,
            &atlas_view,
            &atlas_sampler,
            &sprite_view,
            &sprite_sampler,
            &face_view,
            &face_sampler,
            &buttons_view,
        );

        let ui_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/ui.wgsl")).into(),
            ),
        });

        let ui_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&ui_layout)],
            immediate_size: 0,
        });

        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&ui_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &ui_shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Quad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &quad::ATTRIBUTES,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &ui_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // **Premultiplied, and it composites identically to the
                    // `ALPHA_BLENDING` this used to be.** The two differ in
                    // exactly one factor - the colour source, `One` here
                    // against `SrcAlpha` there - and `fs_main` multiplies the
                    // colour by its own alpha before returning it, cancelling
                    // the difference. The alpha component is
                    // `BlendComponent::OVER` in both, so `render_with(
                    // LoadOp::Load, ..)` does not move; the pause-overlay test
                    // below asserts that directly. What it buys is a
                    // **per-quad** additive blend without a second pipeline or
                    // a split pass - a quad emitting an alpha of zero leaves
                    // the destination factor at one - which is what the three
                    // lock-on sight models' own `pass_mask` asks for. See
                    // [`MODE_SPRITE_ADDITIVE`] and [`Draw::BlendedSprite`].
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(device).as_ref(),
        });

        let video = video
            .map(|format_info| Video::new(device, &uniform_buffer, format, format_info))
            .transpose()?;

        Ok(Self {
            ui_pipeline,
            ui_bind_group,
            ui_layout,
            atlas_view,
            atlas_sampler,
            sprite_view,
            sprite_sampler,
            sprite_format,
            face_view,
            face_sampler,
            face_atlas: None,
            face_role: None,
            buttons_view,
            buttons_atlas: None,
            movie_warp: [0.0; 4],
            buttons_role: oag_ui::language::roles::BUTTONS,
            prompt_substitution: oag_ui::prompt::Substitution::none(),
            hints: Vec::new(),
            uniform_buffer,
            quad_buffer,
            quad_capacity: INITIAL_QUADS,
            scissors: Vec::new(),
            clips: Vec::new(),
            warp: None,
            atlas,
            sprites: (sprites.width, sprites.height),
            video,
            fly_by: None,
            fly_by_filled: false,
            fury: None,
            scene: None,
            target_format: format,
            quads: Vec::new(),
            space: Space::PSP,
            inset: 1.0,
            hud: HudStretch::default(),
            glow: None,
            glow_offset: oag_display::display::GlowOffset::default(),
            glow_over_scene: false,
        })
    }

    /// Builds [`Self::glow`] on first use. `false` when it will not build: the list then draws
    /// with no glow, and the log says so once per attempt.
    fn ensure_glow(&mut self, device: &wgpu::Device) -> bool {
        if self.glow.is_none() {
            match glow::Glow::new(device, &self.ui_layout, self.target_format) {
                Ok(glow) => self.glow = Some(glow),
                Err(error) => {
                    log::warn!("front-end glow: {error:#} - the list draws without its bloom");
                    return false;
                }
            }
        }
        true
    }

    /// Builds the PS2's bloom chain the first time a list's mask is the PS2's; `false` when it will
    /// not build, and the list draws without its bloom.
    fn ensure_ps2_glow(&mut self, device: &wgpu::Device) -> bool {
        let format = self.target_format;
        let Some(glow) = self.glow.as_mut() else {
            return false;
        };
        match glow.ps2_bloom(device, format) {
            Ok(_) => true,
            Err(error) => {
                log::warn!("front-end PS2 glow: {error:#} - the list draws without its bloom");
                false
            }
        }
    }

    /// Replaces the sprite sheet every later draw samples.
    ///
    /// What the selection screens need: their stills are per circuit, read
    /// when a circuit is selected rather than at boot, and a sheet is one
    /// texture. The caller hands over a sheet that **extends** the one this
    /// was built with (`oag_hud::sprite::Sheet::extended`), so every placement
    /// the menus already hold stays where it was and nothing has to be
    /// restored when the screen closes. One texture upload and one bind
    /// group; the pipeline, the atlas and the uniforms are untouched.
    pub fn set_sprites(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sprites: &oag_hud::sprite::Sheet,
    ) {
        let sprite_texture = upload_rgba(
            device,
            queue,
            "sprite sheet",
            self.sprite_format,
            sprites.width,
            sprites.height,
            &sprites.rgba,
        );
        self.sprite_view = sprite_texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.ui_bind_group = ui_bind_group(
            device,
            &self.ui_layout,
            &self.uniform_buffer,
            &self.atlas_view,
            &self.atlas_sampler,
            &self.sprite_view,
            &self.sprite_sampler,
            &self.face_view,
            &self.face_sampler,
            &self.buttons_view,
        );
        self.sprites = (sprites.width, sprites.height);
    }

    /// The plane geometry the video pipeline was built for.
    #[must_use]
    pub fn video_format(&self) -> Option<VideoFormat> {
        self.video.as_ref().map(|v| v.format)
    }

    /// Builds the front end's video planes for movies of `format`, unless they already are
    /// of it: for a movie chosen after the renderer was built.
    ///
    /// # Errors
    ///
    /// The pipeline could not be built.
    pub fn set_video(&mut self, device: &wgpu::Device, format: VideoFormat) -> Result<()> {
        let same = self.video.as_ref().is_some_and(|video| {
            (video.format.width, video.format.height) == (format.width, format.height)
        });
        if !same {
            self.video = Some(Video::new(
                device,
                &self.uniform_buffer,
                self.target_format,
                format,
            )?);
        }
        Ok(())
    }

    /// Builds the fly-by's planes for clips of `format`, unless they already
    /// are: a [`Draw::Video`] of [`oag_ui::frontend::Video::FlyBy`] draws from
    /// them once [`Self::upload_fly_by_frame`] has filled them.
    ///
    /// # Errors
    ///
    /// The pipeline could not be built.
    pub fn set_fly_by(&mut self, device: &wgpu::Device, format: VideoFormat) -> Result<()> {
        let same = self.fly_by.as_ref().is_some_and(|(video, _)| {
            (video.format.width, video.format.height) == (format.width, format.height)
        });
        if same {
            return Ok(());
        }
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("oag-game fly-by uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let video = Video::new(device, &uniforms, self.target_format, format)?;
        self.fly_by = Some((video, uniforms));
        self.fly_by_filled = false;
        Ok(())
    }

    /// Stops drawing the fly-by until the next [`Self::upload_fly_by_frame`]:
    /// the selection changed and the new clip has no picture yet, so the old
    /// circuit's last frame must not stay up.
    pub fn clear_fly_by(&mut self) {
        self.fly_by_filled = false;
    }

    /// Uploads one decoded frame of the fly-by clip into [`Self::set_fly_by`]'s planes.
    ///
    /// # Errors
    ///
    /// No fly-by planes, a frame that is not I420 or one shorter than its planes.
    pub fn upload_fly_by_frame(
        &mut self,
        queue: &wgpu::Queue,
        frame: &crate::movie::VideoFrame,
    ) -> Result<()> {
        let (video, _) = self.fly_by.as_ref().context("no fly-by planes")?;
        upload_planes(video, queue, frame)?;
        self.fly_by_filled = true;
        Ok(())
    }

    /// Uploads one decoded frame as three consecutive planes.
    ///
    /// Only [`crate::movie::PixelFormat::I420`] is implemented today; anything
    /// else is rejected rather than silently misread.
    pub fn upload_frame(
        &self,
        queue: &wgpu::Queue,
        frame: &crate::movie::VideoFrame,
    ) -> Result<()> {
        let video = self.video.as_ref().context("no video pipeline")?;
        upload_planes(video, queue, frame)
    }

    /// Draws `list` into `view`, clearing it first.
    ///
    /// What a stage does: it owns the frame, so it starts from black and the
    /// bars outside `viewport` are what it leaves uncovered. `clip` is
    /// `(index, left, right)` for a marquee row - see `oag_ui_screens::marquee`.
    #[expect(clippy::too_many_arguments, reason = "clip is one more fact")]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        list: &[Draw],
        viewport: (f32, f32, f32, f32),
        clip: Option<(usize, f32, f32)>,
    ) {
        self.render_with(
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            device,
            queue,
            encoder,
            view,
            list,
            viewport,
            clip,
        );
    }

    /// Clips the next [`Self::overlay`] per view of a split screen: from draw index
    /// `at` of the list until the next entry's, only pixels inside `rect`
    /// (`[x, y, width, height]` in target pixels) are written. Entries are in draw
    /// order; the draws before the first are clipped to the viewport. Spent by the
    /// next overlay, so a list that sets none is drawn whole.
    pub fn set_scissors(&mut self, scissors: Vec<(usize, [u32; 4])>) {
        self.scissors = scissors;
    }

    /// Clips individual text draws `(index, left, right)` horizontally in
    /// screen space for the next [`Self::render_with`]. Spent by that draw.
    pub fn set_clips(&mut self, clips: Vec<(usize, f32, f32)>) {
        self.clips = clips;
    }

    /// Bends the next [`Self::overlay`] by the `Dynamic HUD` warp (`oag_hud::concave`), or
    /// draws it flat with `None`. Spent by that draw, like [`Self::set_scissors`].
    pub fn set_warp(&mut self, warp: Option<Warp>) {
        self.warp = warp;
    }

    /// Draws `list` **over** whatever is already in `view`.
    ///
    /// What the performance overlay does: it is not a stage and does not own
    /// the frame, so it has to keep what the stage drew. That is the only
    /// difference - a second pass with the same pipelines, which is also why
    /// the overlay needs a renderer of its own rather than a flag on the
    /// stage's: a race draws through [`oag_raceplay::Scene`] and has no
    /// [`Renderer`] at all.
    pub fn overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        list: &[Draw],
        viewport: (f32, f32, f32, f32),
    ) {
        self.render_with(
            wgpu::LoadOp::Load,
            device,
            queue,
            encoder,
            view,
            list,
            viewport,
            None, // the overlay never marquees; only a menu row does
        );
    }

    /// `pub` rather than private, and for the same reason [`Self::render`]
    /// and [`Self::overlay`] already are: the composition root's own
    /// `menu_stage` module is a different crate (the `[[bin]]` over this
    /// `[lib]`), and it draws its own rows over a parked race's
    /// already-resolved picture exactly this way - `LoadOp::Load` with the
    /// menu's own marquee `clip` still honoured, which neither
    /// [`Self::render`] nor [`Self::overlay`] alone offers.
    #[expect(clippy::too_many_arguments, reason = "one wrapper's worth of load op")]
    pub fn render_with(
        &mut self,
        load: wgpu::LoadOp<wgpu::Color>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        list: &[Draw],
        viewport: (f32, f32, f32, f32),
        clip: Option<(usize, f32, f32)>,
    ) {
        self.quads.clear();
        self.hud.pixels_per_grid = HudStretch::measure(self.space, viewport);
        // Where the movie sits in the quad order. The list is painted back to
        // front, and the `LogoFMV` screen puts a black `Image` *behind* its
        // `Movie`, so drawing the movie first unconditionally would let that
        // black backdrop paint straight over the picture.
        let mut video_at = None;
        // Where the movie sits in screen space - not always all of it, since a
        // PS2 `.PSS`'s own display aspect pillarboxes inside [`SCREEN`] rather
        // than filling it the way a `.PMF` always has. See
        // `oag_display::space::pillarbox`.
        let mut video_rect = [0.0, 0.0, self.space.size.0, self.space.size.1];
        // The fly-by clip's place in the order and in screen space: the same two
        // facts, for the planes of its own.
        let mut fly_by_at = None;
        let mut fly_by_rect = [0.0; 4];
        // Where the Fury backdrop sits, the same way: its passes run before
        // this one and its composite is drawn at its place in the order.
        let mut fury_at = None;
        let mut stamps: Vec<glow::Stamp> = Vec::new();
        // The quads the latest text draw laid out, which a `Draw::GlowText` after it stamps.
        let mut last_text = 0..0;
        // The same for the latest sprite, which a `Draw::GlowTexel` after it stamps.
        let mut last_sprite = 0..0;
        let mut scene_at = None;
        let scissors = std::mem::take(&mut self.scissors);
        let mut clips = std::mem::take(&mut self.clips);
        let warp = self.warp.take();
        let mut warp_end = None;
        let mut segments: Vec<(u32, [u32; 4])> = Vec::new();
        let inset = inset::placement(self.space, self.inset);
        let inset_clip = |left: f32, right: f32| match &inset {
            Some(p) => (left * p.scale + p.offset[0], right * p.scale + p.offset[0]),
            None => (left, right),
        };
        // A marquee row's clip is two x positions in the grid, moved with the row.
        let clip = clip.map(|(at, left, right)| {
            let (left, right) = inset_clip(left, right);
            (at, left, right)
        });
        for (_, left, right) in &mut clips {
            (*left, *right) = inset_clip(*left, *right);
        }
        let space = self.space;
        // Moved ahead of the loop so a backdrop, which the loop borrows past its own turn, is
        // the list's and not a copy.
        let moved: Vec<Option<Draw>> = match &inset {
            Some(at) => list
                .iter()
                .map(|draw| inset::inset(draw, at, space))
                .collect(),
            None => Vec::new(),
        };
        for (index, draw) in list.iter().enumerate() {
            let draw = moved.get(index).and_then(Option::as_ref).unwrap_or(draw);
            // Where this draw's quads begin is where a view's scissor does.
            while let Some(&(at, rect)) = scissors.get(segments.len()) {
                if at > index {
                    break;
                }
                segments.push((self.quads.len() as u32, rect));
            }
            // A page in transition lays its text out at rest, then scales the quads.
            let (draw, magnify) = match draw {
                Draw::Magnified {
                    factor,
                    offset,
                    text,
                } => (text.as_ref(), Some((*factor, *offset))),
                other => (other, None),
            };
            // A stretched text is laid out as its text, then its quads are scaled about its anchor.
            let (draw, stretch) = match draw {
                Draw::Stretched { x_scale, text } => (text.as_ref(), Some(*x_scale)),
                other => (other, None),
            };
            let quads_before = self.quads.len();
            if warp_end.is_none() && warp.as_ref().is_some_and(|w| index >= w.until) {
                warp_end = Some(quads_before);
            }
            match draw {
                // Unwrapped above.
                Draw::Stretched { .. } | Draw::Magnified { .. } => {}
                Draw::GlowStamp { rect, value } => stamps.push(glow::Stamp::Value(*rect, *value)),
                Draw::GlowTexel => stamps.extend(
                    self.quads[last_sprite.clone()]
                        .iter()
                        .copied()
                        .map(glow::Stamp::Texel),
                ),
                Draw::GlowText { value } => {
                    // The original's stamp is each glyph quad grown one pixel left and up:
                    // Grid Selection's `GRID 1` covers 269..332 x 92..112 in EDRAM where ours
                    // lays its glyphs at 270..332 x 93..112 (**measured**, confidence 65, one
                    // string at scale 1.0).
                    stamps.extend(self.quads[last_text.clone()].iter().map(|quad| {
                        let [x, y, w, h] = quad.rect;
                        glow::Stamp::Value([x - 1.0, y - 1.0, w + 1.0, h + 1.0], *value)
                    }));
                }
                Draw::FuryBackdrop(frame) => {
                    fury_at = Some((self.quads.len() as u32, frame.as_ref()));
                }
                Draw::SceneBackdrop(frame) => {
                    scene_at = Some((self.quads.len() as u32, frame.as_ref()));
                }
                Draw::Fill { rect, color } => self.push_solid(*rect, *color, [0.0, 0.0]),
                Draw::ChamferedFill {
                    rect,
                    chamfer,
                    color,
                } => self.push_solid(*rect, *color, *chamfer),
                Draw::GradientFill { rect, left, right } => {
                    self.push_gradient(*rect, *left, *right)
                }
                Draw::GradientSprite {
                    rect,
                    uv,
                    left,
                    right,
                } => self.quads.push(Quad {
                    rect: *rect,
                    uv: *uv,
                    color: *left,
                    border: *right,
                    mode: MODE_SPRITE_GRADIENT,
                    rotation: 0.0,
                    chamfer: [0.0, 0.0],
                    tile: [0.0, 0.0],
                    warp: [0.0; 4],
                }),
                Draw::Video {
                    rect,
                    source: oag_ui::frontend::Video::FlyBy,
                    ..
                } => {
                    if self.fly_by_filled {
                        fly_by_at = Some(self.quads.len() as u32);
                        fly_by_rect = *rect;
                    }
                }
                Draw::Video { rect, .. } => {
                    video_at = Some(self.quads.len() as u32);
                    video_rect = *rect;
                }
                Draw::Sprite { rect, uv, color } => {
                    let quad = Quad {
                        rect: *rect,
                        uv: *uv,
                        color: *color,
                        // A sprite is sampled as RGBA and never mixed, so this is
                        // inert here. It still has to be a real value.
                        border: *color,
                        mode: MODE_SPRITE,
                        rotation: 0.0,
                        chamfer: [0.0, 0.0],
                        tile: [0.0, 0.0],
                        warp: [0.0; 4],
                    };
                    if warp.as_ref().is_some_and(|w| w.columned(*rect)) {
                        self.quads.extend(warp::columns(quad));
                    } else {
                        self.quads.push(quad);
                    }
                }
                Draw::Triangles(triangles) => {
                    self.quads.extend(triangles.iter().map(Quad::triangle));
                }
                Draw::SolidTriangles { triangles, color } => {
                    let solid = [
                        self.atlas.solid.x as f32 + 0.5,
                        self.atlas.solid.y as f32 + 0.5,
                    ];
                    self.quads.extend(
                        triangles
                            .iter()
                            .map(|corners| Quad::solid_triangle(corners, *color, solid)),
                    );
                }
                Draw::TiledSprite {
                    rect,
                    uv,
                    repeat,
                    color,
                } => self.quads.push(Quad {
                    rect: *rect,
                    uv: *uv,
                    color: *color,
                    border: *color,
                    mode: MODE_SPRITE,
                    rotation: 0.0,
                    chamfer: [0.0, 0.0],
                    tile: *repeat,
                    warp: [0.0; 4],
                }),
                Draw::RotatedSprite {
                    rect,
                    uv,
                    color,
                    rotation,
                } => self.quads.push(Quad {
                    rect: *rect,
                    uv: *uv,
                    color: *color,
                    border: *color,
                    mode: MODE_SPRITE,
                    rotation: *rotation,
                    chamfer: [0.0, 0.0],
                    tile: [0.0, 0.0],
                    warp: [0.0; 4],
                }),
                Draw::BlendedSprite {
                    rect,
                    uv,
                    color,
                    rotation,
                    blend,
                } => self.quads.push(Quad {
                    rect: *rect,
                    uv: *uv,
                    color: *color,
                    border: *color,
                    // **The model's own class, mapped and not chosen.**
                    // `Additive` is the one this pipeline expresses as
                    // something other than an over-blend; `AlphaOver` *is* the
                    // over-blend, and the `0x400` class has no equivalent for a
                    // 2D overlay quad and is declared by nothing measured
                    // reaching here, so it draws as it did rather than being
                    // invented an equation.
                    mode: match blend {
                        Some(oag_vex::vex::BlendClass::Additive) => MODE_SPRITE_ADDITIVE,
                        _ => MODE_SPRITE,
                    },
                    rotation: *rotation,
                    chamfer: [0.0, 0.0],
                    tile: [0.0, 0.0],
                    warp: [0.0; 4],
                }),
                Draw::Text {
                    x,
                    y,
                    scale,
                    color,
                    border,
                    align,
                    text,
                    wrap_width,
                } => {
                    // Transparent is a no-op for the menu/built-in fonts' constant
                    // mask, and the picked default for the HUD fonts. See
                    // `docs/ui/hud.md` for the fuller reasoning and open question.
                    let border = border.unwrap_or(TRANSPARENT);
                    // By index, not `y` - a label shares its row's `y`.
                    let bounds = clip
                        .filter(|(at, ..)| *at == index)
                        .or_else(|| clips.iter().copied().find(|(at, ..)| *at == index))
                        .map(|(_, l, r)| (l, r));
                    match wrap_width {
                        Some(width) => {
                            self.push_wrapped_text(
                                GlyphSlot::Primary,
                                *x,
                                *y,
                                *scale,
                                *color,
                                border,
                                *align,
                                text,
                                *width,
                                bounds,
                            );
                        }
                        None => self.push_text(
                            GlyphSlot::Primary,
                            *x,
                            *y,
                            *scale,
                            *color,
                            border,
                            *align,
                            text,
                            bounds,
                        ),
                    }
                }
                Draw::FacedText {
                    // Resolved against `Self::face_role`/`Self::buttons_atlas`
                    // below - a `"buttons"` role always reads
                    // `Self::buttons_atlas` and never falls back
                    // ([`GlyphSlot::Buttons`]'s own doc); every other role
                    // falls back to the primary atlas the way it always has,
                    // whether or not it matches `Self::face_role`. See
                    // `Self::face_role`'s own doc.
                    role,
                    x,
                    y,
                    scale,
                    color,
                    border,
                    align,
                    text,
                    wrap_width,
                } => {
                    let border = border.unwrap_or(TRANSPARENT);
                    let bounds = clip
                        .filter(|(at, ..)| *at == index)
                        .or_else(|| clips.iter().copied().find(|(at, ..)| *at == index))
                        .map(|(_, l, r)| (l, r));
                    // A `Buttons` draw with the third slot holding another
                    // role's face (Pulse's `Title`) draws nothing: sampling
                    // that face would print the button codepoints as letters.
                    let Some(slot) = self.slot_for(role) else {
                        continue;
                    };
                    match wrap_width {
                        Some(width) => {
                            self.push_wrapped_text(
                                slot, *x, *y, *scale, *color, border, *align, text, *width, bounds,
                            );
                        }
                        None => self
                            .push_text(slot, *x, *y, *scale, *color, border, *align, text, bounds),
                    }
                }
            }
            if let (Some(k), Draw::Text { x, .. }) = (stretch, draw) {
                text::stretch_quads(&mut self.quads[quads_before..], *x, k);
            }
            if let Some((factor, offset)) = magnify {
                text::magnify_quads(&mut self.quads[quads_before..], factor, offset);
            }
            if matches!(draw, Draw::Text { .. } | Draw::FacedText { .. }) {
                last_text = quads_before..self.quads.len();
            }
            if matches!(draw, Draw::Sprite { .. }) {
                last_sprite = quads_before..self.quads.len();
            } else if !matches!(draw, Draw::GlowTexel) {
                last_sprite = 0..0;
            }
        }

        self.collect_hints(&load, list, clip.map(|(at, ..)| at));
        if self.hud.mode.snaps_geometry() {
            hud_scale::snap_sprites(&mut self.quads, self.hud.pixels_per_grid);
        }
        if let Some(warp) = &warp {
            let end = warp_end.unwrap_or(self.quads.len());
            warp::bend(&mut self.quads[..end], self.space.size, warp.amplitude);
        }
        // The glow mask's instances sit after the list's own, drawn only by the mask pass.
        let normal = self.quads.len() as u32;
        let ps2_mask = glow::is_ps2_mask(&stamps);
        let glowing = !stamps.is_empty()
            && segments.is_empty()
            && (self.glow_over_scene || matches!(load, wgpu::LoadOp::Clear(_)))
            && self.ensure_glow(device)
            && (!ps2_mask || self.ensure_ps2_glow(device));
        if glowing {
            self.quads.extend(glow::mask_quads(&stamps));
        }
        let uniforms = Uniforms {
            // Fitted to the *viewport rectangle*, not to the surface. The
            // two are the same thing at `Aspect::Psp` on a PSP-shaped
            // window and are not otherwise, and feeding the surface here
            // would letterbox the widgets a second time inside the bars
            // `set_viewport` already left.
            viewport: letterbox_in(
                (viewport.2 as u32, viewport.3 as u32),
                self.space.display_aspect,
            ),
            // The **grid**, not the display aspect: this maps a draw's rect
            // onto the viewport, and the rects are in grid coordinates.
            // `letterbox_in` above is the one that wants the other number.
            // See `oag_display::space::Space`.
            screen: [self.space.size.0, self.space.size.1],
            atlas: [self.atlas.width as f32, self.atlas.height as f32],
            sprites: [self.sprites.0 as f32, self.sprites.1 as f32],
            video_rect,
            face_atlas: face_atlas_size(self.face_atlas.as_ref()),
            buttons_atlas: face_atlas_size(self.buttons_atlas.as_ref()),
            hud: {
                let mut hud = self.hud.uniform();
                hud[2] = f32::from(u8::from(self.atlas.is_outlined()));
                hud
            },
            movie_warp: self.movie_warp,
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        if let Some((_, fly_by_uniforms)) = &self.fly_by {
            queue.write_buffer(
                fly_by_uniforms,
                0,
                bytemuck::bytes_of(&Uniforms {
                    video_rect: fly_by_rect,
                    movie_warp: [0.0; 4],
                    ..uniforms
                }),
            );
        }

        if self.quads.len() > self.quad_capacity {
            self.quad_capacity = self.quads.len().next_power_of_two();
            self.quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("oag-game quads"),
                size: (self.quad_capacity * std::mem::size_of::<Quad>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.prepare_backdrops(
            (device, queue, encoder),
            (
                fury_at.map(|(_, frame)| frame),
                scene_at.map(|(_, frame)| frame),
            ),
            (viewport.2 as u32, viewport.3 as u32),
        );
        let total = normal;
        if !self.quads.is_empty() {
            queue.write_buffer(&self.quad_buffer, 0, bytemuck::cast_slice(&self.quads));
        }

        // Quads behind a picture, the picture, then the quads in front of it -
        // for each of the two pictures a list can carry, in the order the
        // list puts them, so the list's own order is honoured.
        let mut cuts: Vec<(u32, backdrop::Cut)> = Vec::new();
        cuts.extend(video_at.map(|at| (at, backdrop::Cut::Video)));
        cuts.extend(fly_by_at.map(|at| (at, backdrop::Cut::FlyBy)));
        cuts.extend(fury_at.map(|(at, _)| (at, backdrop::Cut::Fury)));
        cuts.extend(scene_at.map(|(at, _)| (at, backdrop::Cut::Scene)));
        cuts.sort_unstable();
        // The list, once, into `target`: the real one, and again into the glow's scratch frame.
        let record = |encoder: &mut wgpu::CommandEncoder,
                      target: &wgpu::TextureView,
                      load: wgpu::LoadOp<wgpu::Color>,
                      viewport: (f32, f32, f32, f32)| {
            let stamp = oag_gpu::timing::stamp("hud and ui");
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // A clearing pass clears the whole surface to black, so whatever the
            // rectangle does not cover stays black - which is what the bars are.
            let (x, y, width, height) = oag_gpu::fit::viewport(viewport);
            pass.set_viewport(x, y, width, height, 0.0, 1.0);
            let mut drawn = 0;
            let whole = [
                viewport.0 as u32,
                viewport.1 as u32,
                viewport.2 as u32,
                viewport.3 as u32,
            ];
            let draw_quads = |pass: &mut wgpu::RenderPass<'_>, range: std::ops::Range<u32>| {
                if range.start >= range.end {
                    return;
                }
                pass.set_pipeline(&self.ui_pipeline);
                pass.set_bind_group(0, &self.ui_bind_group, &[]);
                pass.set_vertex_buffer(0, self.quad_buffer.slice(..));
                if segments.is_empty() {
                    pass.draw(0..6, range);
                    return;
                }
                // One draw per view, each inside its own rectangle: the quads before
                // the first view's start have the whole viewport.
                let mut from = range.start;
                while from < range.end {
                    let seen = segments.partition_point(|&(at, _)| at <= from);
                    let rect = seen.checked_sub(1).map_or(whole, |i| segments[i].1);
                    let to = segments
                        .get(seen)
                        .map_or(range.end, |&(at, _)| at.min(range.end));
                    if rect[2] > 0 && rect[3] > 0 {
                        let [x, y, width, height] = oag_gpu::fit::scissor(rect);
                        pass.set_scissor_rect(x, y, width, height);
                        pass.draw(0..6, from..to);
                    }
                    from = to;
                }
            };
            for &(at, cut) in &cuts {
                draw_quads(&mut pass, drawn..at);
                drawn = at;
                match (cut, &self.video, &self.fury, &fury_at) {
                    (backdrop::Cut::Video, Some(video), ..) => {
                        pass.set_pipeline(&video.pipeline);
                        pass.set_bind_group(0, &video.bind_group, &[]);
                        pass.draw(0..6, 0..1);
                    }
                    (backdrop::Cut::FlyBy, ..) => {
                        if let Some((video, _)) = &self.fly_by {
                            pass.set_pipeline(&video.pipeline);
                            pass.set_bind_group(0, &video.bind_group, &[]);
                            pass.draw(0..6, 0..1);
                        }
                    }
                    (backdrop::Cut::Fury, _, Some(fury), Some(_)) => {
                        fury.composite(&mut pass);
                    }
                    (backdrop::Cut::Scene, ..) => {
                        if let Some(scene) = &self.scene {
                            scene.composite(&mut pass);
                        }
                    }
                    _ => {}
                }
            }
            // A picture last in the list - `Show Logo`'s movie with nothing over
            // it - is drawn by the loop above, not skipped by a cut at `total`.
            draw_quads(&mut pass, drawn..total);
        };
        // The glow reads and writes the target's own pixels: the layout's, or a packed 3D
        // eye's share of them.
        let fitted = oag_gpu::fit::viewport(viewport);
        let size = (fitted.2 as u32, fitted.3 as u32);
        let picture = {
            let laid_out = (viewport.2 as u32, viewport.3 as u32);
            let (at, of) = picture_rect(laid_out, self.space.display_aspect);
            let (x, y, width, height) =
                oag_gpu::fit::viewport((at.0, at.1, of.0 as f32, of.1 as f32));
            (
                (x.floor(), y.floor()),
                ((width as u32).max(1), (height as u32).max(1)),
            )
        };
        if glowing && let Some(glow) = self.glow.as_mut() {
            let scratch = glow.scratch(device, self.target_format, size).clone();
            record(
                encoder,
                &scratch,
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                (0.0, 0.0, viewport.2, viewport.3),
            );
            glow.stamp(
                encoder,
                &self.ui_bind_group,
                &self.quad_buffer,
                normal..self.quads.len() as u32,
            );
            let frame = oag_post::bloom::Frame {
                scene: &scratch,
                size,
                origin: (0.0, 0.0),
                viewport: size,
            };
            if let Some(ps2) = &glow.ps2 {
                ps2.set_centred(self.glow_offset == oag_display::display::GlowOffset::Centred);
            }
            match glow.ps2.as_ref().filter(|_| ps2_mask) {
                // The PS2's composite is a fraction of the picture, so the chain reads and
                // writes the letterboxed picture, not the bars around it.
                Some(ps2) => ps2.prepare(
                    device,
                    queue,
                    encoder,
                    oag_post::bloom::Frame {
                        origin: picture.0,
                        viewport: picture.1,
                        ..frame
                    },
                ),
                None => glow.bloom.prepare(device, queue, encoder, frame),
            }
        }
        record(encoder, view, load, viewport);
        if glowing && let Some(glow) = self.glow.as_ref() {
            let origin = (fitted.0, fitted.1);
            match glow.ps2.as_ref().filter(|_| ps2_mask) {
                Some(ps2) => {
                    let at = (origin.0 + picture.0.0, origin.1 + picture.0.1);
                    ps2.composite(encoder, view, at, picture.1);
                }
                None => glow.bloom.composite(encoder, view, origin, size),
            }
        }
    }
}

/// Where the screen's picture sits inside a `size` viewport: its top-left corner and its size, in
/// pixels, as `letterbox_in` fits a display of `display_aspect` into it.
#[must_use]
fn picture_rect(size: (u32, u32), display_aspect: f32) -> ((f32, f32), (u32, u32)) {
    let [sx, sy] = letterbox_in(size, display_aspect);
    let picture = (
        ((size.0 as f32 * sx).round() as u32).clamp(1, size.0.max(1)),
        ((size.1 as f32 * sy).round() as u32).clamp(1, size.1.max(1)),
    );
    let origin = (
        size.0.saturating_sub(picture.0) as f32 / 2.0,
        size.1.saturating_sub(picture.1) as f32 / 2.0,
    );
    ((origin.0.floor(), origin.1.floor()), picture)
}

/// Scale that fits 480x272 inside `target` without distorting it.
#[must_use]
pub fn letterbox(target: (u32, u32)) -> [f32; 2] {
    letterbox_in(target, SCREEN.0 / SCREEN.1)
}

/// [`letterbox`], for a screen that is not the PSP's shape.
///
/// `screen_aspect` is a **display** aspect, not a grid one - the PS2's 640x448
/// grid is shown at the PSP's own 480/272, and fitting 640/448 into the window
/// instead would squeeze the whole front end. See `oag_display::space::Space`.
#[must_use]
pub fn letterbox_in(target: (u32, u32), screen_aspect: f32) -> [f32; 2] {
    let (width, height) = (target.0.max(1) as f32, target.1.max(1) as f32);
    let target_aspect = width / height;
    if target_aspect > screen_aspect {
        [screen_aspect / target_aspect, 1.0]
    } else {
        [1.0, target_aspect / screen_aspect]
    }
}

/// A window position, in the grid a stage's `Draw`s are authored in.
///
/// [`letterbox_in`] and `ui.wesl`'s `to_clip` run backwards: `viewport` is
/// the aspect rectangle every stage draws into (`oag_display::display::viewport`,
/// in physical pixels), and `space` is the grid and display aspect the
/// stage's list is fitted with. What comes back is what a `Draw` at that
/// point would have as its `rect` origin, so a screen can hit-test a click
/// against the rects it just emitted - see `oag_ui::pointer`.
///
/// **The letterbox is undone, not only the viewport**, and that is the
/// whole reason this is a function rather than two divisions. A title whose
/// display aspect is not the viewport's is fitted inside it with bars, and a
/// click in those bars maps to a grid coordinate outside `space.size` - as it
/// should, since nothing is drawn there. `MenuStage`'s `overlay_rect` is the
/// same cancellation in the other direction.
///
/// A point outside the viewport is still mapped rather than refused: a
/// pointer that has left the picture reads as a grid coordinate off the
/// grid, and every hit test already answers `None` for one of those.
#[must_use]
pub fn to_grid(space: Space, viewport: (f32, f32, f32, f32), window: (f32, f32)) -> (f32, f32) {
    let (left, top, width, height) = viewport;
    let [scale_x, scale_y] = letterbox_in((width as u32, height as u32), space.display_aspect);
    // Physical pixel to clip space, `set_viewport`'s own mapping: `-1` at the
    // viewport's left and top edges, except that clip y runs upward.
    let clip_x = (window.0 - left) / width.max(1.0) * 2.0 - 1.0;
    let clip_y = 1.0 - (window.1 - top) / height.max(1.0) * 2.0;
    // `to_clip` multiplied by the letterbox scale last; divide it out first.
    let normalised_x = (clip_x / scale_x + 1.0) * 0.5;
    let normalised_y = (1.0 - clip_y / scale_y) * 0.5;
    (normalised_x * space.size.0, normalised_y * space.size.1)
}

/// A point of `space`'s grid as the window pixel it is drawn at: [`to_grid`] run the other way.
#[must_use]
pub fn from_grid(space: Space, viewport: (f32, f32, f32, f32), grid: (f32, f32)) -> (f32, f32) {
    let (left, top, width, height) = viewport;
    let [scale_x, scale_y] = letterbox_in((width as u32, height as u32), space.display_aspect);
    let clip_x = (grid.0 / space.size.0 * 2.0 - 1.0) * scale_x;
    let clip_y = (1.0 - grid.1 / space.size.1 * 2.0) * scale_y;
    (
        left + (clip_x + 1.0) * 0.5 * width,
        top + (1.0 - clip_y) * 0.5 * height,
    )
}

#[cfg(test)]
mod atlas_limit_tests;
#[cfg(test)]
mod fly_by_tests;
#[cfg(test)]
mod glow_tests;
#[cfg(test)]
mod magnify_tests;
#[cfg(test)]
mod prompt_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod composite_tests;

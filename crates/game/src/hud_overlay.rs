//! The HUD's GPU half: three [`crate::render::Renderer`]s and the pass that drives
//! them.
//!
//! Split out of `oag_hud` so the layout model and the draw list stay testable
//! without a GPU, which is the reason those two are separated from each other in
//! the first place. Nothing here decides anything - every widget, string and
//! colour is already resolved by the time [`Overlay::draw`] runs.

use oag_hud::safe_area::{anchor_to_craft, safe_area_frame};
use oag_hud::{Assets, Context, Frame, Layout, Placement, Readout, Span, draw_list};

/// The stretch a title's HUD is drawn with: the player's `[graphics] hud_scale`
/// for a raster HUD, plain linear for every other.
#[must_use]
pub fn stretch_for(
    art: &oag_title::HudArt,
    requested: oag_display::display::HudScale,
) -> oag_display::display::HudScale {
    if art.raster {
        requested
    } else {
        oag_display::display::HudScale::Linear
    }
}

/// `rect` slid by `slide`, then drawn at `scale` about the centre of a `size` grid
/// ([`safe_area_frame`]).
fn placed_rect(rect: [f32; 4], slide: [f32; 2], scale: f32, size: (f32, f32)) -> [f32; 4] {
    [
        (rect[0] + slide[0]) * scale + (1.0 - scale) * size.0 * 0.5,
        (rect[1] + slide[1]) * scale + (1.0 - scale) * size.1 * 0.5,
        rect[2] * scale,
        rect[3] * scale,
    ]
}

/// What `choice` does to a title's HUD in a camera view (`cockpit`: the internal one): whether
/// the HUD is drawn, and whether bent (`oag_hud::concave`). `off` hides only where the title's
/// options list it; `concave` bends on every title; `default` bends where the title's own default
/// does in that view (Pulse's, in the cockpit:
/// `docs/ghidra/functions/psp-pulse-usa/hud-game-options.md`).
#[must_use]
pub fn dynamic_hud(
    art: &oag_title::HudArt,
    choice: oag_display::display::DynamicHud,
    cockpit: bool,
) -> (bool, bool) {
    let list = art.dynamic_hud.as_ref().map(|list| list.value);
    let shown = list.is_none() || choice.shows_hud();
    let default_bends = list.is_some_and(|list| list.default_bends_in_cockpit) && cockpit;
    (shown, shown && choice.bends(default_bends))
}

/// One view of a split screen: the layout it draws from, the slot's readout and
/// where the HUD goes.
#[derive(Debug)]
pub struct ViewDraw<'a> {
    /// Where a split-HUD file's piece is pinned, from its view's middle in grid units; zero
    /// for every other draw. HUD WIDTH and HUD HEIGHT scale it.
    pub pinned: [f32; 2],
    /// Whose view this draws, the index into the screen's views.
    pub slot: usize,
    /// The view's own context: the whole-screen layout, or the title's authored
    /// layout for this player.
    pub cx: Context<'a>,
    /// What the view's slot reads.
    pub readout: Readout,
    /// Where the layout goes in the screen's grid.
    pub placement: Placement,
    /// Where the reticle goes, when it is not where the layout goes. An authored
    /// split layout is whole-screen and the reticle is view-relative, so it moves
    /// by the view's own offset. `None` draws it with the rest.
    pub sight: Option<Placement>,
    /// Draw only the reticle, with [`Self::sight`]'s placement. A split-HUD file
    /// places each group of widgets on its own, so the reticle, which is not a
    /// widget of any group, is one more draw of the view's own.
    pub sight_only: bool,
    /// Draw only the slot's `hud-text` and `hud-icon` items, anchored in this grid
    /// (`oag_hud::ext_draws`).
    pub items: Option<(f32, f32)>,
}

/// The draw list of a split screen: each view's HUD from its own `Readout`, moved
/// to its [`Placement`], in one [`Frame`]. GPU-free, so a test can ask what every
/// view shows.
#[must_use]
pub fn views_frame(views: &[ViewDraw<'_>]) -> Frame {
    let mut frame = Frame::default();
    for view in views {
        let sight_draws =
            |sight: &oag_race::sight::Sight, at: &Placement| -> Vec<oag_ui::frontend::Draw> {
                oag_hud::sight_draws(&view.cx, sight)
                    .iter()
                    .filter_map(|draw| oag_hud::place(draw, at))
                    .collect()
            };
        if view.items.is_none() && !view.readout.player_tags.is_empty() {
            // The tags were projected into the reticle's grid, so they go where the reticle goes.
            let at = view.sight.as_ref().unwrap_or(&view.placement);
            let mut mine = Frame::default();
            oag_hud::player_tags::append(&mut mine, &view.cx, &view.readout);
            let mut mine = mine.into_placed(at);
            mine.spans.clear();
            mine.spans.push(Span {
                clip: at.clip,
                start: [0; 5],
            });
            frame.extend(mine);
        }
        if let Some(grid) = view.items {
            let mut mine = Frame::default();
            oag_hud::ext_draws::append(&mut mine, &view.cx, &view.readout.ext, grid);
            let mut mine = mine.into_placed(&view.placement);
            mine.spans.clear();
            mine.spans.push(Span {
                clip: view.placement.clip,
                start: [0; 5],
            });
            frame.extend(mine);
            continue;
        }
        if view.sight_only {
            let mut mine = Frame::default();
            if let (Some(sight), Some(at)) = (&view.readout.sight, &view.sight) {
                mine.sprites = sight_draws(sight, at);
            }
            mine.spans.push(Span {
                clip: view.placement.clip,
                start: [0; 5],
            });
            frame.extend(mine);
            continue;
        }
        let Some(sight_at) = &view.sight else {
            frame.extend(draw_list(&view.cx, &view.readout).into_placed(&view.placement));
            continue;
        };
        let mut mine =
            oag_hud::draw_list_without_sight(&view.cx, &view.readout).into_placed(&view.placement);
        if let Some(sight) = &view.readout.sight {
            mine.sprites.extend(sight_draws(sight, sight_at));
        }
        frame.extend(mine);
    }
    frame
}

/// The draw list of a lone view: the HUD (the look-back frame while it looks back) and the
/// name tags over it. A split's views are [`views_frame`]'s.
#[must_use]
pub fn lone_frame(cx: &Context<'_>, readout: &Readout) -> Frame {
    with_tags(draw_list(cx, readout), cx, readout)
}

fn with_tags(mut frame: Frame, cx: &Context<'_>, readout: &Readout) -> Frame {
    oag_hud::player_tags::append(&mut frame, cx, readout);
    frame
}

/// The HUD's three renderers and the data they draw.
///
/// # Why two renderers
///
/// [`crate::render::Renderer`] binds exactly one font atlas into an immutable
/// bind group and picks its sampler filter once from `Atlas::is_real`. The HUD
/// uses two fonts - `HUD` for values and `HUDSmall` for captions - so it needs two
/// of them and two passes. The alternative, a second atlas binding plus a third
/// `mode` value in `ui.wesl`, touches the bind group every existing screen depends
/// on; two renderers touch nothing. See `docs/ui/hud.md`.
///
/// Both are built with `video: None`. A video pipeline that is built and never
/// filled draws a **green** rectangle rather than nothing, the planes being zeroed
/// rather than absent - see `crate::render`.
pub struct Overlay {
    /// How opaque the whole HUD is drawn. See [`Self::set_alpha`].
    alpha: f32,
    /// [`Self::authored`] with its widgets moved to the edges of the screen drawn last.
    layout: Layout,
    authored: Layout,
    anchors: oag_hud::anchor::Anchors,
    /// How far, `[across, down]` in grid units, [`Self::layout`]'s widgets have moved.
    margin: [f32; 2],
    /// Whether the race draws its list of craft ([`lists_craft`]), and what [`Self::margin`]
    /// was laid out for.
    listed: bool,
    fitted_listed: bool,
    /// The player's HUD WIDTH and HUD HEIGHT.
    span: oag_hud::anchor::Span,
    /// The margins of the screen drawn last, `[across, down]` in grid units, for the warp.
    screen: [f32; 2],
    strings: oag_ui::language::StringTable,
    /// Every texture the layout names, packed into one sheet. Held rather than
    /// reduced to one origin, because a layout may name six - see
    /// [`Assets::sheet`].
    sheet: oag_hud::sprite::Sheet,
    art: &'static oag_title::HudArt,
    /// The countdown word the last draw put in its frame.
    count_drawn: Option<String>,
    /// The name on the ghost row the last draw was given.
    ghost_drawn: Option<String>,
    /// The width of the start's typed word at scale 1, so its glyphs appear in
    /// place.
    typed_width: Option<f32>,
    hud_line_height: f32,
    small_line_height: f32,
    default_line_height: f32,
    skin_line_height: f32,
    /// The skin's face, for the widths a retro skin chains its widgets by.
    skin_atlas: oag_ui::font::Atlas,
    template_digit: Option<oag_hud::TemplateDigit>,
    /// The grid the layout is authored in - `Assets::space`, kept so the
    /// frame loop can hand a screen filter the title's own row count on the
    /// `--race` route, which has no menu shell to read it from.
    space: oag_display::space::Space,
    /// Draws the values, in `PulseHud.fnt`.
    values: crate::render::Renderer,
    /// Draws the captions, in `small.fnt`.
    captions: crate::render::Renderer,
    /// Draws the per-craft rows, in the `Default` face.
    rows: crate::render::Renderer,
    /// Draws the retro skins' own face (`2097HUD`, `wo3HUD`).
    skin: crate::render::Renderer,
    /// The authored split layouts, [`Assets::split`].
    split: Option<oag_hud::SplitAssets>,
    split_columns: Option<oag_hud::SplitAssets>,
    split_hud: Option<oag_hud::split_hud::SplitHudAssets>,
    /// The split views' layouts moved to their views' edges, for the screen last drawn.
    split_fit: Option<edges::SplitFit>,
    /// The player-tag face, [`Assets::tag_label`].
    tag_label: Option<oag_hud::Label>,
    /// The whole HUD's scale about the screen's centre, [`oag_title::HudArt::safe_area`] at the
    /// player's value; `1.0` for a title with no such option.
    safe_area_scale: f32,
    /// Whether the HUD is drawn: `false` under Pulse's `Dynamic HUD` set to off
    /// ([`Self::set_dynamic_hud`]). The resume countdown is the host's own and still draws.
    hud_shown: bool,
    /// The race was loaded with `HUD STYLE` off ([`Assets::hidden`]); wins over
    /// [`Self::set_dynamic_hud`].
    style_off: bool,
    /// Whether the song-name marquee is left out of the HUD: under a pause screen, where the disc's
    /// widgets for it belong to `InGame` and the pause screens are siblings of that screen
    /// (`docs/ui/pause-menu.md`, "Pure").
    song_line_held: bool,
    /// Whether the HUD is drawn bent by the `Dynamic HUD` warp ([`Self::set_dynamic_hud`],
    /// `oag_hud::concave`).
    bent: bool,
    /// The mods' vector icons, kept so they are rasterised again when the HUD's pixel size
    /// changes (a resize, another HUD scale, a window of another shape).
    vector: Option<Retarget>,
}

/// Rasterises a race's vector icons again, off the frame loop, for the pixels per layout unit
/// the HUD is now drawn at.
struct Retarget {
    icons: Vec<oag_hud::svg::VectorIcon>,
    /// The sheet before any vector icon was put in it.
    base: oag_hud::sprite::Sheet,
    layout: Layout,
    art: &'static oag_title::HudArt,
    /// Pixels per layout unit the sheet in use was rasterised at.
    density: f32,
    pending: Option<(f32, oag_thread::Task<oag_hud::sprite::Sheet>)>,
    /// The size the last draw asked for. A change is acted on only when the next draw asks
    /// for the same, so windows of different sizes drawing through one overlay in turn never
    /// start a raster each frame.
    asked: f32,
}

impl std::fmt::Debug for Overlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay")
            .field("widgets", &self.layout.widget_count())
            .field("strings", &self.strings.len())
            .field("textures", &self.sheet.len())
            .finish()
    }
}

/// Whether `readout`'s race draws a list of craft down the screen: an Eliminator's kill or
/// score rows, or Zone Battle's.
fn lists_craft(readout: &Readout) -> bool {
    !readout.kill_tags.is_empty() || readout.kill_target > 0 || readout.zone_battle.is_some()
}

impl Overlay {
    /// Builds the two renderers, or `None` when there is no layout to draw.
    ///
    /// # Errors
    ///
    /// Propagates pipeline creation.
    ///
    /// `hud_scale` is `[graphics] hud_scale`, which only a title whose HUD is
    /// raster art ([`oag_title::HudArt::raster`]) obeys.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        assets: &Assets,
        hud_scale: oag_display::display::HudScale,
    ) -> anyhow::Result<Option<Self>> {
        let Some(layout) = assets.layout.clone() else {
            return Ok(None);
        };

        let mut values = crate::render::Renderer::new(
            device,
            queue,
            format,
            None,
            assets.font.clone(),
            &assets.sheet,
        )?;
        // The layout's own grid, on both renderers. A `Renderer` starts at
        // `Space::PSP` and every widget rect here is in the *source's* space -
        // see `Assets::space`, which is where the HD case is written down.
        values.set_space(assets.space);
        // The captions renderer never draws a sprite, but it binds the sheet
        // anyway: `Renderer::new` takes one unconditionally, and a second copy of
        // a 256x256 atlas is cheaper than making the parameter optional.
        let mut captions = crate::render::Renderer::new(
            device,
            queue,
            format,
            None,
            assets.small_font.clone(),
            &assets.sheet,
        )?;
        captions.set_space(assets.space);
        let mut rows = crate::render::Renderer::new(
            device,
            queue,
            format,
            None,
            assets.default_font.clone(),
            &assets.sheet,
        )?;
        rows.set_space(assets.space);
        let mut skin = crate::render::Renderer::new(
            device,
            queue,
            format,
            None,
            assets.skin_font.clone(),
            &assets.sheet,
        )?;
        skin.set_space(assets.space);
        // The player's stretch, for a title whose HUD is raster art; every
        // other HUD keeps the linear draw it was made for.
        let stretch = stretch_for(assets.art, hud_scale);
        for renderer in [&mut values, &mut captions, &mut rows, &mut skin] {
            renderer.set_hud_scale(device, stretch);
            renderer.set_hud_text(assets.art);
        }

        Ok(Some(Self {
            alpha: 1.0,
            hud_line_height: assets.font.line_height,
            small_line_height: assets.small_font.line_height,
            default_line_height: assets.default_font.line_height,
            skin_line_height: assets.skin_font.line_height,
            skin_atlas: assets.skin_font.clone(),
            template_digit: oag_hud::TemplateDigit::of(&assets.font),
            sheet: assets.sheet.clone(),
            art: assets.art,
            count_drawn: None,
            ghost_drawn: None,
            typed_width: match assets.art.start_countdown {
                Some(oag_title::hud::StartCountdown::Rings(art)) => assets
                    .strings
                    .get(art.ready_string)
                    .map(|word| oag_ui::font::measure(&assets.font, word)),
                _ => None,
            },
            strings: assets.strings.clone(),
            space: assets.space,
            authored: layout.clone(),
            anchors: assets.anchors.clone(),
            margin: [0.0; 2],
            listed: false,
            fitted_listed: false,
            span: oag_hud::anchor::Span::default(),
            screen: [0.0; 2],
            split_fit: None,
            layout,
            values,
            captions,
            rows,
            skin,
            split: assets.split.clone(),
            split_columns: assets.split_columns.clone(),
            split_hud: assets.split_hud.clone(),
            tag_label: assets.tag_label.clone(),
            safe_area_scale: assets.art.safe_area_scale(None),
            hud_shown: !assets.hidden,
            style_off: assets.hidden,
            song_line_held: false,
            bent: false,
            vector: assets
                .layout
                .as_ref()
                .filter(|_| !assets.vector_icons.is_empty())
                .map(|layout| Retarget {
                    icons: assets.vector_icons.clone(),
                    base: assets
                        .vector_base
                        .clone()
                        .unwrap_or_else(|| assets.sheet.clone()),
                    layout: layout.clone(),
                    art: assets.art,
                    density: assets
                        .vector_icons
                        .first()
                        .and_then(|icon| assets.sheet.texel_density(&icon.src))
                        .unwrap_or(0.0),
                    pending: None,
                    asked: 0.0,
                }),
        }))
    }

    /// Draws the text of a title with whole-pixel text (`HudArt::whole_pixel_text`) `rows` pixels lower
    /// than its rule says, `0` being the rule. **For the compare pairs only, never play**: the original's
    /// text row alternates between two adjacent rows (`docs/formats/2048-hud.md`, "The original's text row
    /// alternates 13 and 14"), and a pair whose reference caught the lower one is compared against that
    /// phase. Idempotent; no effect on a title without whole-pixel text.
    pub fn set_text_rows_down(&mut self, rows: u8) {
        let top = self
            .art
            .whole_pixel_text
            .map(|text| text.value.top_texels.saturating_sub(rows));
        for renderer in [
            &mut self.values,
            &mut self.captions,
            &mut self.rows,
            &mut self.skin,
        ] {
            renderer.set_whole_pixel_text(top);
        }
    }

    /// Leaves the song-name marquee out (`true`) or draws it again.
    pub fn hold_song_line(&mut self, held: bool) {
        self.song_line_held = held;
    }

    /// Fades everything the next [`Self::draw`] paints.
    pub fn set_alpha(&mut self, alpha: f32) {
        self.alpha = alpha;
    }

    /// The player's `[display] dynamic_hud` in the camera view in use (`cockpit`: the internal
    /// view). `off` draws no HUD and no song marquee, and only on a title whose options list it
    /// ([`oag_title::HudArt::dynamic_hud`]); `concave` bends the HUD on every title; `default`
    /// bends it where the title's own default does (Pulse: in the cockpit view). Idempotent, so
    /// the frame loop sets it every frame and both the menu row and a camera change apply live.
    pub fn set_dynamic_hud(&mut self, choice: oag_display::display::DynamicHud, cockpit: bool) {
        let (shown, bent) = dynamic_hud(self.art, choice, cockpit);
        self.hud_shown = shown && !self.style_off;
        self.bent = bent && !self.style_off;
    }

    /// Whether the HUD is drawn bent, [`Self::set_dynamic_hud`].
    #[must_use]
    pub fn bent(&self) -> bool {
        self.bent
    }

    /// The player's `[graphics] hud_safe_area` (`None`: the title's own default). A title with
    /// no `Safe Area Setting` keeps its HUD at full size whatever this says.
    #[must_use]
    pub fn with_safe_area(mut self, percent: Option<u8>) -> Self {
        self.set_safe_area(percent);
        self
    }

    /// Lays the HUD out by `art` in place of the race's own, its text rules included.
    pub fn set_art(&mut self, art: &'static oag_title::HudArt) {
        self.art = art;
        for renderer in [
            &mut self.values,
            &mut self.captions,
            &mut self.rows,
            &mut self.skin,
        ] {
            renderer.set_hud_text(art);
        }
    }

    /// [`Self::with_safe_area`] on a built overlay. Idempotent, so the frame loop sets it every
    /// frame and a race resumed from the pause menu's OPTIONS takes the SCREEN SIZE row at once.
    pub fn set_safe_area(&mut self, percent: Option<u8>) {
        self.safe_area_scale = self.art.safe_area_scale(percent);
    }

    /// The player's HUD WIDTH and HUD HEIGHT on a built overlay, applied by the next draw.
    pub fn set_span(&mut self, span: oag_hud::anchor::Span) {
        self.span = span;
    }

    /// The SCREEN SIZE, HUD WIDTH and HUD HEIGHT rows on a new overlay.
    #[must_use]
    pub fn with_rows(mut self, rows: crate::settings::HudRows) -> Self {
        self.set_safe_area(rows.safe_area);
        self.set_span(rows.span);
        self
    }

    /// How far the `Dynamic HUD` warp moves the middle column, on this title's grid.
    fn warp_amplitude(&self) -> f32 {
        oag_hud::concave::amplitude_for(self.art.dynamic_hud.is_some(), self.space.size.1)
    }

    /// The placement [`Self::safe_area`] applies, or `None` at full size.
    fn safe_area_placement(&self) -> Option<Placement> {
        let scale = self.safe_area_scale;
        let size = self.space.size;
        ((scale - 1.0).abs() >= f32::EPSILON).then_some(Placement {
            scale,
            offset: [(1.0 - scale) * size.0 * 0.5, (1.0 - scale) * size.1 * 0.5],
            clip: [-1.0e9, -1.0e9, 2.0e9, 2.0e9],
        })
    }

    /// `frame` drawn at [`Self::safe_area_scale`] about the centre of the layout's grid.
    fn safe_area(&self, frame: Frame) -> Frame {
        safe_area_frame(frame, self.safe_area_scale, self.space.size)
    }

    /// `rect` (`[x, y, width, height]` of the layout's grid) where the drawn lean's sway
    /// ([`oag_hud::sway`]) and the safe area put it: a model of the HUD is a widget of the
    /// screen the sway moves, like every sprite.
    #[must_use]
    pub fn place_rect(&self, rect: [f32; 4], lean_follower: f32) -> [f32; 4] {
        let [dx, dy] = self.edge_shift(rect).offset;
        let rect = [rect[0] + dx, rect[1] + dy, rect[2], rect[3]];
        let slide = oag_hud::sway::offset(self.art, lean_follower);
        placed_rect(rect, slide, self.safe_area_scale, self.space.size)
    }

    /// The grid this HUD is authored in: the title's own, per `Assets::space`.
    #[must_use]
    pub fn space(&self) -> oag_display::space::Space {
        self.space
    }

    /// The title's authored split-screen layouts, when this race has them.
    #[must_use]
    pub fn split(&self) -> Option<&oag_hud::SplitAssets> {
        self.split.as_ref()
    }

    /// How this title draws a resume countdown. See
    /// [`oag_title::hud::ResumeCountdown`].
    #[must_use]
    pub fn resume_countdown(&self) -> oag_title::hud::ResumeCountdown {
        self.art.resume_countdown
    }

    /// The countdown word the last draw put on screen.
    #[must_use]
    pub fn count_drawn(&self) -> Option<&str> {
        self.count_drawn.as_deref()
    }

    /// The name on the ghost row the last draw was given; `None` with no ghost.
    pub fn ghost_drawn(&self) -> Option<&str> {
        self.ghost_drawn.as_deref()
    }

    /// What a start with no gantry shows here. See
    /// [`oag_title::HudArt::start_countdown`].
    #[must_use]
    pub fn start_countdown(&self) -> Option<oag_title::hud::StartCountdown> {
        self.art.start_countdown
    }

    /// Keeps the vector icons at the pixel size the HUD is drawn at in `viewport`: when it
    /// differs from the size they were rasterised at, they are rasterised again on another
    /// thread and the sheet swapped in the frame the work finishes. Until then the icon is
    /// drawn from the old raster, as a PNG would be.
    fn retarget(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        viewport: (f32, f32, f32, f32),
    ) {
        let Some(vector) = self.vector.as_mut() else {
            return;
        };
        if let Some((density, task)) = vector.pending.as_mut() {
            if !task.is_finished() {
                return;
            }
            let density = *density;
            let finished = vector.pending.take().and_then(|(_, mut task)| task.join());
            if let Some(Ok(sheet)) = finished {
                self.sheet = sheet;
                vector.density = density;
                for renderer in [
                    &mut self.values,
                    &mut self.captions,
                    &mut self.rows,
                    &mut self.skin,
                ] {
                    renderer.set_sprites(device, queue, &self.sheet);
                }
            }
        }
        let wanted =
            crate::render::hud_pixels_per_grid(self.space, viewport) * self.safe_area_scale;
        let same = |a: f32, b: f32| (a - b).abs() <= b * 0.005;
        if wanted <= 0.0 || same(wanted, vector.density) {
            vector.asked = 0.0;
            return;
        }
        if !same(wanted, vector.asked) {
            vector.asked = wanted;
            return;
        }
        let (icons, base, layout, art) = (
            vector.icons.clone(),
            vector.base.clone(),
            vector.layout.clone(),
            vector.art,
        );
        vector.pending = Some((
            wanted,
            oag_thread::Task::spawn("hud-vector-icons", move || {
                oag_hud::svg::place(&base, &layout, art, &icons, wanted, &mut Vec::new())
            }),
        ));
    }

    /// Texels per layout unit the first vector icon of the sheet in use was rasterised at.
    #[must_use]
    pub fn vector_density(&self) -> Option<f32> {
        let icon = self.vector.as_ref()?.icons.first()?;
        self.sheet.texel_density(&icon.src)
    }

    /// The context [`draw_list`] takes.
    #[must_use]
    pub fn context(&self) -> Context<'_> {
        Context {
            layout: &self.layout,
            strings: &self.strings,
            sheet: &self.sheet,
            art: self.art,
            hud_line_height: self.hud_line_height,
            small_line_height: self.small_line_height,
            default_line_height: self.default_line_height,
            skin_line_height: self.skin_line_height,
            skin_atlas: Some(&self.skin_atlas),
            template_digit: self.template_digit,
            default_border: self.layout.default_border(),
            tag_label: self.tag_label.as_ref(),
        }
    }

    /// Draws the HUD **over** whatever is already in `view`.
    ///
    /// Up to three passes, all `LoadOp::Load`: sprites and values through the
    /// `HUD` renderer, captions through the `HUDSmall` one, then per-craft rows
    /// through the `Default` one. The sprites go with the
    /// values because they share a renderer and the sprite sheet is bound in both.
    ///
    /// `countdown` is the word of a resume countdown drawn as text
    /// ([`crate::hud_views::countdown_frame`]), put in the same frame as the HUD:
    /// the renderers write their buffers with `queue.write_buffer`, so a second
    /// pass in this encoder would overwrite the HUD's own text.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        readout: &Readout,
        countdown: Option<crate::hud_views::HudCount<'_>>,
        viewport: (f32, f32, f32, f32),
    ) -> Vec<oag_hud::boost_smear::GlowStamp> {
        self.listed = lists_craft(readout);
        self.fit(viewport);
        self.retarget(device, queue, viewport);
        self.count_drawn = None;
        self.ghost_drawn = readout.ghost.as_ref().map(|ghost| ghost.name.clone());
        oag_gpu::perfprobe::mark("hud-readout");
        let (mut frame, mut flat) = self.build_frame(readout, countdown, viewport);
        if self.alpha < 1.0 {
            for list in [
                &mut frame.sprites,
                &mut frame.hud_text,
                &mut frame.small_text,
                &mut frame.default_text,
                &mut frame.skin_text,
                &mut flat,
            ] {
                list.iter_mut().for_each(|draw| draw.fade(self.alpha));
            }
        }
        let mut glow = frame.glow.clone();
        if self.bent {
            // The stamp chain reads the HUD's pixels inside a rectangle, so a bent bar's stamp
            // follows it column by column.
            let size = self.space.size;
            let amplitude = self.warp_amplitude();
            let [mx, my] = self.screen_margin();
            let screen = (size.0 + 2.0 * mx, size.1 + 2.0 * my);
            glow =
                glow.iter()
                    .flat_map(|stamp| {
                        let [x, y, w, h] = stamp.rect;
                        oag_hud::concave::bent_columns([x + mx, y + my, w, h], screen, amplitude)
                            .map(|[x, y, w, h]| oag_hud::boost_smear::GlowStamp {
                                rect: [x - mx, y - my, w, h],
                                ..*stamp
                            })
                    })
                    .collect();
        }
        oag_gpu::perfprobe::mark("hud-frame");
        // The warp is the HUD's own; the look-back frame sits over craft and stays flat.
        let bent = (self.bent && !readout.hud_bare).then_some(flat);
        self.paint(device, queue, encoder, view, frame, viewport, bent);
        oag_gpu::perfprobe::mark("hud-paint");
        glow
    }

    /// What [`Self::draw`] paints: the HUD, the countdown and the song marquee, and the draws
    /// a bent HUD keeps flat over it.
    fn build_frame(
        &mut self,
        readout: &Readout,
        countdown: Option<crate::hud_views::HudCount<'_>>,
        viewport: (f32, f32, f32, f32),
    ) -> (Frame, Vec<oag_ui::frontend::Draw>) {
        let mut flat = Vec::new();
        let bend =
            (self.bent && !readout.hud_bare).then(|| (self.warp_amplitude(), self.screen_margin()));
        let readout = &*anchor_to_craft(readout, self.safe_area_scale, self.space, bend);
        let mut frame = if self.hud_shown {
            let cx = self.context();
            // The reticle is a model in the original and the warp never reaches it, so a bent
            // HUD draws it after the rest, flat.
            let mut list = if self.bent {
                if let Some(sight) = readout.sight.as_ref() {
                    let at = self.safe_area_placement();
                    flat = oag_hud::sight_draws(&cx, sight)
                        .iter()
                        .filter_map(|draw| match &at {
                            Some(at) => oag_hud::place(draw, at),
                            None => Some(draw.clone()),
                        })
                        .collect();
                }
                with_tags(oag_hud::draw_list_without_sight(&cx, readout), &cx, readout)
            } else {
                lone_frame(&cx, readout)
            };
            edges::append_items(&mut list, &cx, &readout.ext, self.space.size, self.margin);
            self.safe_area(list)
        } else {
            Frame::default()
        };
        if let Some(count) = countdown {
            frame.extend(crate::hud_views::countdown_frame(
                &self.context(),
                count,
                self.typed_width,
                1,
                oag_render::viewport::Cut::default(),
                viewport,
                self.space,
            ));
            self.count_drawn = count.text(&self.strings);
        }
        if let Some(marquee) = readout
            .now_playing
            .as_ref()
            .filter(|_| self.hud_shown && !self.song_line_held)
        {
            // A display with no bar of its own is hung by its first line instead.
            let hung = match marquee.lines.first() {
                Some(line) if marquee.bar[3] <= 0.0 => [marquee.x, line.y, 0.0, 0.0],
                _ => marquee.bar,
            };
            let marquee = marquee.placed(&self.edge_shift(hung));
            let at = self.safe_area_placement();
            let marquee = at.map_or_else(|| marquee.clone(), |at| marquee.placed(&at));
            oag_hud::now_playing::append(
                &mut frame,
                &marquee,
                self.layout.default_border(),
                &self.sheet,
            );
        }
        (frame, flat)
    }

    /// Draws one HUD per split-screen view, `readouts[i]` into view `i` - see
    /// [`crate::hud_views::view_draws`] for where each goes - **in the passes one
    /// HUD takes**.
    ///
    /// One list for the whole screen rather than a draw per view: the renderers
    /// write their uniform and quad buffers with `queue.write_buffer`, which
    /// lands before the submission's commands, so two draws recorded into one
    /// encoder would both show the last one's numbers. See
    /// `oag_raceplay::Scene::render_viewports` for the same trap in the scene.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_views(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        readouts: Vec<Readout>,
        countdown: Option<crate::hud_views::HudCount<'_>>,
        cut: oag_render::viewport::Cut,
        viewport: (f32, f32, f32, f32),
    ) -> Vec<oag_hud::boost_smear::GlowStamp> {
        oag_gpu::perfprobe::mark("hud-readout");
        let count = readouts.len();
        self.listed = readouts.first().is_some_and(lists_craft);
        self.fit_views(count, cut, viewport);
        self.retarget(device, queue, viewport);
        self.count_drawn = None;
        let mut frame = if self.hud_shown {
            let mut views = crate::hud_views::view_draws(
                self.context(),
                self.split.as_ref(),
                self.split_columns.as_ref(),
                self.split_hud.as_ref(),
                readouts,
                cut,
                viewport,
                self.space,
            );
            self.move_views(&mut views, viewport);
            views_frame(&views)
        } else {
            Frame::default()
        };
        if let Some(word) = countdown.filter(|_| count > 0) {
            frame.extend(crate::hud_views::countdown_frame(
                &self.context(),
                word,
                self.typed_width,
                count,
                cut,
                viewport,
                self.space,
            ));
            self.count_drawn = word.text(&self.strings);
        }
        let glow = frame.glow.clone();
        oag_gpu::perfprobe::mark("hud-frame");
        // A split screen draws flat: Pulse's warp is on a whole-screen HUD.
        self.paint(device, queue, encoder, view, frame, viewport, None);
        oag_gpu::perfprobe::mark("hud-paint");
        glow
    }

    /// `bent` is `Some` for a HUD the `Dynamic HUD` warp bends, holding the draws that stay
    /// flat over it (the reticle).
    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        frame: Frame,
        viewport: (f32, f32, f32, f32),
        bent: Option<Vec<oag_ui::frontend::Draw>>,
    ) {
        if frame.is_empty() && bent.as_ref().is_none_or(Vec::is_empty) {
            return;
        }
        let amplitude = self.warp_amplitude();
        let screen_margin = self.screen_margin();
        let warp = |columns: Vec<[f32; 4]>, until: usize| {
            bent.is_some().then_some(crate::render::Warp {
                margin: screen_margin,
                columns,
                until,
                amplitude,
            })
        };

        // One scissor per view of a split screen, from where its draws start.
        let clip = |at: usize, grid: [f32; 4]| {
            (
                at,
                crate::hud_views::scissor_rect(grid, viewport, self.space),
            )
        };
        let sprite_count = frame.sprites.len();
        let scissors = |pick: &dyn Fn(&Span) -> usize, base: usize| -> Vec<(usize, [u32; 4])> {
            frame
                .spans
                .iter()
                .map(|span| clip(base + pick(span), span.clip))
                .collect()
        };
        let values = scissors(&|span| span.start[1], sprite_count);
        let mut starts = scissors(&|span| span.start[0], 0);
        starts.extend(values);
        let captions = scissors(&|span| span.start[2], 0);
        let rows = scissors(&|span| span.start[3], 0);
        let skin = scissors(&|span| span.start[4], 0);

        // Sprites first so text sits over the bars, and both in one pass because
        // one renderer holds both the sheet and the value font.
        let mut first = frame.sprites;
        first.extend(frame.hud_text);
        let until = first.len();
        let all = usize::MAX;
        self.values.set_warp(warp(frame.columns, until));
        first.extend(bent.clone().unwrap_or_default());
        self.captions.set_warp(warp(Vec::new(), all));
        self.rows.set_warp(warp(Vec::new(), all));
        self.skin.set_warp(warp(Vec::new(), all));
        if !first.is_empty() {
            self.values.set_scissors(starts);
            self.values
                .overlay(device, queue, encoder, view, &first, viewport);
        }
        if !frame.small_text.is_empty() {
            self.captions.set_scissors(captions);
            self.captions
                .overlay(device, queue, encoder, view, &frame.small_text, viewport);
        }
        if !frame.default_text.is_empty() {
            self.rows.set_scissors(rows);
            self.rows
                .overlay(device, queue, encoder, view, &frame.default_text, viewport);
        }
        if !frame.skin_text.is_empty() {
            self.skin.set_scissors(skin);
            self.skin
                .overlay(device, queue, encoder, view, &frame.skin_text, viewport);
        }
    }
}

mod edges;
#[cfg(test)]
mod placed_rect_tests {
    /// A HUD model slides with the drawn lean as the sprites under it do: HD's `-15` a unit,
    /// inside its 90 % safe area.
    #[test]
    fn a_model_slides_with_the_hud() {
        let hud = oag_hd::hud::ART;
        let slide = oag_hud::sway::offset(hud, 1.0);
        assert_eq!(slide, [-15.0, 0.0]);
        let at =
            |slide| super::placed_rect([100.0, 200.0, 40.0, 20.0], slide, 0.9, (1920.0, 1080.0));
        let (still, slid) = (at([0.0; 2]), at(slide));
        assert_eq!(slid[0], still[0] - 13.5);
        assert_eq!(slid[1..], still[1..]);
    }
}

#[cfg(test)]
mod pure_text_tests;

#[cfg(test)]
mod vita_2048_text_tests;

#[cfg(test)]
mod retarget_tests;

#[cfg(test)]
mod anchor_tests;

#[cfg(test)]
mod dynamic_hud_tests {
    use super::dynamic_hud;
    use oag_display::display::DynamicHud;

    /// Pulse: `FE_DEFAULT` bends in the cockpit view and nowhere else (seen live on PPSSPP),
    /// `FE_CONCAVE` everywhere, `FE_FLAT` nowhere, `FE_OFF` hides.
    #[test]
    fn pulse_bends_by_its_list_and_the_camera_view() {
        let art = &oag_pulse::TITLE.hud_art;
        assert_eq!(dynamic_hud(art, DynamicHud::Default, false), (true, false));
        assert_eq!(dynamic_hud(art, DynamicHud::Default, true), (true, true));
        assert_eq!(dynamic_hud(art, DynamicHud::Concave, false), (true, true));
        assert_eq!(dynamic_hud(art, DynamicHud::Flat, true), (true, false));
        assert_eq!(dynamic_hud(art, DynamicHud::Off, true), (false, false));
    }

    /// Every other title: `concave` bends in every view, `default` never, and an `off` saved on
    /// Pulse still draws the HUD here.
    #[test]
    fn another_title_bends_on_concave_alone() {
        for art in [&oag_hd::TITLE.hud_art, &oag_2048::TITLE.hud_art] {
            assert_eq!(dynamic_hud(art, DynamicHud::Concave, false), (true, true));
            assert_eq!(dynamic_hud(art, DynamicHud::Default, true), (true, false));
            assert_eq!(dynamic_hud(art, DynamicHud::Off, true), (true, false));
        }
    }
}

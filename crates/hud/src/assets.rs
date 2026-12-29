//! What the HUD needs off the disc, and which texture it samples.
//!
//! Split out of [`super`] so the layout model and the draw list stay free of
//! the sprite sheet, the font atlases and the string table - none of which a
//! headless test of either needs.

use super::{Label, Layout};

/// Everything the HUD needs off the disc.
///
/// Grouped rather than spread across [`crate::race::Loaded`] because it is a
/// unit: without the layout none of the rest is usable, and the whole thing
/// degrades together.
#[derive(Debug)]
pub struct Assets {
    /// The mode's parsed layout, or `None` when it could not be read.
    ///
    /// `None` means **no HUD is drawn at all**, and that is the honest outcome:
    /// the geometry is the disc's and there is nothing of ours to stand in for it.
    /// A HUD invented on the spot would be a worse failure than none, because it
    /// would look like a working HUD in the wrong place.
    pub layout: Option<Layout>,
    /// **Every** texture the layout names, packed into one sheet, keyed by the
    /// reference the layout spells rather than by the entry that was read.
    ///
    /// One entry for Pulse, up to six for HD - see [`Layout::atlas`] for the
    /// measurement and for what assuming one cost. Empty for a layout that
    /// names none: Pure's HUDs carry no `<Image>` at all.
    ///
    /// Keyed by the *reference* so [`super::sprite_draw`] can look a sprite's
    /// own `src` up directly. Which entry a reference resolves to is the
    /// loader's business: `oag_assets::Archives::read_texture`.
    pub sheet: crate::sprite::Sheet,
    /// The `HUD` font, or the built-in 5x7 set when the disc's is unreadable.
    pub font: oag_ui::font::Atlas,
    /// The `HUDSmall` font, likewise.
    pub small_font: oag_ui::font::Atlas,
    /// The `Default` font (`pulse_text.fnt` on Pulse), for the widgets that
    /// name it. Loaded only when the layout has one; otherwise it is the value
    /// face again, which nothing draws in.
    pub default_font: oag_ui::font::Atlas,
    /// The skin's own face (`2097HUD`, `wo3HUD`) when the race is in a retro `HUD Style`;
    /// the `HUD` face again otherwise, which nothing draws in.
    pub skin_font: oag_ui::font::Atlas,
    /// The language's string table, for the `IG_HUD_*` captions.
    pub strings: oag_ui::language::StringTable,
    /// The grid this layout's coordinates are in, and what it is shown as.
    ///
    /// **The source's, not the PSP's.** A HUD layout carries bare numbers and
    /// says nothing about the space they are in, so the renderer has to be told:
    /// Pulse and Pure author 480x272, the PS2 pressing 640x448, and HD 1920x1080
    /// ([hd-frontend.md](../../../docs/formats/hd-frontend.md#the-coordinate-space-is-1920x1080),
    /// confidence 90). Left at the default, HD's lap counter drew four times
    /// oversized in the middle of the picture instead of in its panel at the
    /// top-left corner - a yellow slab that reads as scenery rather than as a
    /// digit. See [`oag_display::space::Space`].
    pub space: oag_display::space::Space,
    /// How this title's HUD sprites reach the screen: which of them are up
    /// whenever the HUD is, and the one colour this build substitutes.
    ///
    /// Off [`oag_title::Title::hud_art`] rather than a `const` in this module,
    /// because all three of its rows are per-title measurements that disagree -
    /// see [`oag_title::HudArt`]. The texture row is spent by the time this
    /// exists: [`Self::sheet`] is already built.
    pub art: &'static oag_title::HudArt,
    /// The title's authored two-player split-screen layouts for this mode, read
    /// only when the race was loaded for a two-view split and the title ships
    /// them ([`oag_title::hud::SplitLayouts`]). Their textures are in
    /// [`Self::sheet`]. `None` for everything else, which draws the whole-screen
    /// [`Self::layout`] scaled into each view instead.
    pub split: Option<SplitAssets>,
    /// The same title's left-and-right family (HD's `vert_splitscreen_hud_*`,
    /// [`oag_title::hud::VerticalLayouts`]), read whenever [`Self::split`] is and the
    /// title ships one. Both are loaded because **the cut belongs to the window that draws,
    /// not to the load**: a `2h,2v` layout has a top-and-bottom window and a side-by-side
    /// one in the same race. [`Self::split_family`] picks.
    pub split_columns: Option<SplitAssets>,
    /// This race's split-HUD file, cut for its mode and view count, read only for
    /// a race of two or more views on a title that names one
    /// ([`oag_title::HudLayouts::split_layout`]). `None` for one view and for a
    /// file that is absent or refused, which is reported at load.
    pub split_hud: Option<crate::split_hud::SplitHudAssets>,
    /// Units of [`Self::space`] per unit of the grid the title's own HUD is authored in: `1.0`,
    /// or the ratio where a `HUD STYLE` skin's files are authored on another grid
    /// (`oag_title::HudSkin::grid`). What the title authors outside the skin, the song
    /// marquee, is scaled by it.
    pub grid_scale: f32,
    /// `HUD STYLE` is off: the host draws none of this HUD, the song marquee included. The
    /// countdown, which the original draws whatever the HUD option says, stays.
    pub hidden: bool,
    /// The mods' `.svg` icons of this race, rasterised into [`Self::sheet`] by
    /// [`Self::rasterise_vector_icons`].
    pub vector_icons: Vec<crate::svg::VectorIcon>,
    /// [`Self::sheet`] before any of [`Self::vector_icons`] was put in it, `None` until the first rasterisation; kept so a
    /// change of size rasterises again over the same base rather than stacking.
    pub vector_base: Option<crate::sprite::Sheet>,
    /// `PlrTag0` of the title's player-tag layout ([`oag_title::HudLayouts::player_tags`]),
    /// read only for a race of two or more people. `None` for everything else, and for a
    /// layout that is absent or refused, which is reported at load.
    pub tag_label: Option<Label>,
    /// The screen edge each widget of [`Self::layout`] hangs from, for a screen taller than
    /// [`Self::space`].
    pub anchors: crate::anchor::Anchors,
}

/// A title's own split-screen HUD for two players: one layout per player.
#[derive(Debug, Clone)]
pub struct SplitAssets {
    /// Player 0's layout, then player 1's, each authored for the whole screen
    /// and sitting in its own half of it.
    pub layouts: [Layout; 2],
    /// One view's size in the layouts' grid: the width of the screen and the
    /// half of its height a player's HUD sits in. The reticle projects into it.
    pub view: (f32, f32),
    /// How far player `i + 1`'s view sits from player `i`'s in the layouts' grid: down by
    /// one view's height for a top-and-bottom split, right by its width for a left-and-right
    /// one.
    pub step: (f32, f32),
    /// Each player's layout's edges, within its own region.
    pub anchors: [crate::anchor::Anchors; 2],
}

impl SplitAssets {
    /// Player `slot`'s view in the layouts' grid, `[x, y, width, height]`: where its layout
    /// sits in the screen it was authored for.
    #[must_use]
    pub fn region(&self, slot: usize) -> [f32; 4] {
        let n = slot as f32;
        [self.step.0 * n, self.step.1 * n, self.view.0, self.view.1]
    }
}

impl Assets {
    /// Rasterises [`Self::vector_icons`] for a screen showing `pixels_per_unit` pixels of
    /// every layout unit, into [`Self::sheet`]. Run again for another size, it starts over
    /// from the sheet as it was. Nothing happens when there is no vector icon.
    pub fn rasterise_vector_icons(&mut self, pixels_per_unit: f32, report: &mut Vec<String>) {
        let Some(layout) = self.layout.as_ref() else {
            return;
        };
        if self.vector_icons.is_empty() {
            return;
        }
        let base = self.vector_base.get_or_insert_with(|| self.sheet.clone());
        self.sheet = crate::svg::place(
            base,
            layout,
            self.art,
            &self.vector_icons,
            pixels_per_unit,
            report,
        );
    }

    /// The authored pair a two-view window of this cut draws: the left-and-right family for
    /// a vertical one, the top-and-bottom family otherwise. A title that ships no
    /// left-and-right family (Pulse has no authored split at all, Pure borrows Pulse's) draws
    /// its top-and-bottom one in a vertical window too, as it always did.
    #[must_use]
    pub fn split_family(&self, vertical: bool) -> Option<&SplitAssets> {
        split_family(self.split.as_ref(), self.split_columns.as_ref(), vertical)
    }

    /// The screen the lock-on reticle projects into: the title's own grid, or one
    /// view of it when the race was loaded with an authored two-player split
    /// layout, whose reticle is view-relative. The top-and-bottom family's view; a
    /// side-by-side window's is [`Self::sight_screen_for`].
    #[must_use]
    pub fn sight_screen(&self) -> (f32, f32) {
        self.sight_screen_for(false)
    }

    /// [`Self::sight_screen`] for a window cut left and right when `vertical`.
    #[must_use]
    pub fn sight_screen_for(&self, vertical: bool) -> (f32, f32) {
        self.split_family(vertical)
            .map_or(self.space.size, |split| split.view)
    }

    /// The context [`super::draw_list`] takes, or `None` with no layout to draw.
    ///
    /// The same seven fields [`super::Overlay::context`] assembles, off a
    /// loaded [`Assets`] rather than off a built renderer - so a test can ask
    /// what a real race's HUD draws without a GPU, which is the whole reason
    /// the draw list is separated from the pass in the first place.
    #[must_use]
    pub fn context(&self) -> Option<super::Context<'_>> {
        let layout = self.layout.as_ref()?;
        Some(super::Context {
            default_border: layout.default_border(),
            tag_label: self.tag_label.as_ref(),
            layout,
            strings: &self.strings,
            sheet: &self.sheet,
            art: self.art,
            hud_line_height: self.font.line_height,
            small_line_height: self.small_font.line_height,
            default_line_height: self.default_font.line_height,
            skin_line_height: self.skin_font.line_height,
            skin_atlas: Some(&self.skin_font),
            template_digit: super::TemplateDigit::of(&self.font),
        })
    }
}

impl Layout {
    /// The texture this layout's sprites sample, as the layout itself names it.
    ///
    /// **Read off the file rather than named by this build**, which is
    /// `CLAUDE.md`'s "never invent what the assets already author" rule applied
    /// to one more constant: `PulseHUD.mip` appears ten times inside
    /// `TimeTrial_HUD.xml` and once in this repository, and the one in this
    /// repository was the only copy that could be wrong. It was: Pure's four HUD
    /// layouts name no `.mip` at all - their art is `<Model>` geometry off
    /// `Data\HUD\*.vex` - so a Pure race went looking for a Pulse texture.
    ///
    /// `None` for a layout whose sprites name no texture, which covers both that
    /// case and Pulse's own `MPTag_HUD.xml`.
    ///
    /// **The first of however many**, and no longer the one a frame samples.
    /// Every one of the nine layouts shipped across the two PSP titles names at
    /// most one distinct texture, checked 2026-08-12 and still pinned by
    /// `the_layouts_name_at_most_one_texture` in
    /// `crates/raceplay/tests/hud_layout_ground_truth.rs`; HD's eighteen composed
    /// layouts name **twelve between them, up to six in one**. So this is a
    /// convenience for a caller that wants the layout's own first reference -
    /// a report line, a test - and nothing on the draw path reads it.
    ///
    /// It used to be the draw path. Until 2026-08-25 the sheet held this
    /// texture alone and every sprite was offset by its placement, so on HD the
    /// 45 arcade sprites naming one of the other five sampled `HUD_Components`
    /// at their own texture's coordinates: the pickup icon came out as a grey
    /// box, in the right place, at the right size. See [`Assets::sheet`] and
    /// [`textures`], which is what replaced it.
    ///
    /// [`textures`]: Layout::textures
    #[must_use]
    pub fn atlas(&self) -> Option<&str> {
        self.sprites
            .iter()
            .map(|sprite| sprite.src.as_str())
            .find(|src| !src.is_empty())
    }

    /// Every distinct texture this layout's sprites name, in the order they are
    /// first named.
    ///
    /// The order is the layouts' own document order, so a sheet built from it
    /// is byte-identical from one run to the next - which is what makes a
    /// screenshot comparable. See [`crate::sprite::Sheet`].
    #[must_use]
    pub fn textures(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for src in self
            .sprites
            .iter()
            .map(|sprite| sprite.src.as_str())
            .filter(|src| !src.is_empty())
        {
            if !out.contains(&src) {
                out.push(src);
            }
        }
        out
    }
}

/// [`Assets::split_family`] over the two families themselves, for a holder that keeps them
/// apart from an [`Assets`].
#[must_use]
pub fn split_family<'a>(
    rows: Option<&'a SplitAssets>,
    columns: Option<&'a SplitAssets>,
    vertical: bool,
) -> Option<&'a SplitAssets> {
    if vertical { columns.or(rows) } else { rows }
}

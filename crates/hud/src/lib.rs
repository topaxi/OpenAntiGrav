//! The in-race HUD: the disc's own layout, drawn through the existing quad
//! renderer.
//!
//! # The layout is authored data, not code
//!
//! Pulse ships five HUD layouts in `Data.wad`, one per race mode, in the same
//! shortened front-end XML the front end uses - `Arcade_HUD.xml`,
//! `Elimination_HUD.xml`, `TimeTrial_HUD.xml`, `Zone_HUD.xml` and
//! `MPTag_HUD.xml`. They carry exact pixel rectangles, atlas sub-rectangles,
//! named colour constants, font roles and alignment, so **none of the geometry
//! here is measured, fitted or guessed**: it is read off the player's own disc.
//! `oag-wad cat --expand <image>:...Data.wad 'Data\XML\TimeTrial_HUD.xml'`
//! prints one.
//!
//! That is worth stating because it was got wrong first: the absence of a HUD
//! element from [`oag_tables::fexml`]'s known-element table was read as
//! evidence that the HUD was drawn from code, and a whole plan was built on
//! recovering rectangles out of the decompiler. The layouts were there the
//! whole time. **Negative evidence from a table of what a parser happens to
//! model is not evidence about the format.**
//!
//! # What this module does and does not decide
//!
//! [`Layout`] is geometry, straight from the file, and is this file.
//! [`draw_list`] decides only *which* widgets are live this frame and *what
//! text* they carry, from a [`Readout`], and is [`draw`] - its own file since
//! 2026-08-25, because the division is the point and a reader should be able to
//! see which side of it a given rule is on. Keeping the two apart is what lets
//! the whole HUD be tested without a GPU, the way [`oag_present::perf`] is - and it
//! means a layout change is a data change rather than a code change.
//!
//! Which widgets those are, out of which texture, and with which colour
//! substituted is a **per-title** table rather than this module's - three rows
//! that Pulse and HD/Fury measurably disagree on. See [`oag_title::HudArt`].
//!
//! # Screen space
//!
//! Everything is in the PSP's 480x272 space ([`oag_display::space::SCREEN`]), which is what the XML's
//! coordinates are in, and the renderer letterboxes that into whatever the window
//! is. A widget inside an `<Item>` is positioned relative to that group's
//! `OffsetX`/`OffsetY`; this module resolves those to absolute coordinates at
//! parse time so nothing downstream has to carry the offset around.

use std::collections::HashMap;

use oag_tables::fexml::{self, Node};

// The console targets never draw taller than the grid (`anchor_absent.rs`).
#[cfg_attr(
    any(target_os = "psp", target_os = "horizon"),
    path = "anchor_absent.rs"
)]
pub mod anchor;
mod assets;
pub mod assist;
mod bar_models;
mod bar_tip;
pub mod boost_smear;
mod compose;
pub mod concave;
mod detonator;
mod dialect_2048;
mod draw;
pub mod ext_draws;
mod gift_cannon;
pub use gift_cannon::GiftBar;
mod event_rows;
mod head_to_head;
pub mod incoming;
pub mod kill_tags;
mod lap_splits;
pub mod loading_layout;
pub mod messages;
pub mod minimap;
pub mod now_playing;
mod pickup;
pub mod pickup_fade;
mod pickup_figures;
mod placement;
pub mod player_tags;
pub mod proximity;
pub mod race_line;
pub mod radar;
pub mod retro;
pub mod reverse_view;
mod runtime;
pub mod safe_area;
mod score_over;
pub mod score_popup;
pub mod score_rows;
pub mod screen_layout;
mod shield_bar;
pub mod shield_flash;
mod sight_draw;
pub mod split_hud;
pub mod sprite;
pub mod start_countdown;
pub mod start_word;
mod sub_weapon;
// The console targets link no SVG renderer (`svg_absent.rs`).
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), path = "svg_absent.rs")]
pub mod svg;
pub mod sway;
mod text_rules;
pub mod time_gap;
mod time_trial_pace;
mod widget;
pub mod xp_popup;
pub mod zone_battle;
pub mod zone_medal;
mod zone_score;

pub use assets::{Assets, SplitAssets, split_family};
pub use compose::{Composed, compose};
pub use detonator::{
    Bonus as DetonatorBonus, Detonator, MEDAL_WIDGETS as DETONATOR_MEDAL_WIDGETS,
    chain_id as detonator_chain_id, medal_model as detonator_medal_model,
};
pub use draw::{Context, Frame, Span, draw_list, draw_list_without_sight, sprite_draw};
pub use head_to_head::HeadToHead;
pub use kill_tags::KillTag;
pub use pickup::{IconFrame, mod_icon_size, pickup_icon_name};
pub use pickup_figures::PickupFigures;
pub use placement::{Placement, place};
pub use player_tags::PlayerTag;
pub use race_line::RaceLine;
pub use retro::RetroHud;
pub use score_popup::{Anchor, SCORE_POPUPS, ScoreFeedback, ScorePopup};
pub use sight_draw::sight_draws;
pub use sub_weapon::SubWeapon;
pub use time_trial_pace::{PaceTier, RecordTarget, TimeTrialPace, pace_for};
pub use widget::{Fill, Font, ImageModel, Label, Model, Sprite, VertAlign};

// The two the outline default is built from. Everything else `draw` decides is
// private to it; `tests` reaches those through `super::draw::*`.
use draw::{BORDER_CONSTANT, FALLBACK_BORDER};
pub use zone_score::TemplateDigit;

use oag_ui::frontend::{Align, Draw};
use oag_ui::screen::argb_to_rgba;

/// A parsed HUD layout: pure geometry, straight off the disc.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// Every `<Image>` with a `Src`, in document order - which is back-to-front
    /// paint order.
    pub sprites: Vec<Sprite>,
    /// Every `<Image>` without one, in document order.
    pub fills: Vec<Fill>,
    /// Every `<Text>`, in document order.
    pub labels: Vec<Label>,
    /// Every `<Mode3D><Model>`, recorded but not drawn.
    pub models: Vec<Model>,
    /// Every `<ImageModel>`, recorded and never drawn here ([`ImageModel`]).
    pub image_models: Vec<ImageModel>,
    /// The `<Variable global=>` table, by name, before `FEConst->` resolution.
    pub constants: HashMap<String, String>,
    /// Anything the parser met and did not model, for the load report.
    ///
    /// A layout that silently drops a widget looks identical to one that draws it
    /// wrong, so the count is surfaced rather than swallowed.
    pub skipped: Vec<String>,
    /// Which retro `HUD Style` skin the file says it is, by its empty marker `<Item>`.
    /// See [`retro`].
    pub retro: Option<RetroHud>,
    /// `CurrentTimeTenths`' own authored `x`, inside the translation it inherits, which
    /// `2097`'s runtime position for it is measured from.
    pub tenths_local_x: f32,
}

/// Resolves `FEConst->Name` and `FEGlobals->Name` against a constant table.
///
/// Both prefixes appear in the shipped data - the HUD layouts use `FEConst->`
/// throughout and the front end's own screens use `FEGlobals->` - and
/// `docs/formats/fexml.md` records them as a load-time snapshot versus a live
/// binding. Nothing here is live, so both are read the same way.
///
/// The real XML has newlines inside these values, from being written across two
/// source lines, hence the trim.
fn resolve<'a>(constants: &'a HashMap<String, String>, value: &'a str) -> Option<&'a str> {
    let key = value
        .strip_prefix("FEConst->")
        .or_else(|| value.strip_prefix("FEGlobals->"));
    match key {
        Some(key) => constants.get(key.trim()).map(String::as_str),
        None => Some(value),
    }
}

/// `0xAARRGGBB`, or a plain decimal integer: the retro `HUD Style` skins author `color="0"` (and
/// `color1..4="0"`) for a widget that is there and not seen, which `0x` parsing alone read as
/// absent, and so drew white.
fn parse_argb(value: &str) -> Option<u32> {
    oag_ui::screen::parse_argb(value).or_else(|| value.trim().parse().ok())
}

/// A colour attribute, resolved and split into RGBA. White when absent.
fn colour(constants: &HashMap<String, String>, raw: Option<&str>) -> [f32; 4] {
    raw.and_then(|v| resolve(constants, v))
        .and_then(parse_argb)
        .map_or([1.0, 1.0, 1.0, 1.0], argb_to_rgba)
}

/// A numeric attribute, resolved. `None` when absent or unparseable.
fn number(constants: &HashMap<String, String>, raw: Option<&str>) -> Option<f32> {
    resolve(constants, raw?)?.trim().parse().ok()
}

impl Layout {
    /// Reads one of the disc's HUD layouts.
    ///
    /// Takes the **expanded** XML - the shortened form has to go through
    /// [`oag_tables::fexml::expand`] first, which the archive reader does.
    ///
    /// Deliberately forgiving in the same way [`oag_tables::fexml::parse`] is:
    /// a widget missing an attribute takes a documented default rather than
    /// failing the whole layout, because a HUD that loses one readout is far
    /// better than a race with no HUD. What it will not do is lose a widget
    /// *silently* - see [`Self::skipped`].
    #[must_use]
    pub fn from_xml(xml: &str) -> Self {
        Self::from_tree(&fexml::parse(xml))
    }

    /// Reads an already-parsed tree.
    ///
    /// The entry point for a layout that is **more than one file**: HD/Fury
    /// composes each mode's HUD out of a shell plus a dozen `<LoadXML>`
    /// fragments, and [`compose`] splices those into one tree before this runs.
    /// Doing it on the tree rather than on text is what lets a fragment's
    /// `<Variable>` constants reach a widget in a different file, since the
    /// constant sweep below sees the whole composed document at once.
    #[must_use]
    pub fn from_tree(root: &Node) -> Self {
        let mut out = Self::default();

        // Constants first: a widget's colour can reference one declared anywhere
        // in the file, including after the widget itself.
        collect_constants(root, &mut out.constants);
        // The default outside any `<Mode3D>` matches the orthographic
        // dialect's own defaults - unreachable in shipped data (every
        // `<Model>` lives inside a `<Mode3D>`), kept as the safe fallback
        // rather than an invented one.
        out.collect(root, 0.0, 0.0, true, [0.0, 0.0]);
        out
    }

    /// Walks the tree, carrying the enclosing translation down.
    ///
    /// # `OffsetX`/`OffsetY` translate; `x`/`y` place
    ///
    /// Two coordinate attributes with two different meanings, and telling them
    /// apart is the whole rule. `OffsetX`/`OffsetY` move the element **and
    /// everything under it**; `x`/`y` place the element itself inside whatever
    /// translation it inherited. So the offsets **compose** down the tree and the
    /// positions do not.
    ///
    /// This paragraph said the opposite until 2026-08-17 - an `<Item>`'s offset
    /// was read as absolute, "because nothing in the shipped data nests them, so
    /// composing would be untested code". True of Pulse and false of the
    /// lineage: measured across Pulse's five layouts and HD/Fury's 73 HUD files,
    ///
    /// | | Pulse | HD/Fury |
    /// | --- | ---: | ---: |
    /// | elements carrying an offset | 26, **all `<Item>`** | 218 |
    /// | of those, widgets rather than `<Item>` | 0 | 116 |
    /// | widgets holding a widget | **0** | 242 |
    /// | offsets carried inside `<Values>` rather than on the element | 0 | 0 |
    ///
    /// so composing is a **strict no-op on Pulse** - nothing there ever inherits
    /// a non-zero offset - and is required to read HD at all. `Data\XML\
    /// HUD_Elim_info_text.xml` is the case that settles the second half:
    /// `<Text name="Info1" OffsetX="600" OffsetY="330">` carries `x="0" y="20"`
    /// of its own and holds three `<Image>` frame pieces at `x="-160"`, `0` and
    /// `160`, all `centred`. The text lands in the middle of its own frame only
    /// if the element's `x`/`y` and its children's are read in the *same*
    /// translated space - which is to say an element's own offset applies to
    /// itself too, not only to what it contains.
    ///
    /// `orthographic`/`origin` carry the enclosing `<Mode3D>` block's own
    /// dialect the same way `offset_x`/`offset_y` carry `<Item>`'s - see
    /// [`Model::orthographic`]'s doc for what the two dialects are and why a
    /// `<Model>` needs to know which one it was authored in.
    fn collect(
        &mut self,
        node: &Node,
        offset_x: f32,
        offset_y: f32,
        orthographic: bool,
        origin: [f32; 2],
    ) {
        for child in &node.children {
            let name = child.name.as_str();

            // Read off the element rather than through `Node::value`: no shipped
            // layout on either disc puts an offset in a `<Values>` carrier, and
            // reaching into one would let a child's carrier answer for its
            // parent.
            let x = offset_x + number(&self.constants, child.attr("OffsetX")).unwrap_or(0.0);
            let y = offset_y + number(&self.constants, child.attr("OffsetY")).unwrap_or(0.0);

            if name.eq_ignore_ascii_case("Mode3D") {
                // `mode`/`OriginX`/`OriginY` live on this element's own
                // `<Values>` carrier - `Node::value` reaches through to it,
                // `Node::attr` would not. Every shipped block is exactly one
                // of two shapes: `mode="orthographic"` with real screen
                // pixels on every child `x`/`y`, or `FirstPass`/`OriginX`/
                // `OriginY` with `x="0" y="0"` on every child - never both,
                // never neither.
                let mode_orthographic = child
                    .value("mode")
                    .is_some_and(|m| m.eq_ignore_ascii_case("orthographic"));
                let mode_origin = [
                    number(&self.constants, child.value("OriginX")).unwrap_or(0.0),
                    number(&self.constants, child.value("OriginY")).unwrap_or(0.0),
                ];
                self.collect(child, x, y, mode_orthographic, mode_origin);
                continue;
            }

            if name.eq_ignore_ascii_case("Item") {
                if let Some(kind) = child.attr("name").and_then(RetroHud::from_marker) {
                    self.retro = Some(kind);
                }
                self.collect(child, x, y, orthographic, origin);
                continue;
            }

            if name.eq_ignore_ascii_case("Image") {
                if let Some(sprite) = self.sprite_from(child, x, y) {
                    self.sprites.push(sprite);
                }
                self.collect(child, x, y, orthographic, origin);
                continue;
            }

            // HD's speed and thrust bars. A `<CurveBar>` carries everything an
            // `<Image>` does (`x`/`y`/`width`/`height`/`U`/`V`/`TxtrWidth`/
            // `TxtrHeight`/`src`) plus `maxWidth`, `CurveStartPos` and
            // `color1`..`color4`, so it is read as the sprite it is and its
            // gradient is carried on it. It was dropped silently until
            // 2026-10-16, which is why HD drew a speed bar's frame and label
            // and no fill.
            if name.eq_ignore_ascii_case("CurveBar") {
                if let Some(mut sprite) = self.sprite_from(child, x, y) {
                    sprite.gradient = self.gradient_from(child);
                    self.sprites.push(sprite);
                }
                self.collect(child, x, y, orthographic, origin);
                continue;
            }

            if name.eq_ignore_ascii_case("Text") {
                if child.attr("name") == Some("CurrentTimeTenths") {
                    self.tenths_local_x = number(&self.constants, child.value("x")).unwrap_or(0.0);
                }
                if let Some(label) = self.label_from(child, x, y) {
                    self.labels.push(label);
                }
                self.collect(child, x, y, orthographic, origin);
                continue;
            }

            if name.eq_ignore_ascii_case("Model") {
                if let Some(model) = self.model_from(child, orthographic, origin) {
                    self.models.push(model);
                }
                continue;
            }

            if name.eq_ignore_ascii_case("ImageModel") {
                if let Some(model) = self.image_model_from(child, offset_x, offset_y) {
                    self.image_models.push(model);
                }
                // `Duel_HUD_AttackBar.xml` nests each effect's rays inside it.
                self.collect(child, x, y, orthographic, origin);
                continue;
            }

            // `Screen`, `Variable` and `Values` are containers or
            // already-handled carriers; everything else is walked into so a
            // widget nested somewhere unexpected is still found.
            self.collect(child, x, y, orthographic, origin);
        }
    }

    fn sprite_from(&mut self, node: &Node, offset_x: f32, offset_y: f32) -> Option<Sprite> {
        let name = anonymous_or(node);
        // No `Src` means a solid rectangle, not a broken widget - see [`Fill`].
        let Some(src) = node.value("Src").map(str::to_string) else {
            let width = number(&self.constants, node.value("width")).unwrap_or(0.0);
            let height = number(&self.constants, node.value("height")).unwrap_or(0.0);
            self.fills.push(Fill {
                name,
                rect: [
                    offset_x + number(&self.constants, node.value("x")).unwrap_or(0.0),
                    offset_y + number(&self.constants, node.value("y")).unwrap_or(0.0),
                    width,
                    height,
                ],
                color: colour(&self.constants, node.value("Color")),
                origin_y: offset_y,
            });
            return None;
        };

        let width = number(&self.constants, node.value("width")).unwrap_or(0.0);
        let height = number(&self.constants, node.value("height")).unwrap_or(0.0);
        let mut x = offset_x + number(&self.constants, node.value("x")).unwrap_or(0.0);
        let mut y = offset_y + number(&self.constants, node.value("y")).unwrap_or(0.0);

        // `Centred="true"` makes x/y the middle of the rectangle rather than its
        // top-left corner. 54 widgets use it, all of them screen-centre pieces
        // like the pickup box at x=240 - half of 480.
        let centred = node.flag("Centred").unwrap_or(false);
        if centred {
            x -= width / 2.0;
            y -= height / 2.0;
        }

        // A widget that authors neither `TxtrWidth` nor `TxtrHeight` samples its
        // whole texture, scaled to its box ([`Sprite::uv`]: `0` x `0` means that,
        // and `sprite_draw` fills it in once the sheet knows the texture's size).
        // 2048's `PilotAssist` is the measured case: a 64x32 box over a 256x128
        // texture whose alpha spans the whole of it, drawn whole in the original.
        let whole = if node.value("TxtrWidth").is_none() && node.value("TxtrHeight").is_none() {
            (0.0, 0.0)
        } else {
            (width, height)
        };
        Some(Sprite {
            name,
            rect: [x, y, width, height],
            uv: [
                number(&self.constants, node.value("U")).unwrap_or(0.0),
                number(&self.constants, node.value("V")).unwrap_or(0.0),
                number(&self.constants, node.value("TxtrWidth")).unwrap_or(whole.0),
                number(&self.constants, node.value("TxtrHeight")).unwrap_or(whole.1),
            ],
            color: colour(&self.constants, node.value("Color")),
            src,
            // `RotationTheta`, in radians about the rectangle's own centre. See
            // [`Sprite::rotation`]; `Node::value` folds the two spellings the
            // Zone layout ships.
            rotation: number(&self.constants, node.value("RotationTheta")).unwrap_or(0.0),
            rotation_pivot_y: number(&self.constants, node.value("RotationCentreOffsetY"))
                .unwrap_or(0.0),
            gradient: None,
            centred,
        })
    }

    /// A `<CurveBar>`'s `color1`..`color4` as a left and a right edge colour.
    ///
    /// The mean of each edge's two corners, the reading
    /// `oag_ui::screen::Fill::draw` already gives the same four attributes on a
    /// fill: `color1`/`color2` the left edge, `color3`/`color4` the right. Both
    /// shipped bars author equal pairs. `None` unless all four resolve.
    fn gradient_from(&self, node: &Node) -> Option<[[f32; 4]; 2]> {
        let at = |key: &str| {
            let value = resolve(&self.constants, node.value(key)?)?;
            parse_argb(value).map(argb_to_rgba)
        };
        let mean = |a: [f32; 4], b: [f32; 4]| std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
        Some([
            mean(at("color1")?, at("color2")?),
            mean(at("color3")?, at("color4")?),
        ])
    }

    fn label_from(&mut self, node: &Node, offset_x: f32, offset_y: f32) -> Option<Label> {
        // `ScaleX`/`ScaleY` per axis, each falling back to the uniform `scale`; no shipped widget
        // authors both spellings.
        let uniform = number(&self.constants, node.value("scale")).unwrap_or(1.0);
        let scale = number(&self.constants, node.value("ScaleY")).unwrap_or(uniform);
        let scale_x = number(&self.constants, node.value("ScaleX")).unwrap_or(uniform);
        Some(Label {
            name: anonymous_or(node),
            x: offset_x + number(&self.constants, node.value("x")).unwrap_or(0.0),
            y: offset_y + number(&self.constants, node.value("y")).unwrap_or(0.0),
            font: node.value("font").map(Font::parse).unwrap_or_default(),
            scale,
            stretch: if scale > 0.0 { scale_x / scale } else { 1.0 },
            color: colour(&self.constants, node.value("Color")),
            border: node
                .value("BorderColor")
                .and_then(|v| resolve(&self.constants, v))
                .and_then(parse_argb)
                .map(argb_to_rgba),
            align: node.value("align").map(Align::parse).unwrap_or(Align::Left),
            vertalign: node
                .value("vertalign")
                .map(VertAlign::parse)
                .unwrap_or_default(),
            idstring: node.value("idstring").map(str::to_string),
            string: node.value("string").map(str::to_string),
        })
    }

    fn model_from(&mut self, node: &Node, orthographic: bool, origin: [f32; 2]) -> Option<Model> {
        let name = node.attr("name").unwrap_or("").to_string();
        let Some(src) = node.value("Src").map(str::to_string) else {
            self.skipped.push(format!("<Model {name}> has no Src"));
            return None;
        };
        Some(Model {
            name,
            src,
            position: [
                number(&self.constants, node.value("x")).unwrap_or(0.0),
                number(&self.constants, node.value("y")).unwrap_or(0.0),
                number(&self.constants, node.value("z")).unwrap_or(0.0),
            ],
            // Pure's own spelling, `colour` rather than `Color` - see
            // `Model::colour`'s doc for why this is read as an `Option` rather
            // than through the `colour()` helper's white-when-absent default.
            colour: node
                .value("colour")
                .and_then(|v| resolve(&self.constants, v))
                .and_then(parse_argb)
                .map(|word| {
                    // The engine hands a model's word to the GPU as a vertex
                    // colour, which is ABGR in memory: `0xFF40ACFF` draws
                    // orange (measured on PPSSPP, Pure's ten icons), unlike an
                    // `<Image>`'s `color`, which is `0xAARRGGBB`.
                    let [r, g, b, a] = argb_to_rgba(word);
                    [b, g, r, a]
                }),
            orthographic,
            origin,
        })
    }

    fn image_model_from(
        &mut self,
        node: &Node,
        offset_x: f32,
        offset_y: f32,
    ) -> Option<ImageModel> {
        let name = anonymous_or(node);
        let Some(src) = node.value("Src").map(str::to_string) else {
            self.skipped.push(format!("<ImageModel {name}> has no Src"));
            return None;
        };
        let at = |key: &str| number(&self.constants, node.value(key)).unwrap_or(0.0);
        Some(ImageModel {
            name,
            src,
            rect: [
                offset_x + at("ImageX"),
                offset_y + at("ImageY"),
                at("ImageWidth"),
                at("ImageHeight"),
            ],
            model: [at("ModelX"), at("ModelY"), at("ModelZ")],
            rotation: [at("RotX"), at("RotY")],
            colour: colour(&self.constants, node.value("Colour")),
            start_enabled: node.flag("StartEnabled").unwrap_or(true),
            additive: node
                .value("BlendMode")
                .is_some_and(|mode| mode.eq_ignore_ascii_case("add")),
            flip: node.flag("HorizonalFlip").unwrap_or(false),
        })
    }

    /// A sprite by widget name.
    #[must_use]
    pub fn sprite(&self, name: &str) -> Option<&Sprite> {
        self.sprites.iter().find(|s| s.name == name)
    }

    /// A label by widget name.
    #[must_use]
    pub fn label(&self, name: &str) -> Option<&Label> {
        self.labels.iter().find(|l| l.name == name)
    }

    /// The outline colour a widget with no `BorderColor` takes.
    ///
    /// The layout's own `HudBGColour`, falling back to opaque black. See
    /// [`BORDER_CONSTANT`].
    #[must_use]
    pub fn default_border(&self) -> [f32; 4] {
        self.constants
            .get(BORDER_CONSTANT)
            .and_then(|v| parse_argb(v))
            .map_or(FALLBACK_BORDER, argb_to_rgba)
    }

    /// A fill by widget name.
    #[must_use]
    pub fn fill(&self, name: &str) -> Option<&Fill> {
        self.fills.iter().find(|f| f.name == name)
    }

    /// How many widgets this layout draws in screen space.
    #[must_use]
    pub fn widget_count(&self) -> usize {
        self.sprites.len() + self.fills.len() + self.labels.len()
    }
}

/// Widget-name prefixes this crate does not check the position of.
///
/// `PlrTag0`-`PlrTag7` (`MPTag_HUD.xml`, multiplayer only) are the real
/// runtime anchor this constant's name describes: their `<Values>` carries
/// no `x`/`y` at all. `PosTag0`-`PosTag7` used to be listed here and are not
/// any more: they resolve to a fixed on-screen column, `(405, 25..165)` on
/// the arcade layout and `(460, 25..165)` on the eliminator one, both
/// measured and pinned by `postag_is_a_fixed_column_not_a_runtime_anchor`
/// (`crates/raceplay/tests/hud_layout_ground_truth.rs`), and the Eliminator's
/// kill column now draws in them - see [`kill_tags`]. See `docs/ui/hud.md`.
///
/// This exists because the on-screen check is otherwise the sharpest test of the
/// `<Item>` handling, and these eight would force it to be dropped entirely.
pub const RUNTIME_ANCHORED: &[&str] = &["PlrTag"];

/// Whether a widget's authored position is a screen coordinate at all.
///
/// See [`RUNTIME_ANCHORED`].
#[must_use]
pub fn is_screen_positioned(name: &str) -> bool {
    !RUNTIME_ANCHORED
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// A widget's `name`, or the empty string when it has none.
///
/// **A nameless widget is drawn, not broken**, and this used to drop it: both
/// widget readers required a `name` and pushed "an `<Image>` with no name" onto
/// [`Layout::skipped`] otherwise. Pulse authors none - all five layouts name
/// every widget, which is why the rule survived - and HD/Fury authors **106**
/// against 2,214 named across its eighteen composed HUDs, most of them the
/// `BackgroundLayer="1"` panels sitting behind a named readout. Dropping those
/// leaves the numbers with nothing behind them.
///
/// The empty name is not a placeholder to be matched on: nothing in
/// [`draw_list`]'s tables is named `""`, so an anonymous widget carries geometry
/// and is never selected by name - which is exactly what an unaddressable widget
/// should do.
fn anonymous_or(node: &Node) -> String {
    node.attr("name").unwrap_or_default().to_string()
}

fn collect_constants(node: &Node, out: &mut HashMap<String, String>) {
    if node.name.eq_ignore_ascii_case("Variable")
        && let Some(name) = node.attr("global")
        && let Some(value) = node.value("String")
    {
        out.insert(name.to_string(), value.to_string());
    }
    for child in &node.children {
        collect_constants(child, out);
    }
}

/// Ticks per second the race clock counts at.
///
/// The simulation is fixed at 60 Hz ([ADR-0007]), so a tick is 1/60 s here even
/// though the original integrates a measured frame duration. **The original's own
/// race clock does not count emulated frames at all** - two laps of 3,069 and
/// 3,087 ticks were timed by the game at `0.50.25` and `1.11.08` - so this is
/// our clock keeping our time, not a reproduction of theirs.
///
/// [ADR-0007]: ../../../docs/architecture/adr/0007-fixed-timestep-vs-original.md
#[cfg(test)]
const TICKS_PER_SECOND: f64 = 60.0;

/// A refused weapon pad on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadRefused {
    /// Whether the pad was a red one.
    pub offensive: bool,
    /// Seconds of the flash left.
    pub left: f32,
}

/// The ghost a lap is raced against, as the HUD words it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GhostRow {
    /// The ghost lap's time, in ticks.
    pub lap_ticks: u64,
    /// The name of the player whose best it is; empty when none is stored.
    pub name: String,
}

/// What the HUD needs to know about the race this frame.
///
/// A plain snapshot, deliberately: [`draw_list`] takes this rather than a
/// `&Race`, so the whole HUD is testable without a world, a track or a GPU. Every
/// field is a value the simulation already has or a documented gap.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Readout {
    /// Speed in km/h - `|velocity| * 3.6`, using the recovered factor in
    /// [`oag_fx::exhaust::SPEED_TO_KMH`].
    pub speed_kmh: f32,
    /// Shield energy remaining.
    pub shield: f32,
    /// The pool it started from, from `<Misc shield/>`.
    pub shield_max: f32,
    /// Lap the ship is on, 1-based. Zero means unknown.
    pub lap: u32,
    /// Laps in the race. Zero means unknown.
    pub laps: u32,
    /// The race is a Speed Lap, which has no lap target. HD's retro skins print
    /// [`retro::SPEED_LAP_TOTAL`] as its total.
    pub speed_lap: bool,
    /// Race position, 1-based. Zero means unknown.
    pub place: u32,
    /// Ships in the race.
    pub ships: u32,
    /// Ticks of racing clock: since the start-line countdown released the
    /// craft, zero throughout it - [`oag_race::race_clock_ticks`]. It is the
    /// clock the `TotalTime` readout and the medal pace read, **not** the raw
    /// tick the start gantry and the thrust gate ride.
    pub race_ticks: u64,
    /// Ticks since the current lap began, likewise never counting the
    /// countdown - see [`oag_race::RaceState::lap_ticks`].
    pub lap_ticks: u64,
    /// The best lap so far, in ticks.
    pub best_lap_ticks: Option<u32>,
    /// Each completed lap's own time, in ticks, indexed by `lap - 1` - the same
    /// history [`oag_race::RaceState::lap_splits`] carries, for HD/Fury's
    /// `Lap1Image`-`Lap4Image` rows. `None` in a slot means that lap has not
    /// been completed and its row draws nothing, not a zero.
    pub lap_splits: [Option<u32>; oag_race::MAX_RECORDED_LAPS],
    /// Whether the ship is pointing back down the track, this tick.
    pub wrong_way: bool,
    /// Whether the `WrongWay` warning shows: [`Self::wrong_way`] held and blinked
    /// ([`oag_race::wrong_way`]).
    pub wrong_way_lit: bool,
    /// The zone number, Zone mode only.
    ///
    /// Zero outside Zone mode and before the first step, which is also what the
    /// original starts it at: the mode object zeroes its counter in the
    /// constructor and the first step happens ten seconds in.
    pub zone: u32,
    /// Seconds into the current zone, Zone mode only.
    pub zone_seconds: f32,
    /// Whether the zone before this one was cleared without touching a wall.
    pub last_zone_perfect: bool,
    /// The zone a 2048 campaign event asks for, which its HUD counts towards; `None` in a race
    /// with no target.
    pub zone_target: Option<u32>,
    /// The time a 2048 timed event asks for, in ticks, which its HUD's `TARGET` row shows;
    /// `None` in every other race.
    pub target_time_ticks: Option<u64>,
    /// The ghost being raced, which 2048's Speed Lap HUD names and times; `None` with none
    /// loaded.
    pub ghost: Option<GhostRow>,
    /// Zone mode's score.
    pub score: i32,
    /// Which rung of the Zone escalation ladder the race is on.
    ///
    /// The same index `crate::race::zone_grade::ZoneGrade` shows and
    /// `--zone-stage` selects, read against
    /// [`oag_title::HudArt::zone_speed_classes`] to name the speed class. Zero
    /// outside Zone mode and on a title whose ladder is unrecovered, which is
    /// where HD still rests: its own loader zeroes the stage and nothing
    /// recovered advances it.
    ///
    /// **Deliberately not derived from [`Self::zone`] here.** What zone sits on
    /// what rung is a per-title table (`oag_title::RaceDefaults::zone_stages`),
    /// recovered on 2048 and not on HD, and the maintainer's own play says the
    /// obvious guess - one rung per zone - is wrong.
    pub zone_stage: u32,
    /// How many rows down the ladder the **next** speed class begins, counted
    /// from the current zone's row.
    ///
    /// `None` outside Zone mode, on the top rung, and on a title whose ladder is
    /// unrecovered. HD's `NextSpeedClassBG` is authored on top of the current
    /// row and moved at runtime to the row of the zone its class starts at - the
    /// maintainer's own observation of the original - so this is what places it.
    /// Filled from `crate::race::Scene::zones_to_next_stage` at the two draw
    /// sites, for the same reason [`Self::zone_stage`] is.
    pub zone_next_in: Option<u32>,
    /// What the craft is carrying, if anything.
    ///
    /// `None` on every tick of a race with weapons off, which is every mode but
    /// the single race - see `oag_race::Mode::weapons_enabled`.
    pub pickup: Option<oag_tables::weapons::Weapon>,
    /// The held weapon's authored `damage` and `absorb`, the two figures HD's pickup bar prints
    /// ([`PickupFigures`]). `None` with nothing held, and for a mod's pickup or a Autopilot
    /// that is only running, which the bar does not show them for.
    pub pickup_figures: Option<PickupFigures>,
    /// What a simulation mod does to this slot's HUD this tick: recolours, shakes, a
    /// bar's added share, text and icons ([`ext_draws`]). `Default` changes nothing, and
    /// the draw list is then byte-identical to a race with no mod.
    pub ext: ext_draws::Outputs,
    /// The `SubWeapon` line under the pickup's icon: the Cannon's rounds left, or the
    /// Autopilot's seconds left, or nothing. See [`SubWeapon`].
    pub sub_weapon: Option<SubWeapon>,
    /// What a Detonator race's HUD shows; `None` in every other mode ([`detonator`]).
    pub detonator: Option<Detonator>,
    /// What a Zone Battle race's HUD shows; `None` in every other mode ([`zone_battle`]).
    pub zone_battle: Option<zone_battle::ZoneBattle>,
    /// The campaign cell's medal targets and the difficulty it is raced at, for the Zone
    /// medal badge; `None` in a race with no cell.
    pub cell_medals: Option<(
        oag_tables::race_campaign::MedalTargets,
        oag_tables::race_campaign::Difficulty,
    )>,
    /// The floating `+N` scores, by `ScoreFeedBack` widget ([`score_popup`]).
    pub score_popups: [Option<ScorePopup>; SCORE_POPUPS],
    /// Whether the race is an event of the title's own single-player campaign (2048's
    /// `SP.xml`) - the object its HUD binds at `hud+4`. Without one the HUD draws no `RaceXPTxt`
    /// and no `ObjectiveTxt`: the 2048 DLC's HD and Fury Campaign events carry none. See
    /// `docs/ghidra/functions/vita-2048-eu-v104/race-hud-selection.md`.
    pub campaign_event: bool,
    /// The lock-on reticle, or `None` for a caller that has none to draw.
    ///
    /// `Copy` state off `Race`, passed whole rather than reduced to five
    /// rectangles here, so [`draw_list`] can resolve each piece against the
    /// layout's own `<Mode3D>` models - which is where the art comes from and
    /// what makes the four brackets one model drawn four ways. See
    /// [`oag_race::sight`].
    pub sight: Option<oag_race::sight::Sight>,
    /// Whether the shield bar is inside its ~1 s post-hit flash window this
    /// frame.
    ///
    /// `Hud_UpdateEnergyBar`'s own `hud+0x11c` timer - a one-shot accumulator
    /// armed the instant the pool *drops* and running for about a second,
    /// re-read every frame rather than derived from [`Self::shield_fraction`]
    /// alone, because "just dropped" is not a pure function of the current
    /// value. The memory lives on [`crate::race::Race`], not here: a
    /// `Readout` is a fresh snapshot built every tick and has nowhere of its
    /// own to keep it. See
    /// `docs/ghidra/functions/psp-pulse-usa/shield.md#hud_updateenergybar-0x0881c638-tints-the-bar-from-a-20-threshold-not-a-gradient`.
    ///
    /// `false` on [`Self::blank`], the same as every other "nothing has run
    /// yet" field.
    pub shield_flashing: bool,
    /// Seconds a running Shield has left, `0.0` with none up. HD's countdown
    /// reads it ([`oag_title::hud::ShieldCountdown`]).
    pub shield_seconds: f32,
    /// How much of the running Shield is left, `0..=1`, `0.0` with none up: the seconds left over
    /// the seconds it started with. [`oag_title::HudArt::shield_drain_widget`] reads it.
    pub shield_drain_fraction: f32,
    /// HD's [`Self::shield_flashing`]: the post-hit window armed by a drop of
    /// the truncated whole percentage, `hud+0x110 > 0` in
    /// `Hud_UpdateShieldReadout`. See [`shield_flash::ShieldFlash`].
    pub shield_flashing_whole: bool,
    /// Whether the player is inside the one-second window after absorbing a
    /// pickup this frame - `RaceView::absorb_window_active(player_slot)`, the
    /// same state [`oag_fx::hull_overlay`] draws off.
    ///
    /// `Hud_UpdateEnergyBar` (`0x0881c638`) calls
    /// `HullOverlay_AbsorbWindowActive` on the player's own craft every
    /// frame and reads it twice: it **suppresses** the forced-red branch
    /// entirely (see [`Self::shield_forced_red`]) and it writes a flat
    /// `0xff`/`0x00` alpha into a second field on the `ShieldBar` widget
    /// (`+0xf4`) that stays off on every other frame this function ever
    /// touches. Confidence 84 for the call itself - this page's own ceiling
    /// for "decompilation only" per `docs/reverse-engineering/confidence-rubric.md`,
    /// a direct decompile with no VFPU, `program=BOOT.BIN` at
    /// `/pulse/BOOT-psp-pulse-usa.BIN`, plus the standing live corroboration
    /// that the call itself fires every frame (`cannon-quake-leachbeam.md`'s
    /// "2026-09-23 (later)" probe) - see
    /// `docs/ghidra/functions/psp-pulse-usa/shield.md#hud_updateenergybar-the-absorb-flash-2026-09-25`.
    /// **What `+0xf4` itself drives is not chased past the field write**:
    /// the widget's own draw method (through its vtable at `+0x38`) was not
    /// decompiled, so which texture/quad it gates is inferred - see that
    /// section's own confidence note - rather than read off the draw call.
    ///
    /// `false` on [`Self::blank`], the same as every other "nothing has run
    /// yet" field.
    pub shield_absorbing: bool,
    /// The shield bar's blink accumulator - `Hud_UpdateEnergyBar`'s own
    /// `hud+0x1dc`, in seconds, ported by
    /// [`shield_flash::ShieldFlash`].
    ///
    /// Not itself a "is blinking" flag - see [`Self::shield_blinking`] for
    /// that - just the raw accumulator, so [`Self::shield_blink_phase_on`]
    /// can apply the original's own `floor(t * 8.0)` parity test to
    /// whatever this holds, including a value frozen from an earlier blink
    /// that has since stopped. `0.0` on [`Self::blank`], which reads as the
    /// window's own start, **assumed for a fresh race**.
    pub shield_blink_phase: f32,
    /// HD's [`Self::shield_blink_phase`], `hud+0x1e8`: the accumulator the
    /// original runs `floor(t * 8)` parity on, gated on the whole-percent
    /// window. See [`shield_flash::ShieldFlash`].
    pub shield_blink_phase_whole: f32,
    /// 2048's `EnergyBarDelay`: an exponentially-smoothed trail behind
    /// [`Self::shield_fraction`], `0..=1`.
    ///
    /// `Hud_UpdateEnergyBar` (`0x811957a2`, vita-2048-eu-v104) applies
    /// `lagging += (target - lagging) * 0.1` every tick, where `target`
    /// resolves to the current shield fraction on every path through the
    /// branch that sets it (a rise snaps it up immediately; a fall lowers
    /// it to the current fraction the same tick) - so this is a plain
    /// one-pole low-pass toward [`Self::shield_fraction`], not a filter that
    /// only runs one direction. Ported by
    /// `crate::race::Race::advance_energy_bar_delay`, the same
    /// advance-then-read shape [`Self::shield_blink_phase`] uses. `0.0` on
    /// [`Self::blank`] - the pool itself reads `0.0` before `<Misc>` loads
    /// (see [`Self::shield_fraction`]'s own zero-guard and
    /// [`shield_flash::ShieldFlash`]'s own zero start), so seeding
    /// this at the shield's own pre-load value avoids a false catch-up
    /// animation from an assumed "full" start that never happened.
    pub energy_bar_delay_fraction: f32,
    /// 2048's pickup grant announcement is up: for the first second after the held weapon
    /// changes, `PickupIcon` sits at its authored top-centre rect with `PickupText` naming the
    /// weapon, and `PickupBgFrame` is not drawn yet. `Hud_UpdatePickupIcon` (`0x81194f9c`) sets
    /// the `1.0` timer at `hud+0x228` on a change of the held id, takes `dt` off it each frame
    /// and shows the caption while it is above zero. Ported by `SlotHud::advance`; `false` on
    /// [`Self::blank`], and drawn only by a title whose art carries
    /// [`oag_title::HudArt::pickup_icon_uv`].
    pub pickup_announcing: bool,
    /// How far 2048's grant has flown the icon from the top-centre rect toward the slot, in
    /// layout pixels along y, once the announcement is over (`Hud_UpdatePickupIcon` adds
    /// `dt * 1800.0` a frame). `PickupBgFrame`'s width follows the flight's progress. `None`
    /// draws the icon at the slot, as does any distance past it; `Some(0.0)` while
    /// [`Self::pickup_announcing`]. Ported by `SlotHud::advance`; drawn only by a title whose art
    /// carries [`oag_title::HudArt::pickup_icon_uv`].
    pub pickup_fly: Option<f32>,
    /// 2048's pop-in of the grant icon: its width and height as multiples of the table's
    /// `w x h` (`hud+0x220` falls `10 -> 1` at `70/s`, `hud+0x224` rises `0 -> 1` at `7/s`,
    /// `Hud_UpdatePickupIcon`), so a fresh grant starts a wide flat bar. `None` draws the icon
    /// at full size. Ported by `SlotHud::advance`; drawn only by a title whose art carries
    /// [`oag_title::HudArt::pickup_icon_uv`].
    pub pickup_pop: Option<[f32; 2]>,
    /// The weapon 2048's icon is still collapsing for after the craft let go of it: the last one
    /// held while nothing is held and [`Self::pickup_pop`]'s height has not yet run out
    /// (`Hud_UpdatePickupIcon`'s not-held branch takes `10 dt` off `hud+0x224` and sets the icon's
    /// height to the table's `h * hud+0x224`, the frame staying up). `None` otherwise. Ported by
    /// `SlotHud::advance`; drawn only by a title whose art carries
    /// [`oag_title::HudArt::pickup_icon_uv`].
    pub pickup_releasing: Option<oag_tables::weapons::Weapon>,
    /// The flash of a weapon pad that refused the craft, while it runs.
    pub pad_refused: Option<PadRefused>,
    /// The gifted heavy Cannon's ammo cluster, which a layout authoring `GiftCannon` draws in
    /// place of the pickup icon. `None` for a craft with no gift.
    pub gift_cannon: Option<GiftBar>,
    /// The running XP of the race's event (the `"%d"` `Hud_UpdateXpLines` writes into `RaceXP`),
    /// or `None` when no tally is armed: outside a campaign event the caption draws alone.
    pub race_xp: Option<u32>,
    /// 2048's `+N` award line and the swell of the value it feeds ([`xp_popup::Popup`]).
    pub xp_popup: xp_popup::View,
    /// The held pickup's backdrop and icon fade, on a title whose art carries
    /// [`oag_title::HudArt::pickup_fade`]: advanced per rendered tick by
    /// `oag_raceplay`'s `SlotHud` and read by the draw. Its idle default draws
    /// [`Self::pickup`] fully grown, so a readout built without it still shows its weapon.
    pub pickup_fade: pickup_fade::Fade,
    /// 2048's `ThrustBar` fill, in percent: the HUD's own chase toward the
    /// ship's thrust level, `Hud_Update` (`0x81195cdc`, dirty bit `0x80`).
    ///
    /// The original keeps `hud+0x1c8` and moves it toward the thrust level
    /// at 140 per second when below it and 100 per second when above, clamped
    /// onto the target, then crops `ThrustBar` to `value * 0.01` of its
    /// width. Ported by `Race::advance_thrust_chase`. **The target is chosen,
    /// not measured**: the original reads the ship's `+0x578`, a thrust
    /// level behind per-class rates this project has not recovered, and this
    /// port feeds the raw thrust input (`0` or `100`) instead.
    pub thrust_chase_percent: f32,
    /// HD's and Omega's `ThrustBar` and `ThrustBarText`, in percent: the
    /// craft's throttle after Pilot Assist's scale (`craft+0x30c * 100`), with
    /// no chase of the HUD's own.
    ///
    /// `Hud_UpdateSpeed`'s widget writer (`FUN_00086e88`) crops `ThrustBar` to
    /// `record[+8] * 0.01` of its width and prints `(int)record[+8]` and `%`;
    /// the record's `+8` read 99.0 with Pilot Assist on (`generalThrustPercent
    /// WhenEnabled`), 92.0 during its penalty (`thrustPercentOnUse`) and 0.0
    /// with no throttle held on a live Venom race. Not 2048's
    /// [`Self::thrust_chase_percent`], which chases.
    pub thrust_percent: f32,
    /// The pads the 2048 Feisar prototype's meter shows, `None` for a craft with no meter
    /// (it flies the thrust and speed bars).
    pub pad_meter: Option<u8>,
    /// The craft flown, for the widgets a title picks by craft (2048's prototype logo).
    pub craft: Option<String>,
    /// Whether 2048's Pilot Assist setting is on, which lights `PilotAssist`.
    ///
    /// The original reads one global byte (`DAT_81545468 + 0x3260e`, the
    /// Extreme setting); a race sets it from the player's assist switch.
    pub pilot_assist: bool,
    /// The assist indicator HD authors (`AssistIndicator*`), see [`assist`].
    pub assist: assist::AssistReadout,
    /// The race's mode. Read by a title's runtime HUD rules, which the
    /// original keys on its own mode id - see `hud::runtime`.
    pub mode: oag_race::Mode,
    /// The Time Trial/Speed Lap "pacing" indicator -
    /// `Hud_UpdateTimeCluster`'s tier/target/redden triple
    /// (`*(hud+0x3c)+0x34`/`+0x30`/`+0x38`): a campaign cell's
    /// gold/silver/bronze ladder, or `RECORD` against the stored best and the
    /// track's authored time. `None` outside those two modes, and whenever the
    /// track's `stats.xml` did not load, which leaves the plain elapsed clock.
    /// See [`pace_for`] and
    /// `docs/ghidra/functions/psp-pulse-usa/hud-time-caption-substitution.md`.
    pub time_trial_pace: Option<TimeTrialPace>,
    /// Head2Head's gap to the opponent, `None` outside a two-craft Head2Head
    /// race. See [`HeadToHead`].
    pub head_to_head: Option<HeadToHead>,
    /// The Eliminator's kill column, top row first: one row per craft, already
    /// in the order the original draws them. Empty in every other mode. See
    /// [`kill_tags`].
    pub kill_tags: Vec<KillTag>,
    /// The Eliminator's kill target, resolved: the number in `KILLS (5)`.
    /// Zero in every other mode. See [`kill_tags::header`].
    pub kill_target: u32,
    /// Ticks left on a timed Eliminator's clock, held at zero once it has run out; `None` for a
    /// race with no time limit. See [`score_over`].
    pub time_left_ticks: Option<u64>,
    /// Whether [`Self::kill_tags`] count a score and [`Self::kill_target`] is a score target:
    /// the race's own law, not the title's. See [`score_rows`].
    pub score_rows: bool,
    /// The Eliminator's race line: where each craft is round the lap and the counts at either end.
    /// `None` outside an Eliminator. See [`race_line`].
    pub race_line: Option<RaceLine>,
    /// The multiplayer tags over the other people's craft, projected for this view and already
    /// at the law's alpha; empty when there are none or the option is off. Drawn with the
    /// reticle's placement, not the layout's. See [`player_tags`].
    pub player_tags: Vec<PlayerTag>,
    /// Whether this view is looking back: the ordinary HUD is off and only
    /// [`Self::rear_markers`] are drawn, on a layout that authors them. See [`reverse_view`].
    pub looking_back: bool,
    /// Looking back on a title that takes its whole HUD off then: the view shows the
    /// look-back frame and the name tags alone, flat.
    pub hud_bare: bool,
    /// The craft behind this view's, projected, while it looks back. See [`reverse_view`].
    pub rear_markers: Vec<reverse_view::RearMarker>,
    /// The message slots this frame - `Info1` to `Info4`. See [`messages`].
    pub messages: messages::Lines,
    /// The lap-line time gap this frame - `TimeDiffText` and `TimeDiffIcon`.
    /// See [`time_gap`].
    pub time_gap: Option<time_gap::GapLine>,
    /// The incoming-weapon warnings lit this frame - `ForwardWarningIcons` and
    /// `RearWarningIcons`. See [`incoming`].
    pub incoming: incoming::Shown,
    /// The ship's drawn lean, as its follower: `ship+0x6a58` on HD, the number
    /// `oag_physics`'s `steer_lean_follower` runs. A title with a measured
    /// [`oag_title::HudArt::sway`] slides its whole HUD by `x_per_lean` times this
    /// (`sway`). Display only: zero for a view with no craft of its own, and for
    /// every title with no sway the HUD ignores it.
    pub steer_lean_follower: f32,
    /// The player's exhaust boost timer over its length, `(0, 1]` while a speed pad's boost
    /// runs and `0` otherwise: what a title with a [`oag_title::HudArt::boost_smear`] smears
    /// its widgets by. Display only.
    pub boost_phase: f32,
    /// The best lap in whole centiseconds, when it is not a whole number of ticks: only a frame
    /// captured from the original carries it (`CaptureHud::best_lap_centiseconds`), and it is
    /// what `BestTime` prints when set. Display only.
    pub best_lap_centiseconds: Option<u32>,
    /// The song-name marquee, when one is up. **Not drawn by [`draw_list`]**: the host appends it
    /// after any placement ([`now_playing::append`]), because the text runs off the left of its
    /// clip, where a placement drops a draw whose origin is off the screen.
    pub now_playing: Option<now_playing::Marquee>,
    /// Each other craft as the 2048 dialect's radar places it, by grid slot (`RadarDotN` follows
    /// slot `N`); `None` hides the dot. Drawn by [`radar::dot_sprites`] on a title whose art draws
    /// the `Radar`.
    pub radar_blips: [Option<radar::Blip>; radar::DOTS],
    /// Each other craft as HD's rear-proximity indicator sees it, by grid slot; `None` for the
    /// player's own slot and slots past the field. [`proximity::nearest`] picks the one the
    /// title's [`oag_title::hud::ProximityIdle`] rule watches.
    pub proximity_craft: [Option<proximity::Candidate>; radar::DOTS],
}

impl Readout {
    /// A readout with nothing known, for a test or a race that has not started.
    #[must_use]
    pub fn blank() -> Self {
        Self { ..Self::default() }
    }

    /// How full the speed bar is, `0..=1`, against the title's
    /// [`oag_title::HudArt::speed_full_kmh`].
    #[must_use]
    pub fn speed_fraction(&self, full_kmh: f32) -> f32 {
        fraction(self.speed_kmh, full_kmh)
    }

    /// How full HD's thrust bar is, `0..=1` (the original does not clamp).
    #[must_use]
    pub fn thrust_fraction(&self) -> f32 {
        (self.thrust_percent * 0.01).clamp(0.0, 1.0)
    }

    /// How full the shield bar is, `0..=1`.
    #[must_use]
    pub fn shield_fraction(&self) -> f32 {
        shield_fraction(self.shield, self.shield_max)
    }

    /// Whether the shield bar draws forced solid red this frame rather than
    /// its own authored colour.
    ///
    /// `Hud_UpdateEnergyBar`'s threshold-plus-flash rule, confidence 82: red
    /// at or under [`oag_physics::damage::CRITICAL_PERCENT`] of the pool, or
    /// during [`Self::shield_flashing`]'s window, whichever fires first -
    /// **never a blend between the two colours by percentage**. Reusing
    /// `CRITICAL_PERCENT` rather than a second `20.0` here is deliberate:
    /// `Ship_Damage`'s energy-critical warning, the low-shield icon and this
    /// bar tint all read the same literal out of `.rodata`, and the point of
    /// naming it once is that the three cannot drift apart.
    ///
    /// **`iVar1` is identified and reproduced, 2026-09-25**: it is
    /// `HullOverlay_AbsorbWindowActive(player)`, [`Self::shield_absorbing`],
    /// and the original skips the forced-red branch *entirely* while it is
    /// set, even under the pool at 20% or a fresh hit. So absorbing always
    /// wins over a genuine drop for the colour, though not for the blink,
    /// see [`Self::shield_blinking`]. See shield.md's
    /// "`Hud_UpdateEnergyBar`: the absorb flash" section, confidence 82.
    #[must_use]
    pub fn shield_forced_red(&self) -> bool {
        !self.shield_absorbing
            && (self.shield_flashing
                || self.shield_fraction() * 100.0 <= oag_physics::damage::CRITICAL_PERCENT)
    }

    /// Whether the shield bar is inside `Hud_UpdateEnergyBar`'s shared blink
    /// accumulator this tick: the pool at or under
    /// [`oag_physics::damage::CRITICAL_PERCENT`], mid
    /// [`Self::shield_flashing`]'s post-hit window, or
    /// [`Self::shield_absorbing`] - the same three conditions ORed together
    /// that used to read as one before `iVar1` was identified (see
    /// [`Self::shield_forced_red`]). Absorbing enters this loop even though
    /// it is never forced red: the two reads are independent in the
    /// original. Confidence 80, shield.md's own reading of `hud+0x1dc`.
    #[must_use]
    pub fn shield_blinking(&self) -> bool {
        self.shield_absorbing
            || self.shield_flashing
            || self.shield_fraction() * 100.0 <= oag_physics::damage::CRITICAL_PERCENT
    }

    /// Whether [`Self::shield_blink_phase`]'s cycle is in its "on" (visible)
    /// phase this tick - `floor(t * 8.0)` even, the parity test
    /// `Hud_UpdateEnergyBar` runs on `hud+0x1dc` directly, ported rather
    /// than approximated: [`Self::shield_blink_phase`] already carries the
    /// original's own freeze-not-reset accumulator
    /// ([`shield_flash::ShieldFlash`]), so this is the same
    /// arithmetic the decompile runs on it. The rate (8 transitions/second,
    /// a 4 Hz on/off cycle) and the 50% duty cycle are read directly off the
    /// `* 8.0` and `& 1` in the decompile.
    #[must_use]
    pub fn shield_blink_phase_on(&self) -> bool {
        let phase = (self.shield_blink_phase * 8.0).floor() as i64;
        phase.rem_euclid(2) == 0
    }
}

/// How full a shield pool is, `0..=1`: [`Readout::shield_fraction`] for a pool
/// and its maximum rather than a whole readout.
#[must_use]
pub fn shield_fraction(shield: f32, shield_max: f32) -> f32 {
    fraction(shield, shield_max)
}

/// `value / full`, clamped, and zero rather than `NaN` when `full` is zero.
///
/// The zero case is not hypothetical: a shield pool is zero until a ship's
/// handling stats are loaded, and `0.0 / 0.0` would put a `NaN` into a vertex
/// buffer, which draws nothing at all rather than an empty bar.
fn fraction(value: f32, full: f32) -> f32 {
    if full <= 0.0 {
        return 0.0;
    }
    (value / full).clamp(0.0, 1.0)
}

/// How many fractional digits a time readout carries.
///
/// **The original uses both, on the same screen.** Read off a reference frame of a
/// time trial: `best` shows `0.00.00` and `current` shows `1.27.9`, so the digit
/// count differs between two widgets a few pixels apart. The running clocks show
/// tenths and the recorded best shows hundredths - which also squares with the
/// `best 1.11.08` that `docs/tools/oag-trace.md` recorded from a lap boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// `m.ss.h`, for a clock that is still running.
    Tenths,
    /// `m.ss.hh`, for a time that has been set.
    Hundredths,
}

/// Formats a tick count the way the original writes a time.
///
/// Minutes are not zero-padded, seconds and the fraction are, and the separator is
/// a full stop rather than a colon - observed as `1.11.08`, `0.50.25`, `1.27.9` and
/// `0.29.0`.
#[must_use]
pub fn format_lap_time(ticks: u64, precision: Precision) -> String {
    // Whole centiseconds by integer arithmetic, truncated as the original's
    // `(uint)(seconds * 100)` is. A float division put a tick that is an exact
    // tenth (72 ticks, 1.2 s) one hundredth under it, so 1.2 s read `1.19`
    // and the clock showed the previous tenth on every sixth tick.
    format_centiseconds(ticks.saturating_mul(100) / 60, precision)
}

/// [`format_lap_time`] from whole centiseconds, which is what the original stores a best lap in
/// (`entity+0x930`, a `u32` of hundredths): a best of `56.34` s is not a whole number of 60 Hz
/// ticks (3380.4), so a frame captured from the original carries it in this unit.
#[must_use]
pub fn format_centiseconds(centiseconds: u64, precision: Precision) -> String {
    let minutes = centiseconds / 6000;
    let whole = centiseconds / 100 % 60;
    let hundredths = centiseconds % 100;
    // Truncated rather than rounded: a lap timed at 1.11.089 has not reached
    // 1.11.09, and a clock that rounds up can show a best lap it never ran.
    match precision {
        Precision::Tenths => format!("{minutes}.{whole:02}.{}", hundredths / 10),
        Precision::Hundredths => format!("{minutes}.{whole:02}.{hundredths:02}"),
    }
}

/// Whether a rectangle lies wholly inside a screen of the given size.
///
/// Used by the layout tests rather than by the renderer: a widget that lands
/// outside is a parser bug, and the parser is the thing under test. `screen`
/// is the source's own grid - [`oag_display::space::Space::PSP`]`.size` for a PSP
/// layout, [`oag_display::space::Space::PS2`]`.size` for a PS2 one - because the
/// PS2 release authors the same five layouts in its own 640x448 grid rather
/// than the PSP's 480x272 ([`oag_display::space::SCREEN`]).
///
/// # The PS2 grid is not a flat scaling of the raw attributes, and that turns
/// out not to matter here
///
/// Checked coordinate by coordinate rather than by the extremes, the same way
/// `crates/ui/tests/frontend_grid_ground_truth.rs` checked `Skin.xml`:
/// `Data\XML\Arcade_HUD.xml` carries 141 raw `x`/`y` attribute values (69 `x`,
/// 72 `y`) on both discs, keyed by tree path rather than by document order so
/// a widget is compared against its own counterpart and not merely the next
/// value in the file. **119 of the 141 are the PSP's own value scaled by
/// 640/480 or 448/272 and rounded to an integer; 22 are not**, and this
/// re-measurement corrects an earlier one that used a weaker key and found 20
/// - see below. The 22 split cleanly:
///
/// - **18 are the nine `<Mode3D><Model>` placements** (`x` and `y` each),
///   every one of them at the PSP's own `x="-240" y="136"`, byte-identical on
///   the PS2. `Mode3D` declares `mode="orthographic"`: a projection this
///   codebase does not drive, whose own parameters (near/far, ortho extent)
///   are unrecovered, so there is no known conversion from this pair into a
///   640x448 or 480x272 screen position at all. **Moot for this function
///   regardless**: [`Model`] is not [`Sprite`] or [`Label`], so nothing here
///   ever iterates one - a model was never in scope of an on-screen check
///   before this ratio was even a question, on either console.
/// - **4 are small integer nudges that stay byte-identical across consoles**:
///   `LapTxt`'s `y="-2"`, `RearWarningMissileIcon`'s `y="-4"`,
///   `RearWarningRocketIcon`'s `y="-2"`, and `TimeDiffIcon`'s `x`, which
///   *does* move (`-35` to `-45`) but only 1.67px short of the 640/480 ratio's
///   `-46.67`, just outside this measurement's one-pixel tolerance. All four
///   sit inside an `<Item>` whose own `OffsetX`/`OffsetY` **does** scale by
///   the ratio - `RearWarningIcons` goes `OffsetX="270" OffsetY="61"` to
///   `OffsetX="360" OffsetY="100"`, exactly 640/480 and closer than a pixel to
///   448/272 - and [`Layout::from_xml`] composes the offset into the widget's
///   `rect`/`x,y` before this function ever sees it. A pixel or two of
///   uncorrected nudge on a widget whose enclosing offset already moved it
///   most of the way is not enough to push any of the four off a screen nearly
///   a third larger; [`crate::tests`] and the ground-truth sweep below
///   confirm none does.
///
/// So, measured against the **composed** rect every [`Sprite`] and [`Label`]
/// actually carries - not the raw per-attribute values above - every
/// screen-positioned widget across all five layouts lands inside both the PSP's
/// 480x272 and the PS2's 640x448, and this function needed nothing beyond the
/// `screen` parameter to check either. See
/// `crates/raceplay/tests/hud_layout_ground_truth.rs`'s PS2 sweep.
///
/// **What the previous version of this comment got wrong.** It attributed a
/// `y="-4"` "predicted -7" to `TimeDiffIcon`, which authors no such value in
/// any shipped layout - `TimeDiffIcon`'s own `y` is `0` on both discs, and the
/// `-4` belongs to `RearWarningMissileIcon` instead. That is a second, later
/// instance of exactly the failure mode `frontend_grid_ground_truth.rs`'s own
/// header warns about: a positional diff without a keyed path can pair a
/// widget with the wrong counterpart and blame the space for what is really a
/// bookkeeping error. Corrected 2026-09-05 by walking the tree with the same
/// [path, `#n`-suffixed]-keyed scheme `frontend_grid_ground_truth.rs` uses for
/// `Skin.xml`, rather than reading the two files' coordinates in parallel by
/// eye.
///
/// `Skin.xml`'s own `<Animation><Key>` carries `x`/`y` that are a *travel* and
/// are byte-identical on both consoles for the same reason the `<Mode3D>`
/// numbers are: a value authored against something other than the widget grid
/// has no reason to move when the grid does. **`x` does not mean one thing**
/// in this dialect, and anything reading a coordinate has to know which kind
/// it holds - but for the on-screen check specifically, every non-grid `x`/`y`
/// this file has found also happens to live somewhere [`inside_screen`]'s two
/// callers never look: inside a `<Model>` this module does not iterate, or
/// swamped by an `<Item>` offset that does scale.
#[must_use]
pub fn inside_screen(rect: [f32; 4], screen: (f32, f32)) -> bool {
    rect[0] >= 0.0
        && rect[1] >= 0.0
        && rect[0] + rect[2] <= screen.0
        && rect[1] + rect[3] <= screen.1
}

#[cfg(test)]
mod bar_model_tests;
#[cfg(test)]
mod bar_tip_tests;
#[cfg(test)]
mod campaign_event_tests;
#[cfg(test)]
mod curve_bar_tests;
#[cfg(test)]
mod ext_draw_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod pickup_fade_tests;
#[cfg(test)]
mod pickup_look_tests;
#[cfg(test)]
mod pickup_model_tests;
#[cfg(test)]
mod radar_tests;
#[cfg(test)]
mod readout_tests;
#[cfg(test)]
mod rear_marker_tests;
#[cfg(test)]
mod reticle_tests;
#[cfg(test)]
mod shield_tests;
#[cfg(test)]
mod sprite_pack_tests;
#[cfg(test)]
mod state_2048_tests;
#[cfg(test)]
mod sub_weapon_tests;
#[cfg(test)]
mod svg_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod zone_tests;

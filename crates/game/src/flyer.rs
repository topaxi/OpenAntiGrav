//! The 3-D flyer card behind HD/Fury's `Grid Selection`: decoded off the disc
//! once, put on the GPU the first time a grid shows it, and drawn by the same
//! [`crate::preview::Preview`] pass a circuit's outline ribbon uses.
//!
//! Nothing here is a second mesh-in-menu mechanism. [`crate::preview::model`]
//! learned the PS3 `.vex` + `.rcsmodel` pair (it could only read a PSP or PS2
//! `.vex` before, which is why HD's own `preview_meshes` is `false`), and
//! [`crate::preview::Preview::draw_matrices`] is `draw_mode3d`'s second half
//! with the camera passed in. This module adds the things specific to a
//! flyer: which entries to read ([`oag_ui_screens::campaign::flyer`]), what the card
//! shows ([`clip`]) and where it stands ([`flyer_view_projection`]).
//!
//! # What a card is
//!
//! **A flat picture of the flyer's own scene, turned on the screen.** Every
//! flyer authors a camera (`camera1`, [`oag_vex::camera`]) and is composed for
//! it; the Fury cards are stacks of layers 28 units deep and every card's
//! elements overhang its frame. RPCS3 shows the camera's image on a rectangle
//! and nothing beyond it - the picture behind the reading is in [`clip`] - so
//! the scene is flattened through its own camera and cut to the card, and the
//! card is a rectangle in 3-D.
//!
//! # Authored versus chosen
//!
//! **Authored**: which model (`Data/FE/Flyers/<FlyerName>/flyer.vex`), the
//! widget's `OriginX`/`OriginY`, `nearZ`/`farZ`, the flyer's own camera
//! position, and the materials and textures, which come from the disc's own
//! `.rcsmaterial`s. **Measured** off the executable and confirmed by fitting:
//! the widget's vertical field of view, [`FOV_Y`].
//!
//! **Chosen, not measured**, each fitted to settled RPCS3 frames of `Grid
//! Selection` - two Fury tiers and four base tiers, jointly, mean correlation
//! 0.91: the grid card's [`GRID_POSE`], its height [`CARD_HEIGHT`], and how much of
//! the camera's image it shows ([`HD_WINDOW`], [`FURY_WINDOW`]). The widget's own `x y z`,
//! `RotY` and pivot describe a start pose (as radians `RotY="1.5"` is an 86
//! degree turn, which no settled frame shows) and the native code that settles
//! them is unread.
//!
//! **The card's level and glow are the front end's bloom chain's**, where the Fury
//! style's backdrop runs one: the card is drawn into the scene that chain reads
//! ([`Layer::Scene`]), as the original draws it before its resolve, so the adapted
//! exposure and the bloom are what a player sees on it.
//!
//! **Not drawn**: the card's body colour under the picture, the flip to `flyer_back.vex` (which `Cell Selection` draws face-on, [`CELL_POSE`], with no flip), the elements
//! animating, and the light: Fury's cards are lit by `simpletexture*`
//! programs whose light direction and colours (`0x02df31e5`, `0x2dba643d`,
//! `0x81db67ea`) are not bound here, so every card is drawn at its own texture
//! colours.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use oag_core::math::{Mat4, Vec3, camera};
use oag_display::space::Space;
use oag_mesh::mesh::Model;
use oag_mesh_render::mesh_render::Anisotropy;
use oag_title::campaign::CardPlace;
use oag_ui::frontend::Draw;
use oag_ui_screens::campaign::flyer::{self, FlyerWidget};

use crate::preview::{CardTint, Preview};
use crate::render::{Renderer, SCENE_LAYER_FORMAT, SceneLayer};

mod clip;
mod order;
mod shell;

pub use shell::Shell;

/// The vertical field of view the card is seen at, radians: **1.0,
/// measured**. `Flyer_Item`'s render function (`0x001a2510`) builds its
/// projection from `tanf(0.5)`, a literal in the executable, and a planar fit
/// with the focal length free lands on 0.90 to 1.03 rad on four base frames.
pub const FOV_Y: f32 = 1.0;

/// The card's height, in the units [`GRID_POSE`] is written in. **Chosen**; 66.6 is
/// what `00_flyer.vex`'s `cardShape` spans.
pub const CARD_HEIGHT: f32 = 66.6;

/// The moment of a card's own animation it is drawn at, seconds. **Chosen**:
/// inside the widget's own idle loop (the constructor at `0x001a2060` holds
/// `6.0` and `3.0`, and the draw at `0x001a2510` wraps a time past `6.0` back
/// by 3), after the elements are in, with `10_impact`'s ship assembled, and
/// before the glitch a Fury card flashes at the end of its four-second loop.
pub const SETTLED_SECONDS: f32 = 3.0;

/// Where the card's clock wraps and where it wraps to, seconds: `Flyer_Item`'s `+0x234`
/// and `+0x238` (`0x001a2060`). A clock at or past the first goes round by the difference,
/// so a running card lives in `[LOOP_START_SECONDS, LOOP_END_SECONDS)`
/// (`docs/ghidra/functions/ps3-hdfury-eu/flyer-item.md`, `FlyerItem_Render`).
pub const LOOP_END_SECONDS: f32 = 6.0;
/// See [`LOOP_END_SECONDS`].
pub const LOOP_START_SECONDS: f32 = 3.0;

/// The clock a card is drawn at for `seconds` on the model's time: one at or past
/// [`LOOP_END_SECONDS`] is taken round into `[LOOP_START_SECONDS, LOOP_END_SECONDS)`, as
/// `FlyerItem_Render` does a frame at a time; one before it is the card's own and passes.
#[must_use]
pub fn card_clock(seconds: f32) -> f32 {
    if seconds < LOOP_END_SECONDS {
        return seconds;
    }
    let period = LOOP_END_SECONDS - LOOP_START_SECONDS;
    LOOP_START_SECONDS + (seconds - LOOP_START_SECONDS).rem_euclid(period)
}

/// How the card stands in front of the widget's camera: turned about its
/// vertical axis, and moved from straight ahead.
///
/// **Chosen, not measured.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Turn about the card's vertical axis, radians. Negative brings the
    /// card's right edge toward the camera, which is how every settled RPCS3
    /// frame shows it (the right edge is the taller one).
    pub yaw: f32,
    /// Where the card's centre is: `(x right, y up, z)` with `z` negative in
    /// front of the camera, in the card's own units.
    pub offset: [f32; 3],
}

/// `Grid Selection`'s settled pose: one for every card, base campaign and Fury
/// alike.
///
/// **Chosen, not measured.** Fitted jointly on two Fury frames and four base
/// frames, each frame a flat warp of the card's own camera image against the
/// RPCS3 frame: yaw -0.289, centre 22.0 units right and 111.1 in front, all
/// six frames within 0.87 to 0.94 correlation. It puts the card's left edge at
/// authored column 747, where every settled RPCS3 frame puts it (750).
pub const GRID_POSE: Pose = Pose {
    yaw: -0.289,
    offset: [22.0, 0.0, -111.1],
};

/// `Cell Selection`'s card: the grid's flyer seen from behind, face-on, filling
/// the screen's frame.
///
/// **Measured rectangle, derived pose.** The settled RPCS3 frame puts the card
/// at authored columns 165 to 1756 and rows 139 to 937 of the 1920 by 1080 grid
/// (the `GridTopBar` rule inside it spans 190 to 1690 and the frame's own
/// `Bracket` on `Campaign Selection` 160 to 1755, which brackets the same
/// area) - centred on the screen, 1.994 wide for its height. A card
/// [`CARD_HEIGHT`] tall at [`FOV_Y`] fills 798 of the grid's 1080 rows at a
/// distance of `33.3 / (tan 0.5 * 798 / 1080)` = 82.5 units, so the pose is
/// straight ahead at that distance: nothing in it is fitted by eye.
pub const CELL_POSE: Pose = Pose {
    yaw: 0.0,
    offset: [0.0, 0.0, -82.5],
};

/// The tangent of half the vertical field of view of the camera's image the
/// base campaign's cards show - how much of what the flyer's camera sees fits
/// on the card. **Chosen, not measured**: fitted on four base frames (0.346,
/// 680 pixels of a 1080-tall picture). The camera frames the artwork, not the
/// backing plane: on `04_vertigo` the elements run to `+-48` units and the
/// window is `+-48.9` wide at the picture's own depth.
pub const HD_WINDOW: f32 = 0.346;

/// The same for Fury's cards and the two `Campaign Selection` cards.
/// **Chosen, not measured**: 0.321 fitted on two Fury frames, and 0.319 from
/// `hd_campaign`'s own geometry, whose 22.2 by 20.4 background sits 32 units
/// from its camera and is exactly the picture's height at 0.319.
///
/// The camera's `+0x20` word moves with the two windows (`0x4f15` and `0x4a2c`
/// against 0.346 and 0.321) but not with the campaign cards' (`0x3621`, which
/// the same proportionality would put at 0.236), so it is not what sets them.
pub const FURY_WINDOW: f32 = 0.321;

/// The window of a back card's camera image the card shows, and how much wider
/// than its camera's aspect it is drawn. **Chosen, not measured** (see the
/// `Cell Selection` section of `docs/ui/campaign-screens.md`).
pub const BACK_WINDOW: f32 = 0.321;
pub const BACK_STRETCH: f32 = 1.2965;

/// How much wider than its camera's aspect the two `Campaign Selection`
/// cards are drawn: **chosen, not measured**. On RPCS3's frames they stand
/// 800 by 710 authored pixels (aspect 1.13) where the camera's `+0x1c` says
/// 1.083, and the wordmark on `Fury`'s is 5 percent wider than the picture at
/// the camera's aspect makes it, so the picture is stretched, not shown wider.
pub const CAMPAIGN_STRETCH: f32 = 1.048;

/// Which of a flyer's two models a card is: `flyer.vex` or `flyer_Back.vex`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// `Grid Selection` and `Campaign Selection` draw this one.
    Front,
    /// `Cell Selection` draws this one, face-on ([`CELL_POSE`]).
    Back,
}

impl Side {
    /// The archive entry of `flyer`'s model on this side.
    fn entry(self, flyer: &str) -> String {
        match self {
            Self::Front => flyer::front_entry(flyer),
            Self::Back => flyer::back_entry(flyer),
        }
    }

    /// What a side's card is stored under: a front card by the bare name.
    fn key(self, flyer: &str) -> String {
        match self {
            Self::Front => flyer.to_string(),
            Self::Back => format!("{flyer}/back"),
        }
    }
}

/// What one of Fury's grid cards is multiplied by, in encoded values, **where no
/// tone stage draws it** ([`Layer::Page`]): a stand-in for the exposure the original
/// applies, **chosen, not measured**. The original draws the card into the scene its
/// bloom chain reads, so the level is that chain's adapted exposure plus its bloom,
/// which follows the card: live it reads 2.2 to 2.5 on `09_blitzed`, 3.0 to 3.3 on
/// the next three grids, in linear light
/// (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The flyer
/// card is drawn before the resolve"). On the Fury style the card goes through
/// that chain ([`Layer::Scene`]) and this is not applied.
pub const FURY_GAIN: f32 = 2.0;

/// The base campaign's eight grid cards, front and back, on [`Layer::Page`]: none.
/// Their pages are bright enough that the original's exposure sits at its floor of
/// 1 (read live: adapted luma 0.22 and 0.47 against the 0.086 the floor starts at).
pub const BASE_GAIN: f32 = 1.0;

/// The two `Campaign Selection` cards on [`Layer::Page`]: none, the same floor
/// (adapted luma 0.12 with Fury chosen, 0.25 with `HD`).
pub const CAMPAIGN_GAIN: f32 = 1.0;

/// Where a card is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// Over the page, at its texel colours times the card's gain: a title or style
    /// with no tone stage behind its menus.
    Page,
    /// Into the scene the Fury backdrop's bloom chain reads
    /// ([`crate::render::SceneLayer`]), at its texel colours: the chain's exposure
    /// and bloom are the card's level, as they are in the original.
    Scene,
}

/// The colour multiplier of the focused `Campaign Selection` card: none.
pub const FOCUSED_TINT: CardTint = CardTint::NONE;

/// What the screen's update (`0x00214238`) hands the unfocused flyer widget's
/// colour setter (`0x001d33f0`): `0xff505050` against `0xffffffff` on the
/// focused one, every frame, and the setter writes it as a material instance
/// parameter. Read in Ghidra, confidence 85; that it multiplies the card's
/// texels is 60 (the shader that consumes it is unread).
pub const UNFOCUSED_COLOUR: u32 = 0xff50_5050;

/// What the unfocused card is multiplied by on the frame. The picture's
/// factor is **chosen, fitted, no confidence**: medians over the panel (texel
/// white) and the teal stripe on RPCS3's `Campaign Selection` frame give one
/// factor on both, `(0.596, 0.596, 0.541)`, so it is a plain multiply with no
/// offset. It is about 1.9 times [`UNFOCUSED_COLOUR`]'s `80 / 255` and warm on
/// blue; the extra is presumably the light of the card's lit material, which
/// nothing has found (as on Fury's grid cards). The reflection's is
/// [`UNFOCUSED_COLOUR`] itself: the frame's reflection under `HD` is about
/// half of what the picture's factor leaves, which is `80 / 255`.
pub const UNFOCUSED_TINT: CardTint = CardTint {
    front: [0.596, 0.596, 0.541],
    mirror: [80.0 / 255.0; 3],
};

/// One card to load: a flyer's model, the window of its camera's image it
/// shows and how much wider than its camera's aspect it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct CardSpec {
    /// The `FlyerName`.
    pub flyer: String,
    /// Which model.
    pub side: Side,
    /// [`HD_WINDOW`] or [`FURY_WINDOW`].
    pub window: f32,
    /// `1.0` or [`CAMPAIGN_STRETCH`].
    pub stretch: f32,
    /// [`FURY_GAIN`], [`BASE_GAIN`] or [`CAMPAIGN_GAIN`]: what the card's texels are
    /// multiplied by on [`Layer::Page`].
    pub gain: f32,
    /// Play the UV keys the card's `.vex` authors per mesh, on a PS4 or Vita card.
    ///
    /// Set for the `Campaign Selection` cards, where the original frame shows the
    /// keyed art (`docs/ui/campaign-screens.md`, "Omega: `Campaign Selection`"). The grid
    /// cards stay as built until a frame of theirs measures it.
    pub keyed: bool,
}

/// One card on a screen: which flyer, seen through which widget, in which pose.
#[derive(Debug, Clone, PartialEq)]
pub struct Show {
    /// The flyer's `FlyerName`: `01_uplift`, `fury_campaign`.
    pub flyer: String,
    /// Which of its two models.
    pub side: Side,
    /// The `<Flyer>` widget that places it: `FlyerModel`,
    /// `FuryCampaignFlyerModel`.
    pub widget: String,
    /// Where it stands.
    pub pose: Pose,
    /// The colour multiplier the card is drawn with: [`FOCUSED_TINT`] or, for
    /// the unselected `Campaign Selection` card, [`UNFOCUSED_TINT`].
    pub tint: CardTint,
}

impl Show {
    /// What the card is stored under in [`Flyers`].
    fn key(&self) -> String {
        self.side.key(&self.flyer)
    }
}

/// The pose of a `Campaign Selection` card, from its widget's own numbers.
///
/// **Authored, with three things chosen**: the widget's `orthoScale` (`0.75`)
/// scales its placement, so the card stands `z / scale` in front of the
/// camera (70 / 0.75 = 93.3 units), turned by `RotY` about a pivot
/// `RotationCentreOffsetX / scale` beside its centre (`+-40`), and its
/// `y` of `-33.3` puts the card's centre 11.1 units under the axis. The
/// unselected card turns by `RotY` (`0.6` on Fury's, `-0.6` on `HD`'s) and the
/// selected one faces the camera, which is **chosen**: that reading fits the
/// RPCS3 frames where Fury's card faces front and `HD`'s is turned when Fury
/// is selected and the reverse when `HD` is, but the widget authors only the
/// turned pose. The half card height in the `y` is the placeholder's own
/// (`cardShape` runs from `0` up by 66.6, so `-33.3` centres it - read from
/// the header's bounds, not yet decoded).
#[must_use]
pub fn campaign_pose(widget: &FlyerWidget, selected: bool) -> Pose {
    campaign_pose_at(widget, widget_place(widget, selected))
}

/// Where a `Campaign Selection` card settles by its widget's own numbers: facing the camera when
/// selected, turned by the widget's `RotY` otherwise. The screen's setup writes the same values
/// on HD (`0x00213d88`).
fn widget_place(widget: &FlyerWidget, selected: bool) -> CardPlace {
    CardPlace {
        position: widget.position,
        yaw: if selected { 0.0 } else { widget.rotation[1] },
    }
}

/// [`campaign_pose`] with the card at `place` rather than at rest: the pivot
/// composition the widget's render does every frame, so the card swings about
/// its own `RotationCentreOffsetX` as the yaw moves.
///
/// Lengths are the widget's, a card's height is [`CARD_HEIGHT`] scaled by its
/// `orthoScaleY`: dividing by that puts both in the card's own units. (The
/// `orthoScaleX` beside it only narrows the card, on Omega.)
#[must_use]
pub fn campaign_pose_at(widget: &FlyerWidget, place: CardPlace) -> Pose {
    let scale = widget.ortho_scale.map_or(1.0, |scale| scale[1]);
    let [x, y, z] = place.position.map(|length| length / scale);
    let pivot = widget.rotation_centre_offset_x / scale;
    // The card's centre is `pivot` from the pivot; turning it about the
    // pivot moves it by `pivot - R(yaw) * pivot`.
    let offset = [
        x + pivot - pivot * place.yaw.cos(),
        y + CARD_HEIGHT / 2.0,
        z + pivot * place.yaw.sin(),
    ];
    Pose {
        yaw: place.yaw,
        offset,
    }
}

/// How fast a `Campaign Selection` card swings: each frame the screen's update
/// (`0x00214238`, with `0x002137c0`) moves the widget's six placement floats
/// toward their target by `dt * rate`, the `rate` set when the selection changes
/// to `|current - target| * 5.0` (the literal at `0x008afdb4`), so a swing takes
/// `1 / 5` s at a constant speed whatever its length, and a value within
/// [`SWING_SNAP`] of its target is set to it (`DAT_008afd50`, `0.05`). Confidence
/// 85. The four that differ between the two states on either title are modelled: `x y z` and
/// `RotY`. Omega's update (`0x0153f180`) is the same.
pub const SWING_RATE: f32 = 5.0;

/// How close to their targets a swinging card's floats all are when it is set to them.
pub const SWING_SNAP: f32 = 0.05;

/// The `Campaign Selection` cards in flight: where each is now, and the speed it
/// is moving at toward the selection's place, one of each per campaign in
/// `campaignList` order.
#[derive(Debug, Clone, PartialEq)]
pub struct CardSwing {
    selected: oag_ui_screens::campaign::selection::Campaign,
    /// `[x, y, z, RotY]` of each card.
    state: Vec<[f32; 4]>,
    rate: Vec<[f32; 4]>,
}

impl CardSwing {
    /// The swing as drawn `alpha` of the way from `before` (one 60 Hz step earlier) to now:
    /// each card's place between the two, `self` itself at `1.0`.
    #[must_use]
    pub fn between(&self, before: &Self, alpha: f32) -> Self {
        let mut drawn = self.clone();
        if alpha >= 1.0 || before.state.len() != self.state.len() {
            return drawn;
        }
        for (value, then) in drawn.state.iter_mut().zip(&before.state) {
            for (value, then) in value.iter_mut().zip(then) {
                *value = then + (*value - then) * alpha;
            }
        }
        drawn
    }
}

/// One campaign's card on `Campaign Selection`: the flyer folder it is drawn
/// from and the `<Flyer>` widget that places it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignCard {
    /// `fury_campaign`, `2048_campaign`.
    pub flyer: String,
    /// `FuryCampaignFlyerModel`.
    pub widget: String,
}

/// The camera and model matrices for the card on `space`'s grid.
///
/// - **Projection**: a symmetric perspective frustum at [`FOV_Y`] and the
///   display's own aspect, with the widget's authored `nearZ`/`farZ`.
/// - **View**: none - the card stands in front of the widget's camera at
///   `pose.offset`.
/// - **`OriginX`/`OriginY`**: the screen point the optical axis passes
///   through, as a post-projection shift from the grid's centre. On `Grid
///   Selection` that is `(960, 540)`, the centre of the 1920 by 1080 grid, so
///   no shift at all; `Campaign Selection`'s pair author `(640, 450)` and
///   `(1280, 450)`. **Chosen, not measured**: that these are absolute
///   positions rather than offsets as `Mode3D`'s are - the two readings
///   agree on `Grid Selection`'s own numbers.
/// - **Model**: the card turned by the widget's authored `RotX` (`0.0`) and
///   `pose.yaw`, then moved by `pose.offset`.
///
/// **The widget's own `x y z`, `RotY` and `RotationCentreOffsetX` are read and
/// not applied** - see the module doc.
#[must_use]
pub fn flyer_view_projection(widget: &FlyerWidget, space: Space, pose: Pose) -> (Mat4, Mat4) {
    let [near, far] = widget.depth;
    let projection = camera::perspective(FOV_Y, space.display_aspect, near, far);
    let shift = Vec3::new(
        2.0 * widget.origin[0] / space.size.0 - 1.0,
        1.0 - 2.0 * widget.origin[1] / space.size.1,
        0.0,
    );
    let view_projection = Mat4::from_translation(shift) * projection;
    let model = Mat4::from_translation(Vec3::from(pose.offset))
        * Mat4::from_rotation_x(widget.rotation[0])
        * Mat4::from_rotation_y(pose.yaw);
    (view_projection, model)
}

/// The textures of the effects a Fury card plays over itself: the crash-screen
/// glitch panel and its noise bars, the rings and the flashes.
///
/// **Not drawn, on purpose.** Each is a quad textured through a material that
/// takes its UV offset and scale (`simpletextureandtexturealphauvoffsetscale`)
/// or its alpha from a parameter the native code animates, and drawn with
/// those parameters at rest they come out as solid white discs, white bars and
/// a brown static panel where RPCS3 shows nothing at all at three different
/// moments of the card's loop. An effect whose driver is unread is left
/// absent rather than drawn wrong.
const UNREAD_EFFECTS: [&str; 5] = [
    "loops",
    "flashes",
    "noise_bar",
    "failscreen",
    "crash_screen",
];

/// Removes every draw that samples one of [`UNREAD_EFFECTS`]. `textures` is
/// the `.gtf` path of each texture slot, in order.
fn hide_effects(model: &mut Model, textures: &[String]) {
    let hidden = |draw: &oag_mesh::mesh::DrawCall| {
        draw.texture
            .and_then(|slot| textures.get(slot))
            .is_some_and(|path| {
                let path = path.to_ascii_lowercase();
                UNREAD_EFFECTS.iter().any(|effect| path.contains(effect))
            })
    };
    model.draws.retain(|draw| !hidden(draw));
    model.alpha_tested_draws.retain(|draw| !hidden(draw));
    model.transparent_draws.retain(|draw| !hidden(draw));
}

/// A decoded card waiting for the moment of its own animation it is drawn at:
/// [`Flyers::card_seconds`] is not known when the card is read.
struct Pending {
    model: Model,
    camera_to_world: [f32; 16],
    window: f32,
    stretch: f32,
    half: [f32; 2],
    side: Side,
    shell: Arc<Option<shell::Shell>>,
}

impl Pending {
    /// The card as the screen draws it `seconds` into its animation: every node
    /// at its pose then, the scene flattened through the card's camera and cut to
    /// the card's outline, with its reflection under a front.
    fn build(self, seconds: f32) -> Model {
        let Self {
            mut model,
            camera_to_world,
            window,
            stretch,
            half,
            side,
            shell,
        } = self;
        clip::bake(&mut model, seconds);
        clip::flatten(&mut model, &camera_to_world, window, CARD_HEIGHT, stretch);
        match &*shell {
            Some(shell) => {
                let outline = stretched(&shell.outline, half[0] / shell.half_size[0]);
                match side {
                    Side::Front => {
                        clip::clip_to_shape(&mut model, &outline);
                        clip::reflect(&mut model, shell.fade);
                    }
                    // The back's outline is the front's seen from the other
                    // side, and RPCS3 draws no reflection under it.
                    Side::Back => {
                        clip::clip_to_shape(&mut model, &mirrored(&outline));
                    }
                }
            }
            None => clip::clip(&mut model, [-half[0], -half[1], half[0], half[1]]),
        }
        model
    }
}

/// Where a card sits on its rectangle: half its width and height, card units, and
/// its [`CardSpec::gain`].
#[derive(Debug, Clone, Copy)]
struct Placement {
    half_size: [f32; 2],
    gain: f32,
}

/// The card's outline widened by `stretch`.
fn stretched(outline: &[[[f32; 2]; 3]], stretch: f32) -> Vec<[[f32; 2]; 3]> {
    outline
        .iter()
        .map(|triangle| triangle.map(|[x, y]| [x * stretch, y]))
        .collect()
}

/// `outline` turned about the card's vertical axis: the back face.
fn mirrored(outline: &[[[f32; 2]; 3]]) -> Vec<[[f32; 2]; 3]> {
    outline
        .iter()
        .map(|triangle| triangle.map(|[x, y]| [-x, y]))
        .collect()
}

/// Every flyer card a campaign screen can show, decoded and waiting.
///
/// The card caches sit behind `RefCell`s so a stage that only holds the
/// campaign by shared reference (`MenuStage::render` reads it through
/// `self.campaign.as_ref()` for the whole of a frame) can still build a card's
/// GPU state the first time a grid shows it.
pub struct Flyers {
    /// Every `<Flyer>` widget the screen file authors, by name.
    widgets: HashMap<String, FlyerWidget>,
    /// Decoded, not yet on the GPU, by `FlyerName`.
    waiting: RefCell<HashMap<String, Pending>>,
    /// On the GPU, by `FlyerName` and the format of the target it was built for: the
    /// page's, or the scene layer's.
    cards: RefCell<HashMap<(String, wgpu::TextureFormat), Preview>>,
    /// The rectangle of each card, by `FlyerName`.
    placed: HashMap<String, Placement>,
    /// The cards `Campaign Selection` shows, one per campaign in its
    /// `campaignList` order; empty on a title with no such screen.
    campaigns: Vec<CampaignCard>,
    /// [`oag_title::campaign::Campaign::selection_cards`].
    placement: Option<oag_title::campaign::SelectionCards>,
    /// Where `Grid Selection`'s card stands: [`GRID_POSE`] unless the title's
    /// own pose says otherwise.
    pub grid_pose: Pose,
    /// Set by whoever opens the campaign, from the session's own setting.
    pub anisotropy: Anisotropy,
    /// The menu previews' shader and pipelines, which every card after the first is built from.
    pub(crate) pipelines: crate::app::picker_stage::SharedPipelines,
    /// The moment of its own animation a card is built at, seconds: [`SETTLED_SECONDS`],
    /// or what a capture pins it to (`--menu-model-seconds`). Read when a card is first
    /// drawn, so it is set before the card is.
    pub card_seconds: f32,
    /// One line per card that would not read, for the loader's log.
    pub report: Vec<String>,
    /// How many GPU cards [`Self::draw`] has built, counting each name once per target format.
    builds: std::cell::Cell<usize>,
}

impl std::fmt::Debug for Flyers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Flyers")
            .field("widgets", &self.widgets.len())
            .field("waiting", &self.waiting.borrow().len())
            .field("cards", &self.cards.borrow().len())
            .finish_non_exhaustive()
    }
}

impl Flyers {
    /// Decodes the front of every flyer `cards` names through `archives`.
    ///
    /// A card that will not read or decode, or whose `.vex` authors no camera,
    /// is reported and left out, which draws nothing for that grid - never
    /// another grid's card in its place.
    #[must_use]
    pub fn load(
        archives: &mut oag_assets::Archives,
        widgets: Vec<FlyerWidget>,
        cards: &[CardSpec],
    ) -> Self {
        let mut waiting = HashMap::new();
        let mut pictures = crate::preview::psp2_scene::Pictures::new();
        let mut placed = HashMap::new();
        let mut report = Vec::new();
        // The card's own shape and reflection. Without them a card is a plain
        // rectangle with no reflection, and the loader says so.
        let shell = Arc::new(match shell::Shell::load(archives) {
            Ok(shell) => Some(shell),
            Err(error) => {
                report.push(format!(
                    "{}: {error:#} - cards are plain rectangles with no reflection",
                    shell::ENTRY
                ));
                None
            }
        });
        for CardSpec {
            flyer,
            side,
            window,
            stretch,
            gain,
            keyed,
        } in cards
        {
            let name = &side.key(flyer);
            if waiting.contains_key(name) {
                continue;
            }
            let entry = side.entry(flyer);
            let camera = archives
                .read_name(&entry)
                .ok()
                .and_then(|blob| oag_vex::camera::cameras(&blob).into_iter().next());
            let Some(camera) = camera else {
                report.push(format!("{entry}: no Camera node - no flyer is drawn"));
                continue;
            };
            match crate::preview::psp2_scene::model_named(archives, &entry, *keyed, &mut pictures) {
                Ok((mut model, textures)) => {
                    hide_effects(&mut model, &textures);
                    // Fury's cards are lit by `simpletexture*` programs
                    // (`(ambient + saturate(N.L) * sun) * texture`), the base
                    // campaign's are not (`basicnonalpha` is `TEX` then `MOV`,
                    // `basicalpha` and `scrollingalpha` add a second `TEX` for
                    // the alpha) - read off their microcode with
                    // `scripts/ps3-microcode.py`. What feeds the light is a
                    // native write nobody has found, so both are drawn unlit
                    // (`lit = 0`, this renderer's name for that): left at 1 a
                    // card is multiplied by the stand-in two-light rig and
                    // comes out at about 0.4 of its own colours.
                    for vertex in &mut model.vertices {
                        vertex.lit = 0.0;
                        vertex.colour = [1.0; 4];
                    }
                    model.vertex_colour_is_light = false;
                    // The card is as wide as its camera's aspect makes it (times
                    // `stretch`): the shell's outline, a 1.54 rectangle, is
                    // widened or narrowed to that - by nothing on the base and
                    // Fury grids, whose cameras say 1.54, and to 0.74 on the
                    // squarer campaign cards.
                    let half_width = camera.value_1c * CARD_HEIGHT / 2.0 * stretch;
                    let half = [half_width, CARD_HEIGHT / 2.0];
                    placed.insert(
                        name.clone(),
                        Placement {
                            half_size: half,
                            gain: *gain,
                        },
                    );
                    waiting.insert(
                        name.clone(),
                        Pending {
                            model,
                            camera_to_world: camera.to_world,
                            window: *window,
                            stretch: *stretch,
                            half,
                            side: *side,
                            shell: Arc::clone(&shell),
                        },
                    );
                }
                Err(error) => report.push(format!("{entry}: {error:#} - no flyer is drawn")),
            }
        }
        Self {
            widgets: widgets
                .into_iter()
                .map(|widget| (widget.name.clone(), widget))
                .collect(),
            waiting: RefCell::new(waiting),
            cards: RefCell::new(HashMap::new()),
            placed,
            campaigns: Vec::new(),
            placement: None,
            grid_pose: GRID_POSE,
            anisotropy: Anisotropy::default(),
            pipelines: crate::app::picker_stage::SharedPipelines::default(),
            card_seconds: SETTLED_SECONDS,
            report,
            builds: std::cell::Cell::new(0),
        }
    }

    /// Names the cards `Campaign Selection` shows, in `campaignList` order, and
    /// where the title puts them (`None`: where their widgets do).
    #[must_use]
    pub fn with_campaigns(
        mut self,
        campaigns: Vec<CampaignCard>,
        placement: Option<oag_title::campaign::SelectionCards>,
    ) -> Self {
        self.campaigns = campaigns;
        self.placement = placement;
        self
    }

    /// The card `Grid Selection` shows for the flyer named `flyer`.
    #[must_use]
    pub fn grid_show(&self, flyer: &str) -> Show {
        Show {
            flyer: flyer.to_string(),
            side: Side::Front,
            widget: flyer::GRID_WIDGET.to_string(),
            pose: self.grid_pose,
            tint: FOCUSED_TINT,
        }
    }

    /// The card `Cell Selection` shows for the flyer named `flyer`: the back
    /// of the grid's own flyer, through the same widget as [`Self::grid_show`].
    #[must_use]
    pub fn cell_show(flyer: &str) -> Show {
        Show {
            flyer: flyer.to_string(),
            side: Side::Back,
            widget: flyer::GRID_WIDGET.to_string(),
            pose: CELL_POSE,
            tint: FOCUSED_TINT,
        }
    }

    /// The cards `Campaign Selection` shows with `selected` chosen: each
    /// through its own widget, the chosen one facing the camera and the others
    /// turned as their widgets author them ([`campaign_pose`]). Empty when a
    /// widget is missing.
    #[must_use]
    pub fn selection_shows(
        &self,
        selected: oag_ui_screens::campaign::selection::Campaign,
    ) -> Vec<Show> {
        self.swing_shows(&self.swing_settled(selected))
    }

    /// The `[x, y, z, RotY]` each campaign's card settles at with `selected` chosen: the title's
    /// own places where it has them, else each widget's.
    fn targets(&self, selected: oag_ui_screens::campaign::selection::Campaign) -> Vec<[f32; 4]> {
        let placed = self
            .placement
            .and_then(|cards| cards.places.get(selected.index()));
        self.campaigns
            .iter()
            .enumerate()
            .map(|(index, card)| {
                let place = placed
                    .and_then(|places| places.get(index).copied())
                    .or_else(|| {
                        let widget = self.widgets.get(&card.widget)?;
                        Some(widget_place(widget, index == selected.index()))
                    });
                place.map_or(
                    [0.0; 4],
                    |CardPlace {
                         position: [x, y, z],
                         yaw,
                     }| [x, y, z, yaw],
                )
            })
            .collect()
    }

    /// Whether every card of `swing` stands where its selection puts it.
    #[must_use]
    pub fn at_rest(&self, swing: &CardSwing) -> bool {
        swing.state == self.targets(swing.selected)
    }

    /// A swing at rest on `selected`: every card where it settles.
    #[must_use]
    pub fn swing_settled(
        &self,
        selected: oag_ui_screens::campaign::selection::Campaign,
    ) -> CardSwing {
        CardSwing {
            selected,
            state: self.targets(selected),
            rate: vec![[0.0; 4]; self.campaigns.len()],
        }
    }

    /// Advances `swing` by `dt` seconds toward `selected`'s pose. A change of
    /// selection sets each float's speed from how far it has to go, as the
    /// original's update does ([`SWING_RATE`]).
    pub fn step_swing(
        &self,
        swing: &mut CardSwing,
        selected: oag_ui_screens::campaign::selection::Campaign,
        dt: f32,
    ) {
        let targets = self.targets(selected);
        let changed = swing.selected != selected;
        swing.selected = selected;
        for ((state, rate), target) in swing.state.iter_mut().zip(&mut swing.rate).zip(targets) {
            for ((value, rate), target) in state.iter_mut().zip(rate.iter_mut()).zip(target) {
                if changed {
                    *rate = (*value - target).abs() * SWING_RATE;
                }
                let gap = target - *value;
                *value += gap.signum() * (*rate * dt.max(0.0)).min(gap.abs());
            }
            if (state.iter().zip(target)).all(|(value, target)| (value - target).abs() < SWING_SNAP)
            {
                *state = target;
            }
        }
    }

    /// The cards `Campaign Selection` shows with `swing`'s places: each through
    /// its own widget. The tint follows the selection at once, as the colour
    /// write does.
    #[must_use]
    pub fn swing_shows(&self, swing: &CardSwing) -> Vec<Show> {
        self.campaigns
            .iter()
            .zip(&swing.state)
            .enumerate()
            .filter_map(|(index, (card, &[x, y, z, yaw]))| {
                let place = CardPlace {
                    position: [x, y, z],
                    yaw,
                };
                let pose = campaign_pose_at(self.widgets.get(&card.widget)?, place);
                Some(Show {
                    flyer: card.flyer.clone(),
                    side: Side::Front,
                    widget: card.widget.clone(),
                    pose,
                    tint: if index == swing.selected.index() {
                        FOCUSED_TINT
                    } else {
                        UNFOCUSED_TINT
                    },
                })
            })
            .collect()
    }

    /// `show`'s camera and model matrices on `space`'s grid, or `None` when its
    /// widget or its card is not loaded.
    fn matrices(&self, show: &Show, space: Space) -> Option<(Mat4, Mat4)> {
        let widget = self.widgets.get(&show.widget)?;
        let zoom = self
            .placement
            .filter(|_| self.campaigns.iter().any(|card| card.widget == show.widget))
            .map_or([1.0; 2], |cards| cards.zoom);
        self.has(show).then(|| {
            let (view_projection, model) = flyer_view_projection(widget, space, show.pose);
            let zoom = Mat4::from_scale(Vec3::new(zoom[0], zoom[1], 1.0));
            (zoom * view_projection, model)
        })
    }

    /// The card's bounding rectangle on `space`'s grid, `[x, y, width,
    /// height]`: its four corners through the same camera [`Self::draw`] uses -
    /// what a click on the card should hit. `None` for a card that is not
    /// loaded.
    #[must_use]
    pub fn card_rect(&self, show: &Show, space: Space) -> Option<[f32; 4]> {
        let [hx, hy] = self.placed.get(&show.key())?.half_size;
        let (view_projection, model) = self.matrices(show, space)?;
        let to_screen = view_projection * model;
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for (x, y) in [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)] {
            let clip = to_screen * oag_core::math::Vec4::new(x, y, 0.0, 1.0);
            let at = [
                (clip.x / clip.w * 0.5 + 0.5) * space.size.0,
                (0.5 - clip.y / clip.w * 0.5) * space.size.1,
            ];
            for k in 0..2 {
                lo[k] = lo[k].min(at[k]);
                hi[k] = hi[k].max(at[k]);
            }
        }
        Some([lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]])
    }

    /// How many cards are decoded and not yet drawn: each leaves on its first draw.
    #[must_use]
    pub fn waiting_len(&self) -> usize {
        self.waiting.borrow().len()
    }

    /// How many GPU cards have been built since the load, one per card and target format.
    #[must_use]
    pub fn builds(&self) -> usize {
        self.builds.get()
    }

    /// Whether `show` has a card to draw.
    #[must_use]
    pub fn has(&self, show: &Show) -> bool {
        let key = show.key();
        self.waiting.borrow().contains_key(&key)
            || self.cards.borrow().keys().any(|(name, _)| *name == key)
    }

    /// Draws `shows`' cards into a [`SceneLayer`], on `space`'s grid at the safe
    /// area's `inset`: what [`render_list`] hands the Fury backdrop, and what a still
    /// hands its settle frames.
    pub fn scene_layer<'a>(
        &'a self,
        shows: &'a [Show],
        space: Space,
        inset: f32,
    ) -> impl FnMut(SceneLayer<'_>) + 'a {
        move |layer: SceneLayer<'_>| {
            let (width, height) = layer.viewport;
            let shown: Vec<&Show> = shows.iter().filter(|show| self.has(show)).collect();
            for (show, columns) in self.far_to_near(&shown, space, inset) {
                self.draw(
                    layer.device,
                    layer.queue,
                    SCENE_LAYER_FORMAT,
                    layer.encoder,
                    layer.view,
                    (0.0, 0.0, width as f32, height as f32),
                    layer.size,
                    space,
                    inset,
                    (show, columns),
                    Layer::Scene,
                );
            }
        }
    }

    /// `shows` in the order they are drawn in, each with the columns of the screen it is drawn
    /// in, `0..=1` from the left ([`order`]).
    fn far_to_near<'a>(
        &self,
        shows: &[&'a Show],
        space: Space,
        inset: f32,
    ) -> Vec<(&'a Show, [f32; 2])> {
        let spans: Option<Vec<order::Span>> = shows
            .iter()
            .map(|show| {
                let [half, _] = self.placed.get(&show.key())?.half_size;
                let (view_projection, model) = self.matrices(show, space)?;
                let edge = |x: f32| {
                    let clip =
                        view_projection * model * oag_core::math::Vec4::new(x, 0.0, 0.0, 1.0);
                    [clip.x / clip.w * inset * 0.5 + 0.5, clip.w]
                };
                Some(order::Span::new(edge(-half), edge(half)))
            })
            .collect();
        let Some(spans) = spans else {
            return shows.iter().map(|show| (*show, [0.0, 1.0])).collect();
        };
        order::strips(&spans)
            .into_iter()
            .flat_map(|strip| (strip.order.into_iter()).map(move |card| (card, strip.columns)))
            .map(|(card, columns)| (shows[card], columns))
            .collect()
    }

    /// Draws `show`'s card into the screen, over whatever `view` holds, in `columns` of it.
    ///
    /// The first call for a name and a target format builds its GPU state; a card
    /// whose pipelines will not build is logged, dropped, and draws nothing from
    /// then on.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        space: Space,
        inset: f32,
        (show, columns): (&Show, [f32; 2]),
        layer: Layer,
    ) {
        let name = show.key();
        let key = (name.clone(), format);
        if !self.cards.borrow().contains_key(&key) {
            let begun = web_time::Instant::now();
            // The decoded card, or a copy of the one another format's target was built from.
            let model = self
                .waiting
                .borrow_mut()
                .remove(&name)
                .map(|pending| pending.build(card_clock(self.card_seconds)))
                .or_else(|| {
                    let cards = self.cards.borrow();
                    cards
                        .iter()
                        .find(|((built, _), _)| *built == name)
                        .map(|(_, card)| card.untinted_model())
                });
            if let Some(model) = model {
                let built = self
                    .pipelines
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .build(|| Preview::new(device, queue, format, self.anisotropy, model));
                match built {
                    Ok(card) => {
                        self.builds.set(self.builds.get() + 1);
                        log::debug!("flyer {name}: on the GPU in {:.0?}", begun.elapsed());
                        self.cards.borrow_mut().insert(key.clone(), card);
                    }
                    Err(error) => log::warn!("flyer {}: {error:#} - it draws nothing", show.flyer),
                }
            }
        }
        let Some((view_projection, model)) = self.matrices(show, space) else {
            return;
        };
        // The card obeys the safe zone (`obeySafeZone="true"` on the widget): its picture is
        // drawn at `inset` about the middle of the screen, as the widgets over it are.
        let view_projection = Mat4::from_scale(Vec3::new(inset, inset, 1.0)) * view_projection;
        let gain = match layer {
            Layer::Page => self.placed.get(&name).map_or(1.0, |placed| placed.gain),
            Layer::Scene => 1.0,
        };
        let mut cards = self.cards.borrow_mut();
        let Some(card) = cards.get_mut(&key) else {
            return;
        };
        card.set_tint(
            queue,
            CardTint {
                front: show.tint.front.map(|channel| channel * gain),
                mirror: show.tint.mirror.map(|channel| channel * gain),
            },
        );
        card.set_columns(columns);
        card.draw_matrices(
            device,
            queue,
            encoder,
            view,
            viewport,
            target_size,
            space,
            view_projection,
            model,
            card_clock(self.card_seconds),
        );
    }
}

/// Renders a campaign screen's draw list, with the flyer cards `cards` names
/// between its first `split` draws (the backdrop) and the rest - so the
/// cards sit over the backdrop and under every widget, `Flyer Pad Lock`
/// included. With no card (`None`, or none that loaded) this is exactly
/// `renderer.render_with(load, .., list, ..)`.
///
/// Where the backdrop is the Fury style's, the cards are drawn into the scene its
/// bloom chain reads ([`Layer::Scene`]) and reach the page with it; anywhere else
/// they are drawn over the page ([`Layer::Page`]).
///
/// `list` is the draws and the backdrop's length; `frame` the viewport, the
/// target's full size and the grid; `gpu` the device, queue and target format.
/// `clip` belongs to the un-split list and is handed through only on that
/// path; a split frame is HD's, which draws no ticker. `again` draws the cards into a backdrop
/// frame already drawn rather than waiting for the next ([`Renderer::prepare_fury_scene`]).
#[allow(clippy::too_many_arguments)]
pub fn render_list(
    renderer: &mut Renderer,
    load: wgpu::LoadOp<wgpu::Color>,
    gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    list: (&[Draw], usize),
    frame: ((f32, f32, f32, f32), (u32, u32), Space),
    cards: Option<(&Flyers, &[Show])>,
    clip: Option<(usize, f32, f32)>,
    again: bool,
) {
    let (device, queue, format) = gpu;
    let ((list, split), (viewport, target_size, space)) = (list, frame);
    let shown: Vec<&Show> = cards
        .map(|(flyers, shows)| shows.iter().filter(|show| flyers.has(show)).collect())
        .unwrap_or_default();
    let Some((flyers, _)) = cards.filter(|_| !shown.is_empty()) else {
        renderer.render_with(load, device, queue, encoder, view, list, viewport, clip);
        return;
    };
    let split = split.min(list.len());
    let inset = renderer.inset();
    let in_scene = match renderer.fury_scene_frame(&list[..split]) {
        Some(frame) => {
            let shows: Vec<Show> = shown.iter().map(|show| (*show).clone()).collect();
            renderer.prepare_fury_scene(
                (device, queue, encoder),
                frame,
                (viewport.2 as u32, viewport.3 as u32),
                &mut flyers.scene_layer(&shows, space, inset),
                again,
            );
            true
        }
        None => false,
    };
    renderer.render_with(
        load,
        device,
        queue,
        encoder,
        view,
        &list[..split],
        viewport,
        None,
    );
    renderer.renew_quad_buffer(device);
    let ordered = if in_scene {
        Vec::new()
    } else {
        flyers.far_to_near(&shown, space, inset)
    };
    for (show, columns) in ordered {
        flyers.draw(
            device,
            queue,
            format,
            encoder,
            view,
            viewport,
            target_size,
            space,
            inset,
            (show, columns),
            Layer::Page,
        );
    }
    let over = wgpu::LoadOp::Load;
    renderer.render_with(
        over,
        device,
        queue,
        encoder,
        view,
        &list[split..],
        viewport,
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget() -> FlyerWidget {
        FlyerWidget {
            name: "FlyerModel".to_string(),
            src: String::new(),
            origin: [960.0, 540.0],
            depth: [1.0, 1000.0],
            position: [80.0, -33.3, -200.0],
            rotation: [0.0, 1.5],
            rotation_centre_offset_x: -60.0,
            ortho_scale: None,
        }
    }

    /// Where a card-local point lands on `space`'s grid.
    fn on_grid(point: Vec3, space: Space) -> [f32; 2] {
        let (view_projection, model) = flyer_view_projection(&widget(), space, GRID_POSE);
        let clip =
            view_projection * model * oag_core::math::Vec4::new(point.x, point.y, point.z, 1.0);
        [
            (clip.x / clip.w * 0.5 + 0.5) * space.size.0,
            (0.5 - clip.y / clip.w * 0.5) * space.size.1,
        ]
    }

    /// `Grid Selection`'s own origin is the centre of its grid, so the
    /// projection carries no shift: a point on the optical axis lands at the
    /// middle of the screen.
    #[test]
    fn the_cards_clock_stays_in_its_loop_past_the_end() {
        for seconds in [2.0, 3.0, 4.5, 5.99] {
            assert_eq!(card_clock(seconds), seconds, "{seconds}");
        }
        for (seconds, wrapped) in [(6.0, 3.0), (6.5, 3.5), (9.0, 3.0), (10.25, 4.25)] {
            assert_eq!(card_clock(seconds), wrapped, "{seconds}");
        }
        assert_eq!(SETTLED_SECONDS, LOOP_START_SECONDS);
    }

    #[test]
    fn a_centred_origin_does_not_shift_the_axis() {
        let (view_projection, _) = flyer_view_projection(&widget(), Space::HD, GRID_POSE);
        let clip = view_projection * oag_core::math::Vec4::new(0.0, 0.0, -100.0, 1.0);
        assert!((clip.x / clip.w).abs() < 1e-5, "{clip:?}");
        assert!((clip.y / clip.w).abs() < 1e-5, "{clip:?}");
    }

    /// The card's centre lands where [`GRID_POSE`] says, whatever the widget's own
    /// (unapplied) `x y z` are.
    #[test]
    fn the_card_centre_lands_at_the_pose() {
        let (_, model) = flyer_view_projection(&widget(), Space::HD, GRID_POSE);
        let origin = model.transform_point3(Vec3::ZERO);
        assert!(
            (origin - Vec3::from(GRID_POSE.offset)).length() < 1e-4,
            "{origin:?}"
        );
    }

    /// The card's left edge sits where every settled RPCS3 frame puts it:
    /// authored column 750, on the base campaign's card and Fury's alike (the
    /// two differ by less than a tenth of a unit in width).
    #[test]
    fn the_left_edge_lands_at_the_column_rpcs3_shows() {
        for width in [102.43_f32, 102.49] {
            let [x, _] = on_grid(Vec3::new(-width / 2.0, 0.0, 0.0), Space::HD);
            assert!((x - 750.0).abs() < 6.0, "{width}: left edge {x}");
        }
    }

    /// A negative yaw brings the card's right edge toward the camera (toward
    /// +Z), the direction every settled RPCS3 frame shows.
    #[test]
    fn a_negative_yaw_brings_the_right_edge_closer() {
        let (_, model) = flyer_view_projection(&widget(), Space::HD, GRID_POSE);
        let right = model.transform_point3(Vec3::new(51.2, 0.0, 0.0));
        let left = model.transform_point3(Vec3::new(-51.2, 0.0, 0.0));
        assert!(right.z > left.z, "{right:?} {left:?}");
    }

    /// The selected card faces the camera at the distance its widget puts it:
    /// `z` over the `orthoScale`, and its `y` puts the centre under the axis.
    #[test]
    fn a_selected_campaign_card_faces_front_at_the_distance_the_widget_puts_it() {
        let widget = FlyerWidget {
            position: [0.0, -33.3, -70.0],
            rotation: [0.0, -0.6],
            rotation_centre_offset_x: 30.0,
            ortho_scale: Some([0.75; 3]),
            ..widget()
        };
        let pose = campaign_pose(&widget, true);
        assert_eq!(pose.yaw, 0.0);
        assert!((pose.offset[2] + 93.33).abs() < 0.01, "{pose:?}");
        assert!((pose.offset[1] + 11.1).abs() < 0.01, "{pose:?}");
        assert!(pose.offset[0].abs() < 1e-4, "{pose:?}");
    }

    /// The two campaign cards of `Campaign Selection`, with no card decoded.
    fn campaign_flyers() -> Flyers {
        let widgets = [
            ("FuryCampaignFlyerModel", 0.6, -30.0),
            ("HDCampaignFlyerModel", -0.6, 30.0),
        ]
        .map(|(name, turn, pivot)| FlyerWidget {
            name: name.to_string(),
            position: [0.0, -33.3, -70.0],
            rotation: [0.0, turn],
            rotation_centre_offset_x: pivot,
            ortho_scale: Some([0.75; 3]),
            ..widget()
        });
        Flyers {
            widgets: widgets.into_iter().map(|w| (w.name.clone(), w)).collect(),
            waiting: RefCell::new(HashMap::new()),
            cards: RefCell::new(HashMap::new()),
            placed: HashMap::new(),
            campaigns: vec![
                CampaignCard {
                    flyer: "fury_campaign".to_string(),
                    widget: "FuryCampaignFlyerModel".to_string(),
                },
                CampaignCard {
                    flyer: "hd_campaign".to_string(),
                    widget: "HDCampaignFlyerModel".to_string(),
                },
            ],
            placement: None,
            grid_pose: GRID_POSE,
            anisotropy: Anisotropy::default(),
            pipelines: crate::app::picker_stage::SharedPipelines::default(),
            card_seconds: SETTLED_SECONDS,
            report: Vec::new(),
            builds: std::cell::Cell::new(0),
        }
    }

    /// The unselected card turns by `RotY` about its pivot, which moves its
    /// centre: `HD`'s (pivot on the right, `RotY` negative) swings back and
    /// toward its pivot, and Fury's mirrors it.
    #[test]
    fn an_unselected_campaign_card_swings_about_its_pivot() {
        let widget = |x: f32, turn: f32, pivot: f32| FlyerWidget {
            position: [0.0, -33.3, -70.0],
            rotation: [0.0, turn],
            rotation_centre_offset_x: pivot,
            ortho_scale: Some([0.75; 3]),
            ..FlyerWidget {
                origin: [x, 450.0],
                ..self::tests::widget()
            }
        };
        let hd = campaign_pose(&widget(1280.0, -0.6, 30.0), false);
        let fury = campaign_pose(&widget(640.0, 0.6, -30.0), false);
        assert_eq!(hd.yaw, -0.6);
        assert!(hd.offset[2] < -93.33 - 20.0, "{hd:?}");
        assert!(hd.offset[0] > 5.0 && hd.offset[0] < 9.0, "{hd:?}");
        assert!(
            (hd.offset[2] - fury.offset[2]).abs() < 1e-4,
            "{hd:?} {fury:?}"
        );
        assert!(
            (hd.offset[0] + fury.offset[0]).abs() < 1e-4,
            "{hd:?} {fury:?}"
        );
    }
    /// The cards turn toward a new selection at the original's constant speed
    /// (`|delta| * 5` a second, so `0.2` s), the unselected one swinging out as the
    /// selected one swings in, and end exactly where a settled selection puts them.
    #[test]
    fn a_change_of_selection_swings_the_cards_in_a_fifth_of_a_second() {
        use oag_ui_screens::campaign::selection::Campaign;
        let flyers = campaign_flyers();
        let (fury, hd) = (Campaign::new(0), Campaign::new(1));
        let mut swing = flyers.swing_settled(fury);
        let yaw = |swing: &CardSwing| {
            let shows = flyers.swing_shows(swing);
            [shows[0].pose.yaw, shows[1].pose.yaw]
        };
        assert_eq!(yaw(&swing), [0.0, -0.6]);
        let mut frames = 0;
        let mut last = yaw(&swing);
        while yaw(&swing) != [0.6, 0.0] {
            flyers.step_swing(&mut swing, hd, 1.0 / 60.0);
            let now = yaw(&swing);
            assert!(now[0] >= last[0] && now[1] >= last[1], "{last:?} {now:?}");
            last = now;
            frames += 1;
            assert!(frames < 30, "never settles: {now:?}");
        }
        assert!((10..=14).contains(&frames), "{frames} frames");
        assert_eq!(flyers.swing_shows(&swing), flyers.selection_shows(hd));
    }

    /// Where a title gives its cards a place per selection, a card moves as well as turns, and one
    /// that has been passed over settles somewhere else than one still to come.
    #[test]
    fn a_titles_own_places_move_the_cards_and_settle_exactly() {
        use oag_ui_screens::campaign::selection::Campaign;
        const fn place(x: f32, z: f32, yaw: f32) -> CardPlace {
            CardPlace {
                position: [x, -33.3, z],
                yaw,
            }
        }
        let flyers = Flyers {
            placement: Some(oag_title::campaign::SelectionCards {
                places: const {
                    &[
                        &[place(0.0, -70.0, 0.0), place(20.0, -90.0, -1.3)],
                        &[place(-30.0, -80.0, 1.3), place(5.0, -70.0, 0.0)],
                    ]
                },
                zoom: [1.0; 2],
                counters: &[],
            }),
            ..campaign_flyers()
        };
        let mut swing = flyers.swing_settled(Campaign::new(0));
        assert_eq!(swing.state[1], [20.0, -33.3, -90.0, -1.3]);
        assert!(flyers.at_rest(&swing));
        let second = Campaign::new(1);
        flyers.step_swing(&mut swing, second, 1.0 / 60.0);
        assert!(!flyers.at_rest(&swing), "on its way");
        assert!(swing.state[1][0] < 20.0 && swing.state[1][0] > 5.0);
        for _ in 0..30 {
            flyers.step_swing(&mut swing, second, 1.0 / 60.0);
        }
        assert!(flyers.at_rest(&swing));
        assert_eq!(swing.state[0], [-30.0, -33.3, -80.0, 1.3]);
        assert_eq!(swing.state[1], [5.0, -33.3, -70.0, 0.0]);
    }

    /// The card yaws a frame draws between two steps lie strictly between the two steps' yaws,
    /// and are the current step's at alpha 1: a display faster than 60 Hz sees the swing move on
    /// every frame.
    #[test]
    fn a_card_swing_is_drawn_between_the_last_two_steps() {
        use oag_ui_screens::campaign::selection::Campaign;
        let flyers = campaign_flyers();
        let mut swing = flyers.swing_settled(Campaign::new(0));
        let hd = Campaign::new(1);
        flyers.step_swing(&mut swing, hd, 1.0 / 60.0);
        let before = swing.clone();
        flyers.step_swing(&mut swing, hd, 1.0 / 60.0);
        let yaws = |swing: &CardSwing| {
            let shows = flyers.swing_shows(swing);
            [shows[0].pose.yaw, shows[1].pose.yaw]
        };
        let (then, now) = (yaws(&before), yaws(&swing));
        for alpha in [0.25, 0.5, 0.75] {
            let drawn = yaws(&swing.between(&before, alpha));
            for card in 0..2 {
                let (low, high) = (then[card].min(now[card]), then[card].max(now[card]));
                assert!(high - low > 1e-4, "card {card} moves each step");
                assert!(
                    drawn[card] > low && drawn[card] < high,
                    "alpha {alpha} card {card}: {} outside {low}..{high}",
                    drawn[card]
                );
            }
        }
        assert_eq!(yaws(&swing.between(&before, 1.0)), now);
    }
}

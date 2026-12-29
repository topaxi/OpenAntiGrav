//! A view's scene pass as plain data: what [`plan_draws`](super::plan::plan_draws) decided and
//! what the frame's uploads left, with no GPU object and no borrow of one. A [`Draw`] names a
//! drawable by [`DrawId`]; the recorder (`record.rs`) looks it up.
//!
//! **Nothing here may name a GPU type.** `tests::view_pass_names_no_gpu_type` reads this file's
//! source for it; the handles a pass records with are `record.rs`'s `ViewHandles`.

use oag_mesh::mesh::BlendedView;

use super::draw_ids::DrawId;
use super::viewports::Layer;
use super::*;

/// One thing a view's scene pass draws, in the order the pass draws them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Draw {
    /// A `perf-probe` marker over the draws after it.
    Mark(&'static str),
    /// The circuit: its solid lists, the sky, its blended list and its shine pass
    /// ([`Recorder::draw_track`]), under the view's sets and frustum.
    Track,
    /// The circuit's blended list alone, once the pads and the hulls (and, with
    /// [`ViewPass::ribbon_first`], the ribbons) are down ([`ViewPass::blended_after_craft`]).
    TrackBlended,
    /// The craft's ribbons alone ([`Recorder::draw_ribbons`]).
    Ribbon,
    /// Every list of a drawable, culled by the view's frustum.
    Culled(DrawId),
    /// Every list of a drawable, uncull'd.
    Mesh(DrawId),
    /// [`Drawable::draw_additive`].
    Additive(DrawId),
    /// [`Drawable::draw_overlay`].
    Overlay(DrawId),
    /// The flame spikes of a craft, the boost ones too when `boost`.
    Spikes { slot: u8, boost: bool },
    /// The blob and hull shadows, [`ViewPass::shadow_runs`].
    Shadow,
    /// The track file's surfaces a mod's shader draws over their material
    /// ([`oag_fx_render::mod_shader::Drawer::draw_mesh`]): after the circuit and before
    /// the shadows, which fall on them.
    ModSurfaces,
    /// A mod's backdrop fill ([`oag_fx_render::mod_shader::Drawer::draw_backdrop`]): over the world
    /// drawn so far and before the crafts, hiding what is drawn after it where it stands.
    Backdrop,
    /// The depth range the draws after it land in, of the pass's `0..1`: a craft flown through
    /// a backdrop is drawn in a slice nearer than the backdrop's own depth
    /// ([`NEAR_SLICE`]), every other draw in the whole range.
    Depth(f32, f32),
    /// The blended effects over everything solid ([`Recorder::draw_effects`]).
    Effects,
}

/// The slice of the depth range a craft flown through a backdrop is drawn in: nearer than
/// `mod_shader.wesl`'s `BACKDROP_DEPTH`, so the backdrop does not hide it, and a range of its
/// own, so the hull still hides its own far side.
pub(super) const NEAR_SLICE: (f32, f32) = (0.0, 0.001);

/// The draws one view decided, built by its prepare.
#[derive(Debug, Default)]
pub(super) struct DrawList(pub(super) Vec<Draw>);

impl DrawList {
    pub(super) fn mark(&mut self, label: &'static str) {
        self.0.push(Draw::Mark(label));
    }

    pub(super) fn mesh(&mut self, drawable: DrawId) {
        self.0.push(Draw::Mesh(drawable));
    }

    pub(super) fn culled(&mut self, drawable: DrawId) {
        self.0.push(Draw::Culled(drawable));
    }

    pub(super) fn additive(&mut self, drawable: DrawId) {
        self.0.push(Draw::Additive(drawable));
    }

    pub(super) fn overlay(&mut self, drawable: DrawId) {
        self.0.push(Draw::Overlay(drawable));
    }

    /// The circuit's blended list after the pads and the hulls, over the ribbons where they draw
    /// first: the ribbons then the list when `ribbon_first`, the list alone when only
    /// `blended_after_craft` ([`ViewPass::blended_after_craft`]); nothing otherwise, the circuit
    /// having drawn it whole.
    pub(super) fn blended_after_craft(&mut self, ribbon_first: bool, blended_after_craft: bool) {
        if ribbon_first {
            self.0.push(Draw::Ribbon);
        }
        if blended_after_craft {
            self.0.push(Draw::TrackBlended);
        }
    }

    pub(super) fn push(&mut self, draw: Draw) {
        self.0.push(draw);
    }

    /// `draws` in the near slice when `flown`, the craft being one flown through a backdrop;
    /// as they stand otherwise.
    pub(super) fn flown(&mut self, flown: bool, draws: impl FnOnce(&mut Self)) {
        if flown {
            self.0.push(Draw::Depth(NEAR_SLICE.0, NEAR_SLICE.1));
        }
        draws(self);
        if flown {
            self.0.push(Draw::Depth(0.0, 1.0));
        }
    }
}

/// What each effect pipeline's upload left to draw for one view: plain counts, no handle.
#[derive(Clone, Debug)]
pub(super) struct EffectsDrawn {
    pub(super) exhaust: oag_fx_render::exhaust::Drawn,
    pub(super) sparks: oag_fx_render::psys::Drawn,
    /// [`Scene::beams`]' order; `None` where the title builds none.
    pub(super) beams: [Option<oag_fx_render::beam::Drawn>; BEAMS],
    pub(super) clouds: Option<oag_fx_render::cloud::Drawn>,
    pub(super) weapon_quads: oag_fx_render::weapon_quads::Drawn,
    pub(super) mist: Option<oag_fx_render::mist::Drawn>,
    /// Drawn among the circuit's blended list, not with the effects after it.
    pub(super) falls: Option<oag_fx_render::falls::Drawn>,
    pub(super) mod_shaders: Option<oag_fx_render::mod_shader::Drawn>,
}

/// The strip pipelines, in the order the effects draw them: the Leach beam, the magstrip wake's
/// contact quads and arcs, the Missile's ribbons and explosion streaks, the wingtip contrails,
/// the Rocket smoke, HD's Leach strip and the LeachBeam's launch element.
pub(super) const BEAMS: usize = 9;

/// One view's scene pass, decided: everything [`Recorder::record`] reads that is not the scene's
/// own GPU objects.
pub(super) struct ViewPass {
    pub(super) layer: Layer,
    /// Whether this view's pass resolves the multisampled target
    /// (`motion::msaa_ops`): every one but the earlier views of a split.
    pub(super) resolves: bool,
    pub(super) block: ViewBlock,
    pub(super) viewport: (f32, f32, f32, f32),
    /// Where the camera is: the depth prepass's order is sorted from it.
    pub(super) eye: Vec3,
    /// The unjittered view the blended list is put in order by.
    pub(super) blended_view: BlendedView,
    /// Whether the circuit's blended foliage lays its own depth down (`ScenerySort::Depth`).
    pub(super) foliage_depth: bool,
    /// The queue key of each craft's engine flare that is drawn among the circuit's blended
    /// list rather than after it (`flare_key`), in the order of the exhaust pipeline's flare
    /// quads. Empty unless [`Self::ribbon_first`].
    pub(super) flare_keys: Vec<u32>,
    pub(super) frustum: Option<Frustum>,
    pub(super) visible_set: Option<VisibleSet>,
    pub(super) chunk_set: Option<ChunkSet>,
    pub(super) draws: DrawList,
    pub(super) effects: EffectsDrawn,
    /// The original's queue order for a `Trail`: the ribbons draw before the circuit's blended
    /// list, which then draws over them where it passes its own depth test. Set where the
    /// title's ribbon is the PSP preset's; see [`Recorder::draw_ribbons`].
    pub(super) ribbon_first: bool,
    /// The circuit's blended list is a draw of its own after the pads and the hulls, not part of
    /// the circuit's draw: the PSP preset's order whichever way the ribbons go
    /// ([`Race::blended_after_craft`]).
    pub(super) blended_after_craft: bool,
    pub(super) shadow_runs: Vec<oag_render::shadow::Run>,
    /// The list the depth prepass's order is sorted into while the view records
    /// ([`opaque_order`]), carried in so a list kept from the last frame is refilled.
    pub(super) opaque_order: std::cell::Cell<Vec<(f32, u32)>>,
    pub(super) ghost: Option<GhostDraw>,
    /// What the prepare already drew (the behind-the-glass target), counted in.
    pub(super) stats: SceneStats,
    /// The camera lens's own screen motion (its shake and its field of view), for the blur
    /// after the pass - see `Race::lens_screen_motion`.
    pub(super) blur_lens: Mat4,
}

/// The ghost craft's draw: whose hull, which of its batches the view shows, how faded.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GhostDraw {
    /// The grid slot whose hull geometry the ghost borrows.
    pub(super) slot: usize,
    /// Every batch to draw, as an index range and the texture ordinal its material names.
    pub(super) batches: Vec<(std::ops::Range<u32>, Option<usize>)>,
    pub(super) fade: oag_render::ghost::Fade,
}

impl ViewPass {
    /// The pass without what belongs to a screen: a mod's shaded surfaces and the lens mist.
    pub(super) fn without_view_surfaces(mut self) -> Self {
        self.effects.mod_shaders = None;
        self.effects.mist = None;
        self
    }
}
/// A [`ViewPass`]'s lists, kept between frames by the scene.
#[derive(Debug, Default)]
pub(super) struct ViewLists {
    pub(super) shadow_runs: Vec<oag_render::shadow::Run>,
    pub(super) opaque_order: Vec<(f32, u32)>,
}

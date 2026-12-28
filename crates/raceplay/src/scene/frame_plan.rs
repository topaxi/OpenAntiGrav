//! A frame as plain data: the targets it draws into and the passes that fill them, in the order
//! they are encoded, with a list of views, each with its own `view` and `projection` matrices and
//! the targets it `writes` and `reads` (ADR-0123 decision 2, step 5; ADR-0129 decision 1).
//!
//! [`plan_frame`] (one view: a whole picture, a window, a portal) and [`plan_split`] (a split's
//! views) decide the plan from [`FrameFacts`] and [`SplitFacts`], plain values a test builds
//! without a device. A plan is `before` (the frame's portal view), one [`Steps`] per view, and
//! `after` (a split's chains, bloom and blur, then the caller's HUD and bloom composite). The
//! recorder walks it in a loop a stage (`frame_plan::stage`) and dispatches on each pass, so the
//! plan is the one list of what a frame encodes and in what order. A planned pass no loop took
//! fails a debug assertion ([`FramePlan::finish`]). Each view has a cursor of its own, because a
//! split may prepare every view before it encodes any view's post passes.
//!
//! **An entry is not one GPU pass.** The shadow entry encodes the map and the sun occlusion,
//! each with as many passes as there are casters; the post entry is a whole chain. What the
//! recorder draws inside an entry stays its own decision (a hull out of view gets no occlusion
//! pass).
//!
//! **What the caller draws.** The HUD and the PSP or PS2 bloom's composite close `after` (each
//! eye's own passes, in stereo) as entries the race does not encode, in the order the title
//! draws them (Pure's composite before the HUD, Pulse's over it). The race keeps them as plain
//! data (`Scene::closing`) and `oag-game` loops over them.
//!
//! **Nothing here may name a GPU type.** `tests::the_frame_plan_file_names_no_gpu_type` reads
//! this file for it.

use super::behind_glass::{self, Mirror};
use super::viewports::Layer;
use super::*;

/// A target a pass writes and a later pass reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetId {
    /// The colour the caller presents: the scene's own, or the post chain's output.
    Scene,
    /// The linear float target HD's, Omega's and 2048's chains draw the scene into.
    SceneLinear,
    /// The scene's depth attachment.
    Depth,
    /// The scene's velocity attachment.
    Velocity,
    /// The two craft shadow maps.
    ShadowMaps,
    /// The craft's sun occlusion and self-shadow layers.
    SunOcclusion,
    /// The hulls' blended environment probe layers.
    ProbeMaps,
    /// The advert cards' textures.
    AdvertCards,
    /// HD's behind-the-glass target (`scene::behind_glass`).
    BehindGlass,
    /// HD's planar reflection target, the same texture on a circuit with a mirror.
    Reflection,
    /// A mod's secondary view (`scene::portal_view`).
    Portal,
    /// The PSP and PS2 bloom's lanes, prepared before the HUD and added after it.
    BloomLanes,
    /// The picture a stereo frame's eyes are laid into ([`Pass::EyeOutput`]).
    Output,
}

/// A target the plan names, and its size where the plan decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TargetDesc {
    pub(super) id: TargetId,
    /// `None` for a target that is not one texture of one size (the shadow maps, the sun
    /// occlusion and probe layers, the advert cards, the bloom's lanes) or whose size is the
    /// caller's (a stereo output).
    pub(super) size: Option<(u32, u32)>,
    /// The stereo eye whose own target this is; `None` in mono, and for a target a stereo
    /// plan lists as [`FramePlan::shared`] or [`FramePlan::reused`].
    pub(super) eye: Option<usize>,
}

/// What a view draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ViewRole {
    /// The view the player sees.
    Main,
    /// The tunnel glass's picture: the main camera, a projection 4/3 wider in tangent.
    BehindGlass,
    /// The planar mirror `y' = h - y`. `drawn` is whether the eye is above the floor; below it
    /// the target is only cleared.
    Reflection { drawn: bool },
}

/// One view: its matrices, its rectangle, and the targets it writes and reads.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ViewPlan {
    pub(super) role: ViewRole,
    /// World to eye. For a reflection, the main view composed with the mirror.
    pub(super) view: Mat4,
    /// Eye to clip, unjittered. For a reflection, flipped in clip `x` so the winding holds;
    /// for the glass, narrowed.
    pub(super) projection: Mat4,
    /// The rectangle of the target drawn, `(x, y, width, height)` in pixels.
    pub(super) viewport: (f32, f32, f32, f32),
    pub(super) writes: Vec<TargetId>,
    pub(super) reads: Vec<TargetId>,
}

/// Which chain follows a whole picture's scene pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PostChain {
    /// HD's gate, blurs, composite and encode (`oag_post::hd_bloom`).
    Hd,
    /// Omega's exposure and tone map (`oag_post::omega_tonemap`).
    Omega,
    /// 2048's gate, blurs and composite (`oag_post::wo_composite`).
    Wo,
    /// The PSP's or PS2's bloom prepare; its composite follows the HUD ([`Pass::BloomComposite`]).
    Bloom,
}

/// One entry of the plan, in encoding order.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Pass {
    /// A mod's secondary view, in a submission of its own before the frame.
    PortalView,
    /// The shadow maps and the sun occlusion. `own_only` for a later view of a split, which
    /// redraws only what its own camera decides: the `mapped` tier's map, fitted on its own
    /// craft, and the spot lights' maps.
    ShadowMaps { own_only: bool },
    /// The advert cards.
    AdvertCards,
    /// The behind-the-glass or reflection view.
    Glass(ViewPlan),
    /// The compute pass that blends the hulls' environment probes.
    ProbeBlend,
    /// The view's scene pass.
    View(ViewPlan),
    /// The wakes, lens flare and sun flare over the resolved scene.
    OverScene,
    /// A whole picture's post chain.
    Post(PostChain),
    /// The borrowed boost zoom streak.
    BoostZoom,
    /// The motion blur.
    MotionBlur,
    /// Photo mode's picture controls.
    PhotoFx,
    /// A split's post chain, run over each view's rectangle after the last view.
    SplitPost(PostChain),
    /// A split's PSP or PS2 bloom, one lane per view, prepared after the last view.
    SplitBloom,
    /// A split's motion blur, over each view's rectangle after the last view.
    SplitBlur,
    /// The HUD, drawn by the caller.
    Hud,
    /// The PSP or PS2 bloom's composite after the HUD, drawn by the caller.
    BloomComposite,
    /// A stereo frame's last pass, drawn by the caller: the eyes laid into the output.
    EyeOutput(oag_display::stereo::Layout),
}

/// A [`Pass`] without its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PassKind {
    PortalView,
    ShadowMaps,
    AdvertCards,
    Glass,
    ProbeBlend,
    View,
    OverScene,
    Post,
    BoostZoom,
    MotionBlur,
    PhotoFx,
    SplitPost,
    SplitBloom,
    SplitBlur,
    Hud,
    BloomComposite,
    EyeOutput,
}

impl Pass {
    pub(super) fn kind(&self) -> PassKind {
        match self {
            Self::PortalView => PassKind::PortalView,
            Self::ShadowMaps { .. } => PassKind::ShadowMaps,
            Self::AdvertCards => PassKind::AdvertCards,
            Self::Glass(_) => PassKind::Glass,
            Self::ProbeBlend => PassKind::ProbeBlend,
            Self::View(_) => PassKind::View,
            Self::OverScene => PassKind::OverScene,
            Self::Post(_) => PassKind::Post,
            Self::BoostZoom => PassKind::BoostZoom,
            Self::MotionBlur => PassKind::MotionBlur,
            Self::PhotoFx => PassKind::PhotoFx,
            Self::SplitPost(_) => PassKind::SplitPost,
            Self::SplitBloom => PassKind::SplitBloom,
            Self::SplitBlur => PassKind::SplitBlur,
            Self::Hud => PassKind::Hud,
            Self::BloomComposite => PassKind::BloomComposite,
            Self::EyeOutput(_) => PassKind::EyeOutput,
        }
    }

    /// The view this pass draws, if it is one.
    #[cfg(test)]
    pub(super) fn view(&self) -> Option<&ViewPlan> {
        match self {
            Self::Glass(view) | Self::View(view) => Some(view),
            _ => None,
        }
    }

    /// The targets this pass writes.
    pub(super) fn writes(&self) -> Vec<TargetId> {
        use TargetId::*;
        match self {
            Self::PortalView => vec![Portal],
            Self::ShadowMaps { .. } => vec![ShadowMaps, SunOcclusion],
            Self::AdvertCards => vec![AdvertCards],
            Self::ProbeBlend => vec![ProbeMaps],
            Self::Glass(view) | Self::View(view) => view.writes.clone(),
            Self::Post(PostChain::Bloom) | Self::SplitBloom => vec![BloomLanes],
            Self::EyeOutput(_) => vec![Output],
            Self::Post(_)
            | Self::SplitPost(_)
            | Self::MotionBlur
            | Self::SplitBlur
            | Self::PhotoFx
            | Self::Hud
            | Self::BloomComposite => vec![Scene],
            // Drawn over the view's own colour, whichever target that is.
            Self::OverScene | Self::BoostZoom => Vec::new(),
        }
    }

    /// The targets this pass reads.
    pub(super) fn reads(&self) -> Vec<TargetId> {
        use TargetId::*;
        match self {
            Self::Glass(view) | Self::View(view) => view.reads.clone(),
            Self::Post(PostChain::Bloom) | Self::SplitBloom => vec![Scene],
            Self::Post(_) | Self::SplitPost(_) => vec![SceneLinear],
            Self::MotionBlur | Self::SplitBlur => vec![Scene, Velocity, Depth],
            Self::BloomComposite => vec![BloomLanes],
            Self::OverScene => vec![Depth],
            Self::PhotoFx | Self::EyeOutput(_) => vec![Scene],
            Self::PortalView
            | Self::ShadowMaps { .. }
            | Self::AdvertCards
            | Self::ProbeBlend
            | Self::BoostZoom
            | Self::Hud => Vec::new(),
        }
    }

    /// Whether the caller draws this pass after the race's own.
    fn caller_draws(&self) -> bool {
        matches!(self, Self::Hud | Self::BloomComposite | Self::EyeOutput(_))
    }
}

/// A circuit's screen-space target, as the plan sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum GlassFacts {
    /// The tunnel glass's picture.
    BehindGlass { drawn: (u32, u32) },
    /// The planar mirror.
    Reflection { drawn: (u32, u32), mirror: Mirror },
}

/// What [`plan_frame`] decides from: plain values, read off the scene and the race by
/// `Scene::frame_facts`, or written by a test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FrameFacts {
    pub(super) layer: Layer,
    /// Whether this view does the frame's camera-independent work (`Scene::does_frame_work`).
    pub(super) frame_work: bool,
    /// Whether this is a mod's secondary view, drawn inside another view's frame.
    pub(super) portal: bool,
    /// Whether every view has shadow work of its own: the `mapped` tier's map, or a circuit's spot
    /// lights, whose maps and whose share of each hull depend on the eye.
    pub(super) own_shadows: bool,
    pub(super) glass: Option<GlassFacts>,
    pub(super) probes: bool,
    pub(super) post: Option<PostChain>,
    /// Whether the PSP or PS2 bloom's composite lands before the HUD (`Scene::attach_bloom_order`).
    pub(super) bloom_under_hud: bool,
    pub(super) motion_blur: bool,
    /// The size of the scene's colour, depth and velocity attachments, which every view of
    /// the frame draws a rectangle of; a portal view's own for its plan.
    pub(super) extent: (u32, u32),
    /// The main view's unjittered matrices and rectangle.
    pub(super) view: Mat4,
    pub(super) projection: Mat4,
    pub(super) viewport: (f32, f32, f32, f32),
    /// The eye's world position, for the mirror's floor test.
    pub(super) eye: Vec3,
}

/// What a split's frame runs after its last view, beside each view's [`FrameFacts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SplitFacts {
    /// Whether the first view does the frame's camera-independent work: not when an earlier
    /// window of the frame did (`Scene::render_window`'s `shared`).
    pub(super) frame_work: bool,
    /// HD's, Omega's or 2048's chain, run per view after the last one.
    pub(super) post: Option<PostChain>,
    /// The PSP or PS2 bloom: its lanes are prepared, or cleared while it is off.
    pub(super) bloom: bool,
    /// Whether the bloom is on: its composite closes the frame with the HUD.
    pub(super) bloom_on: bool,
    /// Whether that composite lands before the HUD (`Scene::attach_bloom_order`).
    pub(super) bloom_under_hud: bool,
    /// Whether the motion blur draws.
    pub(super) motion_blur: bool,
}

/// One run of a plan's passes, in encoding order, and how far the recorder has followed it.
#[derive(Debug)]
pub(super) struct Steps {
    pub(super) passes: Vec<Pass>,
    next: std::cell::Cell<usize>,
}

/// A frame: its targets, the frame's passes before its views, each view's, and the frame's after
/// them.
#[derive(Debug)]
pub(super) struct FramePlan {
    pub(super) targets: Vec<TargetDesc>,
    pub(super) before: Steps,
    pub(super) views: Vec<Steps>,
    pub(super) after: Steps,
    /// In a stereo plan, the targets drawn once and read by both eyes: what `before` writes (a
    /// mod's portal view) and what the first eye draws for the frame (the maps and cards).
    pub(super) shared: Vec<TargetId>,
    /// In a stereo plan, the targets both eyes write and read through one allocation, in order:
    /// each eye rewrites it before it reads it, so neither reads the other's (ADR-0129
    /// decision 3).
    pub(super) reused: Vec<TargetId>,
}

/// The plan of a frame of one view (a whole picture, a window or a portal), in the order its
/// passes are encoded: what a pass reads is written ahead of it (the glass and mirror before the
/// view, the view before its post chain).
pub(super) fn plan_frame(facts: &FrameFacts) -> FramePlan {
    let whole = matches!(facts.layer, Layer::Whole | Layer::Window) && !facts.portal;
    let portal_view = whole && facts.frame_work;
    let mut targets = Vec::new();
    let mut view = view_passes(facts, portal_view, &mut targets);
    let mut after = Vec::new();
    if !facts.portal {
        let post = facts.post.filter(|_| whole);
        // The chain and the blur run in the view's own passes, after its scene pass.
        let at = view.len();
        if let Some(chain) = post {
            view.insert(at - 1, Pass::Post(chain));
        }
        if facts.motion_blur {
            view.push(Pass::MotionBlur);
        }
        if whole {
            view.push(Pass::PhotoFx);
        }
        after = caller_passes(post == Some(PostChain::Bloom), facts.bloom_under_hud);
    }
    let before = if portal_view {
        vec![Pass::PortalView]
    } else {
        Vec::new()
    };
    FramePlan::new(targets, before, vec![view], after)
}

/// The plan of a split's frame: `views[i]` is view `i`'s facts (layer `First` for the first,
/// `Next` for the rest). Each view draws its own passes; the chains, the bloom's lanes and the
/// blur then run over every view's rectangle after the last view, since a later view's resolve
/// rewrites the whole target (`Scene::render_viewports`).
pub(super) fn plan_split(views: &[FrameFacts], split: SplitFacts) -> FramePlan {
    let mut targets = Vec::new();
    let steps = views
        .iter()
        .map(|facts| {
            let mut passes = view_passes(facts, split.frame_work, &mut targets);
            if facts.motion_blur {
                passes.push(Pass::MotionBlur);
            }
            passes
        })
        .collect();
    if split.bloom {
        declare(&mut targets, TargetId::BloomLanes, None);
    }
    let mut after = Vec::new();
    if let Some(chain) = split.post {
        after.push(Pass::SplitPost(chain));
    }
    if split.bloom {
        after.push(Pass::SplitBloom);
    }
    if split.motion_blur {
        after.push(Pass::SplitBlur);
    }
    after.extend(caller_passes(
        split.bloom && split.bloom_on,
        split.bloom_under_hud,
    ));
    let before = if split.frame_work {
        vec![Pass::PortalView]
    } else {
        Vec::new()
    };
    FramePlan::new(targets, before, steps, after)
}

/// What the caller draws after the race: the HUD, and the bloom's composite over it or, with
/// `under_hud`, before it.
fn caller_passes(composite: bool, under_hud: bool) -> Vec<Pass> {
    match (composite, under_hud) {
        (false, _) => vec![Pass::Hud],
        (true, false) => vec![Pass::Hud, Pass::BloomComposite],
        (true, true) => vec![Pass::BloomComposite, Pass::Hud],
    }
}

/// Adds `target` to `targets` once.
fn declare(targets: &mut Vec<TargetDesc>, id: TargetId, size: Option<(u32, u32)>) {
    if !targets.iter().any(|target| target.id == id) {
        targets.push(TargetDesc {
            id,
            size,
            eye: None,
        });
    }
}

/// One view's own passes, from its shadow maps to the boost zoom, declaring what they draw into.
/// `portal_view` is whether the frame draws a portal view this view reads.
fn view_passes(facts: &FrameFacts, portal_view: bool, targets: &mut Vec<TargetDesc>) -> Vec<Pass> {
    let mut passes = Vec::with_capacity(10);
    let extent = Some(facts.extent);
    for id in [TargetId::Scene, TargetId::Depth, TargetId::Velocity] {
        declare(targets, id, extent);
    }
    let mut reads = Vec::new();
    if portal_view {
        reads.push(TargetId::Portal);
        declare(targets, TargetId::Portal, Some(super::portal_view::SIZE));
    }
    if facts.frame_work || facts.own_shadows {
        passes.push(Pass::ShadowMaps {
            own_only: !facts.frame_work,
        });
    }
    // A later view reads the maps and cards the first view drew.
    for id in [
        TargetId::ShadowMaps,
        TargetId::SunOcclusion,
        TargetId::AdvertCards,
    ] {
        reads.push(id);
        declare(targets, id, None);
    }
    if facts.frame_work {
        passes.push(Pass::AdvertCards);
    }
    if let Some(glass) = facts.glass {
        let view = glass_view(facts, glass);
        let drawn = match glass {
            GlassFacts::BehindGlass { drawn } | GlassFacts::Reflection { drawn, .. } => drawn,
        };
        for &id in &view.writes {
            reads.push(id);
            declare(targets, id, Some(drawn));
        }
        passes.push(Pass::Glass(view));
    }
    if facts.probes {
        passes.push(Pass::ProbeBlend);
        reads.push(TargetId::ProbeMaps);
        declare(targets, TargetId::ProbeMaps, None);
    }
    let linear = !facts.portal
        && matches!(
            facts.post,
            Some(PostChain::Hd | PostChain::Omega | PostChain::Wo)
        );
    let colour = if facts.portal {
        declare(targets, TargetId::Portal, Some(super::portal_view::SIZE));
        TargetId::Portal
    } else if linear {
        declare(targets, TargetId::SceneLinear, extent);
        TargetId::SceneLinear
    } else {
        TargetId::Scene
    };
    if facts.post == Some(PostChain::Bloom) {
        declare(targets, TargetId::BloomLanes, None);
    }
    passes.push(Pass::View(ViewPlan {
        role: ViewRole::Main,
        view: facts.view,
        projection: facts.projection,
        viewport: facts.viewport,
        writes: vec![colour, TargetId::Depth, TargetId::Velocity],
        reads,
    }));
    if !facts.portal {
        passes.push(Pass::OverScene);
        passes.push(Pass::BoostZoom);
    }
    passes
}

/// The glass entry's view: the main camera under the glass's own projection, or the mirror's.
fn glass_view(facts: &FrameFacts, glass: GlassFacts) -> ViewPlan {
    let (role, view, projection, drawn, writes) = match glass {
        GlassFacts::BehindGlass { drawn } => (
            ViewRole::BehindGlass,
            facts.view,
            behind_glass::view_projection(facts.projection),
            drawn,
            TargetId::BehindGlass,
        ),
        GlassFacts::Reflection { drawn, mirror } => (
            ViewRole::Reflection {
                drawn: facts.eye.y > mirror.floor(),
            },
            facts.view * mirror.matrix(),
            behind_glass::flip_x() * facts.projection,
            drawn,
            TargetId::Reflection,
        ),
    };
    ViewPlan {
        role,
        view,
        projection,
        viewport: (0.0, 0.0, drawn.0 as f32, drawn.1 as f32),
        writes: vec![writes],
        reads: Vec::new(),
    }
}

impl FramePlan {
    fn new(
        targets: Vec<TargetDesc>,
        before: Vec<Pass>,
        views: Vec<Vec<Pass>>,
        after: Vec<Pass>,
    ) -> Self {
        let plan = Self {
            targets,
            before: Steps::new(before),
            views: views.into_iter().map(Steps::new).collect(),
            after: Steps::new(after),
            shared: Vec::new(),
            reused: Vec::new(),
        };
        debug_assert!(
            plan.declares_its_targets(),
            "a pass of the frame plan names a target the plan does not hold: {plan:?}",
        );
        plan
    }

    /// Every pass in encoding order: the frame's before its views, each view's in view order, the
    /// frame's after them.
    pub(super) fn passes(&self) -> impl Iterator<Item = &Pass> {
        std::iter::once(&self.before)
            .chain(&self.views)
            .chain(std::iter::once(&self.after))
            .flat_map(|steps| &steps.passes)
    }

    /// View `index`'s passes.
    pub(super) fn view(&self, index: usize) -> &Steps {
        &self.views[index]
    }

    /// Whether every target a pass writes or reads is one of the plan's.
    pub(super) fn declares_its_targets(&self) -> bool {
        self.passes().all(|pass| {
            pass.writes()
                .iter()
                .chain(&pass.reads())
                .all(|id| self.targets.iter().any(|target| target.id == *id))
        })
    }

    /// Checks that the recorder took every entry the race encodes: all but the caller's.
    pub(super) fn finish(&self) {
        self.before.finish();
        for view in &self.views {
            view.finish();
        }
        self.after.finish();
    }
}

impl Steps {
    fn new(passes: Vec<Pass>) -> Self {
        Self {
            passes,
            next: std::cell::Cell::new(0),
        }
    }

    /// The main view's entry, wherever the recorder is.
    pub(super) fn main_view(&self) -> &ViewPlan {
        self.passes
            .iter()
            .find_map(|pass| match pass {
                Pass::View(view) if view.role == ViewRole::Main => Some(view),
                _ => None,
            })
            .expect("a view's steps hold its main view")
    }

    /// Checks that the recorder took every entry but the caller's.
    fn finish(&self) {
        let at = self.next.get();
        debug_assert!(
            self.passes[at.min(self.passes.len())..]
                .iter()
                .all(Pass::caller_draws),
            "the frame plan's {:?} was never encoded",
            self.passes.get(at).map(Pass::kind),
        );
    }
}

impl Scene {
    /// What [`plan_frame`] decides this view's frame from: the scene's targets and chains, the
    /// view's layer, and its unjittered camera. `motion_blur` is the blur this view encodes.
    pub(super) fn frame_facts(
        &self,
        race: &Race,
        viewport: (f32, f32, f32, f32),
        settings: &super::frame::ViewSettings<'_>,
        motion_blur: oag_display::display::MotionBlur,
    ) -> FrameFacts {
        let aspect = settings
            .portal
            .map_or(self.view_aspect(viewport.2, viewport.3), |p| p.aspect);
        let post = if self.hd.is_some() {
            Some(PostChain::Hd)
        } else if self.omega.is_some() {
            Some(PostChain::Omega)
        } else if self.wo.is_some() {
            Some(PostChain::Wo)
        } else {
            ((self.bloom.is_some() || self.ps2_bloom.is_some()) && !self.bloom_off.get())
                .then_some(PostChain::Bloom)
        };
        let attachments = self.depth.size();
        let extent = settings
            .portal
            .map_or((attachments.width, attachments.height), |_| {
                super::portal_view::SIZE
            });
        FrameFacts {
            extent,
            layer: self.layer.get(),
            frame_work: self.does_frame_work(),
            portal: settings.portal.is_some(),
            own_shadows: settings.shadows == oag_display::display::Shadows::Mapped
                || self.spots.is_some(),
            glass: self.glass_facts(),
            probes: self.env_probes.is_some(),
            post,
            bloom_under_hud: self.bloom_under_hud.get(),
            motion_blur: self.motion_blur.is_some() && motion_blur.shutter() > 0.0,
            view: race.view.view(&race.core),
            projection: race
                .view
                .projection(&race.core, aspect, self.far, settings.fov),
            viewport,
            eye: race.view.camera_position(&race.core),
        }
    }

    /// The plan of a split's frame: `slots[i]` drawn into `rects[i]`, `motion_blur` the blur
    /// run after the last view, `shared` whether an earlier window of the frame did its work.
    /// Each view's facts are read with the scene's cells pointed at that view
    /// (`Scene::enter_view`); the cells and the viewpoint are put back after.
    pub(super) fn plan_split_frame(
        &self,
        race: &Race,
        slots: &[usize],
        rects: &[(f32, f32, f32, f32)],
        settings: &super::frame::ViewSettings<'_>,
        motion_blur: oag_display::display::MotionBlur,
        shared: bool,
    ) -> FramePlan {
        let (layer, history) = (self.layer.get(), self.history.get());
        let drawing = race.view.extra_viewpoint();
        let views: Vec<FrameFacts> = slots
            .iter()
            .zip(rects)
            .enumerate()
            .map(|(index, (&slot, &rect))| {
                self.enter_view(race, index, slot, slots.len());
                self.frame_facts(race, rect, settings, oag_display::display::MotionBlur::Off)
            })
            .collect();
        self.layer.set(layer);
        self.view_resolves.set(true);
        self.history.set(history);
        match drawing {
            Some(slot) => race.view.set_viewpoint(&race.core, slot),
            None => race.view.reset_viewpoint(),
        }
        let post = if self.hd.is_some() {
            Some(PostChain::Hd)
        } else if self.omega.is_some() {
            Some(PostChain::Omega)
        } else if self.wo.is_some() {
            Some(PostChain::Wo)
        } else {
            None
        };
        #[cfg_attr(not(test), expect(unused_mut))]
        let mut plan = plan_split(
            &views,
            SplitFacts {
                frame_work: !shared,
                post,
                bloom: self.bloom.is_some() || self.ps2_bloom.is_some(),
                bloom_on: !self.bloom_off.get(),
                bloom_under_hud: self.bloom_under_hud.get(),
                motion_blur: self.motion_blur.is_some() && motion_blur.shutter() > 0.0,
            },
        );
        #[cfg(test)]
        recorded::apply(&mut plan);
        plan
    }

    /// The [`FramePlan`] of a frame of this one view: a whole picture, a window or a portal.
    pub(super) fn plan_view(
        &self,
        race: &Race,
        viewport: (f32, f32, f32, f32),
        settings: &super::frame::ViewSettings<'_>,
        motion_blur: oag_display::display::MotionBlur,
    ) -> FramePlan {
        #[cfg_attr(not(test), expect(unused_mut))]
        let mut plan = plan_frame(&self.frame_facts(race, viewport, settings, motion_blur));
        #[cfg(test)]
        recorded::apply(&mut plan);
        plan
    }
}

mod stage;
#[cfg(test)]
pub(super) use stage::recorded;
pub(super) use stage::{AfterPass, BeforePass, FinishPass, PreparePass, note_recorded};
mod stereo;
pub(super) use stereo::plan_stereo;

#[cfg(test)]
mod tests;

//! A view's frame as plain data: the targets it draws into and the passes that fill them, in
//! the order they are encoded, with each view's own `view` and `projection` matrices and the
//! targets it `writes` and `reads` (ADR-0123 decision 2, step 5; ADR-0129 decision 1).
//!
//! [`plan_frame`] decides the plan from [`FrameFacts`], plain values a test builds without a
//! device. The recorder follows it: every pass site asks [`FramePlan::step`] for its entry and
//! encodes nothing when the plan has none, and a site that runs out of the plan's order fails a
//! debug assertion, as does a planned pass no site took ([`FramePlan::finish`]).
//!
//! **An entry is a pass site, not one GPU pass.** The shadow entry encodes the map and the sun
//! occlusion, each with as many passes as there are casters; the post entry is a whole chain.
//! What a site draws inside its entry stays its own decision (a hull out of view gets no
//! occlusion pass).
//!
//! **One plan is one view's frame.** A whole picture ([`Layer::Whole`], [`Layer::Window`]) is one
//! view, so its plan is the frame. A split's views each have a plan of their own passes; the
//! chains a split runs once per view after its last view (`Scene::render_slots`) and the
//! portal view of a split frame stay outside it. The HUD and the PSP bloom's composite are drawn
//! by the caller after the race, so they close the plan as entries the race does not encode.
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
}

/// A target the plan names, and its size where the plan decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TargetDesc {
    pub(super) id: TargetId,
    /// `None` where the target's owner sizes it (the scene's attachments, the shadow maps).
    pub(super) size: Option<(u32, u32)>,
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

/// One pass site, in encoding order.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Pass {
    /// A mod's secondary view, in a submission of its own before the frame.
    PortalView,
    /// The shadow maps and the sun occlusion. `mapped_only` for a later view of a split, which
    /// redraws only the `mapped` tier's map, fitted on its own craft.
    ShadowMaps { mapped_only: bool },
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
    /// The HUD, drawn by the caller.
    Hud,
    /// The PSP or PS2 bloom's composite after the HUD, drawn by the caller.
    BloomComposite,
}

/// A [`Pass`] without its data, what a site asks [`FramePlan::step`] for.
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
    Hud,
    BloomComposite,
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
            Self::Hud => PassKind::Hud,
            Self::BloomComposite => PassKind::BloomComposite,
        }
    }

    /// The view this pass draws, if it is one.
    pub(super) fn view(&self) -> Option<&ViewPlan> {
        match self {
            Self::Glass(view) | Self::View(view) => Some(view),
            _ => None,
        }
    }

    /// Whether the caller draws this pass after the race's own.
    fn caller_draws(&self) -> bool {
        matches!(self, Self::Hud | Self::BloomComposite)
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
    /// The `mapped` shadow tier.
    pub(super) mapped_shadows: bool,
    pub(super) glass: Option<GlassFacts>,
    pub(super) probes: bool,
    pub(super) post: Option<PostChain>,
    pub(super) motion_blur: bool,
    /// The main view's unjittered matrices and rectangle.
    pub(super) view: Mat4,
    pub(super) projection: Mat4,
    pub(super) viewport: (f32, f32, f32, f32),
    /// The eye's world position, for the mirror's floor test.
    pub(super) eye: Vec3,
}

/// A view's frame: its targets, then its passes in encoding order. `next` is how far the
/// recorder has followed it.
#[derive(Debug)]
pub(super) struct FramePlan {
    pub(super) targets: Vec<TargetDesc>,
    pub(super) passes: Vec<Pass>,
    next: std::cell::Cell<usize>,
}

/// The plan of one view's frame, in the order its passes are encoded: what a pass reads is
/// written ahead of it (the glass and mirror before the view, the view before its post chain),
/// and each `reads` names only targets an earlier pass `writes`.
pub(super) fn plan_frame(facts: &FrameFacts) -> FramePlan {
    let whole = matches!(facts.layer, Layer::Whole | Layer::Window) && !facts.portal;
    let mut passes = Vec::with_capacity(12);
    let mut targets = vec![
        TargetDesc {
            id: TargetId::Scene,
            size: None,
        },
        TargetDesc {
            id: TargetId::Depth,
            size: None,
        },
        TargetDesc {
            id: TargetId::Velocity,
            size: None,
        },
    ];
    let mut reads = Vec::new();
    if whole && facts.frame_work {
        passes.push(Pass::PortalView);
        reads.push(TargetId::Portal);
        targets.push(TargetDesc {
            id: TargetId::Portal,
            size: Some(super::portal_view::SIZE),
        });
    }
    if facts.frame_work || facts.mapped_shadows {
        passes.push(Pass::ShadowMaps {
            mapped_only: !facts.frame_work,
        });
    }
    // A later view reads the maps the first view drew.
    reads.extend([TargetId::ShadowMaps, TargetId::SunOcclusion]);
    targets.extend(
        [TargetId::ShadowMaps, TargetId::SunOcclusion].map(|id| TargetDesc { id, size: None }),
    );
    if facts.frame_work {
        passes.push(Pass::AdvertCards);
    }
    reads.push(TargetId::AdvertCards);
    targets.push(TargetDesc {
        id: TargetId::AdvertCards,
        size: None,
    });
    if let Some(glass) = facts.glass {
        let view = glass_view(facts, glass);
        reads.extend(view.writes.iter().copied());
        targets.extend(view.writes.iter().map(|&id| TargetDesc {
            id,
            size: Some(match glass {
                GlassFacts::BehindGlass { drawn } | GlassFacts::Reflection { drawn, .. } => drawn,
            }),
        }));
        passes.push(Pass::Glass(view));
    }
    if facts.probes {
        passes.push(Pass::ProbeBlend);
        reads.push(TargetId::ProbeMaps);
        targets.push(TargetDesc {
            id: TargetId::ProbeMaps,
            size: None,
        });
    }
    let linear = !facts.portal
        && matches!(
            facts.post,
            Some(PostChain::Hd | PostChain::Omega | PostChain::Wo)
        );
    if linear {
        targets.push(TargetDesc {
            id: TargetId::SceneLinear,
            size: None,
        });
    }
    let colour = if facts.portal {
        targets.push(TargetDesc {
            id: TargetId::Portal,
            size: Some(super::portal_view::SIZE),
        });
        TargetId::Portal
    } else if linear {
        TargetId::SceneLinear
    } else {
        TargetId::Scene
    };
    passes.push(Pass::View(ViewPlan {
        role: ViewRole::Main,
        view: facts.view,
        projection: facts.projection,
        viewport: facts.viewport,
        writes: vec![colour, TargetId::Depth, TargetId::Velocity],
        reads,
    }));
    if facts.portal {
        return FramePlan::new(targets, passes);
    }
    passes.push(Pass::OverScene);
    let post = facts.post.filter(|_| whole);
    if let Some(chain) = post {
        passes.push(Pass::Post(chain));
        if chain == PostChain::Bloom {
            targets.push(TargetDesc {
                id: TargetId::BloomLanes,
                size: None,
            });
        }
    }
    passes.push(Pass::BoostZoom);
    if facts.motion_blur {
        passes.push(Pass::MotionBlur);
    }
    if whole {
        passes.push(Pass::PhotoFx);
    }
    passes.push(Pass::Hud);
    if post == Some(PostChain::Bloom) {
        passes.push(Pass::BloomComposite);
    }
    FramePlan::new(targets, passes)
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
    fn new(targets: Vec<TargetDesc>, passes: Vec<Pass>) -> Self {
        let plan = Self {
            targets,
            passes,
            next: std::cell::Cell::new(0),
        };
        debug_assert!(
            plan.declares_its_targets(),
            "a view of the frame plan names a target the plan does not hold: {plan:?}",
        );
        plan
    }

    /// Whether every target a view writes or reads is one of the plan's.
    pub(super) fn declares_its_targets(&self) -> bool {
        self.passes.iter().filter_map(Pass::view).all(|view| {
            view.writes
                .iter()
                .chain(&view.reads)
                .all(|id| self.targets.iter().any(|target| target.id == *id))
        })
    }

    /// The entry of `kind` if the plan has one at this point, and the recorder moves past it;
    /// `None` when the plan has none, and the site encodes nothing. A site that asks for an entry
    /// the plan holds later fails a debug assertion: it ran out of the plan's order.
    pub(super) fn step(&self, kind: PassKind) -> Option<&Pass> {
        let at = self.next.get();
        match self.passes.get(at) {
            Some(pass) if pass.kind() == kind => {
                self.next.set(at + 1);
                Some(pass)
            }
            _ => {
                debug_assert!(
                    !self.passes[at.min(self.passes.len())..]
                        .iter()
                        .any(|pass| pass.kind() == kind),
                    "{kind:?} asked for before {:?} in the frame plan",
                    self.passes.get(at).map(Pass::kind),
                );
                None
            }
        }
    }

    /// Whether the plan has an entry of `kind`, the recorder moving past it.
    pub(super) fn runs(&self, kind: PassKind) -> bool {
        self.step(kind).is_some()
    }

    /// The main view's entry, wherever the recorder is.
    pub(super) fn main_view(&self) -> &ViewPlan {
        self.passes
            .iter()
            .find_map(|pass| match pass {
                Pass::View(view) if view.role == ViewRole::Main => Some(view),
                _ => None,
            })
            .expect("every frame plan has its main view")
    }

    /// Checks that the recorder took every entry the race encodes: all but the caller's.
    pub(super) fn finish(&self) {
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
        FrameFacts {
            layer: self.layer.get(),
            frame_work: self.does_frame_work(),
            portal: settings.portal.is_some(),
            mapped_shadows: settings.shadows == oag_display::display::Shadows::Mapped,
            glass: self.glass_facts(),
            probes: self.env_probes.is_some(),
            post,
            motion_blur: self.motion_blur.is_some() && motion_blur.shutter() > 0.0,
            view: race.view.view(&race.core),
            projection: race
                .view
                .projection(&race.core, aspect, self.far, settings.fov),
            viewport,
            eye: race.view.camera_position(&race.core),
        }
    }

    /// This view's [`FramePlan`].
    pub(super) fn plan_view(
        &self,
        race: &Race,
        viewport: (f32, f32, f32, f32),
        settings: &super::frame::ViewSettings<'_>,
        motion_blur: oag_display::display::MotionBlur,
    ) -> FramePlan {
        plan_frame(&self.frame_facts(race, viewport, settings, motion_blur))
    }
}

#[cfg(test)]
mod tests;

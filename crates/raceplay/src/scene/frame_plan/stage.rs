//! Which recorder loop takes each [`Pass`], and how a loop takes its passes off the plan.
//!
//! A frame is recorded in stages, because a split prepares every view before it records any
//! scene pass, and finishes each after. Each stage is one loop over the plan's passes of that
//! stage, in the plan's order, so a pass moved within its stage, added or left out is moved,
//! added or left out in the frame. A pass moved across stages fails a debug assertion: the
//! stages' order is the frame's own.

use super::*;

/// A pass of `before`, ahead of every view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum BeforePass {
    PortalView,
}

/// A pass of a view ahead of its scene pass, into targets of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) enum PreparePass<'a> {
    ShadowMaps,
    AdvertCards,
    Glass(&'a ViewPlan),
    ProbeBlend,
}

/// A pass of a view after its scene pass, over the resolved picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum FinishPass {
    OverScene,
    Post(PostChain),
    BoostZoom,
    MotionBlur,
    PhotoFx,
}

/// A pass of `after`, over every view's rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum AfterPass {
    Post,
    Bloom,
    Blur,
}

/// The loop that takes a pass. [`Stage::Caller`] is the caller's own (`scene::closing`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) enum Stage<'a> {
    Before(BeforePass),
    Prepare(PreparePass<'a>),
    /// The view's scene pass.
    Scene,
    Finish(FinishPass),
    After(AfterPass),
    Caller,
}

impl Pass {
    pub(in super::super) fn stage(&self) -> Stage<'_> {
        match self {
            Self::PortalView => Stage::Before(BeforePass::PortalView),
            Self::ShadowMaps { .. } => Stage::Prepare(PreparePass::ShadowMaps),
            Self::AdvertCards => Stage::Prepare(PreparePass::AdvertCards),
            Self::Glass(view) => Stage::Prepare(PreparePass::Glass(view)),
            Self::ProbeBlend => Stage::Prepare(PreparePass::ProbeBlend),
            Self::View(_) => Stage::Scene,
            Self::OverScene => Stage::Finish(FinishPass::OverScene),
            Self::Post(chain) => Stage::Finish(FinishPass::Post(*chain)),
            Self::BoostZoom => Stage::Finish(FinishPass::BoostZoom),
            Self::MotionBlur => Stage::Finish(FinishPass::MotionBlur),
            Self::PhotoFx => Stage::Finish(FinishPass::PhotoFx),
            Self::SplitPost(_) => Stage::After(AfterPass::Post),
            Self::SplitBloom => Stage::After(AfterPass::Bloom),
            Self::SplitBlur => Stage::After(AfterPass::Blur),
            Self::Hud | Self::BloomComposite | Self::EyeOutput(_) => Stage::Caller,
        }
    }
}

impl Steps {
    /// The next pass of these steps, if the loop asking takes it (`take` answers `Some`), and
    /// the recorder moves past it. `None` when the next pass is another stage's or there is
    /// none. A loop whose stage holds a pass further on, behind another stage's, fails a debug
    /// assertion: the plan is out of the stages' order.
    fn next_taken<'a, T>(&'a self, take: impl Fn(Stage<'a>) -> Option<T>) -> Option<T> {
        let at = self.next.get();
        if let Some(taken) = self.passes.get(at).and_then(|pass| take(pass.stage())) {
            self.next.set(at + 1);
            return Some(taken);
        }
        debug_assert!(
            !self.passes[at.min(self.passes.len())..]
                .iter()
                .any(|pass| take(pass.stage()).is_some()),
            "a pass of this loop is behind {:?} in the frame plan",
            self.passes.get(at).map(Pass::kind),
        );
        None
    }

    pub(in super::super) fn next_before(&self) -> Option<BeforePass> {
        self.next_taken(|stage| match stage {
            Stage::Before(pass) => Some(pass),
            _ => None,
        })
    }

    pub(in super::super) fn next_prepare(&self) -> Option<PreparePass<'_>> {
        self.next_taken(|stage| match stage {
            Stage::Prepare(pass) => Some(pass),
            _ => None,
        })
    }

    pub(in super::super) fn next_scene(&self) -> Option<()> {
        self.next_taken(|stage| matches!(stage, Stage::Scene).then_some(()))
    }

    pub(in super::super) fn next_finish(&self) -> Option<FinishPass> {
        self.next_taken(|stage| match stage {
            Stage::Finish(pass) => Some(pass),
            _ => None,
        })
    }

    pub(in super::super) fn next_after(&self) -> Option<AfterPass> {
        self.next_taken(|stage| match stage {
            Stage::After(pass) => Some(pass),
            _ => None,
        })
    }
}

/// Called by each recorder arm where it encodes its pass. Nothing outside tests.
pub(in super::super) fn note_recorded(_kind: PassKind) {
    #[cfg(test)]
    recorded::note(_kind);
}

/// The kind of each pass a recorder arm encoded on this thread, for the tests that edit a
/// plan and record it.
#[cfg(test)]
pub(in super::super) mod recorded {
    use super::{FramePlan, PassKind};

    type Edit = Box<dyn Fn(&mut FramePlan)>;

    thread_local! {
        static KINDS: std::cell::RefCell<Vec<PassKind>> = const { std::cell::RefCell::new(Vec::new()) };
        static EDIT: std::cell::RefCell<Option<Edit>> = const { std::cell::RefCell::new(None) };
    }

    /// Records `record` with every plan made on this thread passed through `edit`, and answers
    /// what the recorder's arms encoded.
    pub(in crate::scene) fn with_edit(
        edit: impl Fn(&mut FramePlan) + 'static,
        record: impl FnOnce(),
    ) -> Vec<PassKind> {
        EDIT.with(|held| *held.borrow_mut() = Some(Box::new(edit)));
        take();
        record();
        EDIT.with(|held| *held.borrow_mut() = None);
        take()
    }

    pub(in crate::scene) fn apply(plan: &mut FramePlan) {
        EDIT.with(|held| {
            if let Some(edit) = held.borrow().as_ref() {
                edit(plan);
            }
        });
    }

    pub(super) fn note(kind: PassKind) {
        KINDS.with(|kinds| kinds.borrow_mut().push(kind));
    }

    /// What has been noted since the last call.
    pub(in crate::scene) fn take() -> Vec<PassKind> {
        KINDS.with(|kinds| std::mem::take(&mut *kinds.borrow_mut()))
    }
}

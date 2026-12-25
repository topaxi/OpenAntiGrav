//! What the caller draws over a recorded race to close its frame: the HUD and the PSP or PS2
//! bloom's composite, in the order the frame's plan holds them (`frame_plan`, "What the caller
//! draws"). The caller takes the list and loops over it, so it neither decides the order nor
//! reads which title is running.

use super::Scene;
use super::frame_plan::{Pass, PassKind};

/// A pass of a frame the race does not encode: the caller draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerPass {
    /// Everything the caller draws over the resolved race. Taken on every frame, also one that
    /// shows no HUD.
    Hud,
    /// [`Scene::composite_bloom`].
    BloomComposite,
}

/// The closing passes of one recorded frame, taken in order. A debug build fails when one is
/// dropped with a pass not taken.
#[derive(Debug)]
#[must_use = "every closing pass is the caller's to draw"]
pub struct Closing {
    passes: [Option<CallerPass>; 2],
    next: usize,
}

impl Closing {
    /// A frame with no recorded race: the HUD alone.
    pub fn hud_only() -> Self {
        Self::from_list([Some(CallerPass::Hud), None])
    }

    fn from_list(passes: [Option<CallerPass>; 2]) -> Self {
        Self { passes, next: 0 }
    }

    /// The caller's passes among `passes`, a plan's in encoding order.
    pub(super) fn list(passes: &[Pass]) -> [Option<CallerPass>; 2] {
        let mut list = [None; 2];
        let mut wanted = passes.iter().filter_map(|pass| match pass.kind() {
            PassKind::Hud => Some(CallerPass::Hud),
            PassKind::BloomComposite => Some(CallerPass::BloomComposite),
            _ => None,
        });
        for slot in &mut list {
            *slot = wanted.next();
        }
        debug_assert!(
            wanted.next().is_none(),
            "a plan lists the caller's passes once each"
        );
        list
    }
}

impl Iterator for Closing {
    type Item = CallerPass;

    fn next(&mut self) -> Option<CallerPass> {
        let pass = self.passes.get(self.next).copied().flatten()?;
        self.next += 1;
        Some(pass)
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            debug_assert!(
                self.passes.iter().skip(self.next).all(Option::is_none),
                "the frame plan's {:?} was never drawn",
                self.passes.get(self.next).copied().flatten(),
            );
        }
    }
}

impl Scene {
    /// The closing passes of the frame last recorded: in stereo, those of the eye last named to
    /// [`Scene::set_glow_eye`].
    pub fn closing(&self) -> Closing {
        let eye = self.glow_eye.get().map_or(0, oag_mesh::stereo::Side::index);
        Closing::from_list(self.closing[eye].get())
    }

    /// Keeps `passes`, a mono or split frame's after its views, as the frame's closing passes.
    pub(super) fn keep_closing(&self, passes: &[Pass]) {
        let list = Closing::list(passes);
        for eye in &self.closing {
            eye.set(list);
        }
    }

    /// Keeps `passes`, one stereo eye's own, as that eye's closing passes.
    pub(super) fn keep_eye_closing(&self, eye: oag_mesh::stereo::Side, passes: &[Pass]) {
        self.closing[eye.index()].set(Closing::list(passes));
    }
}

#[cfg(test)]
mod tests;

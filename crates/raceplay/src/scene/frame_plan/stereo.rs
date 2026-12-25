//! A stereo frame's plan: one view per eye, in eye order, each with the eye's own matrices
//! (ADR-0129 decisions 1 to 3).
//!
//! A pass whose output no camera decides runs once, in the first eye's passes, and both eyes
//! read it ([`FramePlan::shared`]): the shadow and sun occlusion maps, and the advert cards,
//! where the second eye adds only the cards the first did not see. HD itself redraws all of them
//! per eye (`docs/rendering/stereo.md`, "Which passes run per eye"). Every other pass runs per
//! eye. Each eye's colour is a target of its own; the other targets an eye writes (depth,
//! velocity, the linear scene, the mirror, the glass) are one allocation both eyes write and
//! read in order, eye 0's passes all ahead of eye 1's, and the plan names them in
//! [`FramePlan::reused`]. A mod's portal view is drawn once before the eyes and read by both
//! ([`FramePlan::shared`]). The caller then draws each eye's HUD at the same place, at screen
//! depth, and lays the eyes into the output ([`Pass::EyeOutput`]).

use super::*;
use oag_display::stereo::Layout;
use oag_mesh::stereo::Eye;

/// The plan of a stereo frame of one whole picture: `facts` as the mono camera sees it, and
/// the two eyes made from it.
pub(in super::super) fn plan_stereo(
    facts: &FrameFacts,
    eyes: [Eye; 2],
    output: Layout,
) -> FramePlan {
    let mut targets: Vec<TargetDesc> = Vec::new();
    let mut before = Vec::new();
    let mut views = Vec::with_capacity(eyes.len());
    let mut once: Vec<TargetId> = Vec::new();
    for (index, eye) in eyes.iter().enumerate() {
        let view = eye.view(facts.view);
        let eye_facts = FrameFacts {
            view,
            projection: eye.projection(facts.projection),
            eye: view.inverse().w_axis.truncate(),
            ..*facts
        };
        let mono = plan_frame(&eye_facts);
        if index == 0 {
            before.clone_from(&mono.before.passes);
        }
        let mut passes = mono.views[0].passes.clone();
        passes.extend(mono.after.passes.iter().cloned());
        if index == 0 {
            let cameraless = passes.iter().filter(|pass| pass.is_the_frames());
            once = cameraless.flat_map(Pass::writes).collect();
        } else {
            passes.retain(|pass| !matches!(pass, Pass::ShadowMaps { .. }));
        }
        for target in &mono.targets {
            let eye = (target.id == TargetId::Scene).then_some(index);
            if !targets
                .iter()
                .any(|known| known.id == target.id && known.eye == eye)
            {
                targets.push(TargetDesc { eye, ..*target });
            }
        }
        views.push(passes);
    }
    declare(&mut targets, TargetId::Output, None);
    let mut shared: Vec<TargetId> = before.iter().flat_map(Pass::writes).collect();
    shared.extend(once);
    let reused = targets
        .iter()
        .filter(|target| target.eye.is_none())
        .map(|target| target.id)
        .filter(|id| *id != TargetId::Output && !shared.contains(id))
        .collect();
    let mut plan = FramePlan::new(targets, before, views, vec![Pass::EyeOutput(output)]);
    plan.shared = shared;
    plan.reused = reused;
    debug_assert_eq!(plan.eyes_keep_apart(), Ok(()), "{plan:?}");
    plan
}

impl Pass {
    /// Whether no camera decides what the pass draws, so a stereo frame draws it once for both
    /// eyes.
    fn is_the_frames(&self) -> bool {
        matches!(self, Self::ShadowMaps { .. } | Self::AdvertCards)
    }
}

impl FramePlan {
    /// Whether no eye reads what another eye wrote: every target an eye's pass reads was
    /// written earlier in that eye's own passes or is one of [`Self::shared`], and every target
    /// it writes is its own, one of [`Self::reused`], or a shared one the frame's own work fills. Mono and split plans hold no eye and
    /// pass trivially only when they have one view.
    pub(in super::super) fn eyes_keep_apart(&self) -> Result<(), String> {
        for (index, steps) in self.views.iter().enumerate() {
            let mut written: Vec<TargetId> = Vec::new();
            for pass in &steps.passes {
                if let Some(id) = pass
                    .reads()
                    .into_iter()
                    .find(|id| !written.contains(id) && !self.shared.contains(id))
                {
                    return Err(format!(
                        "eye {index}'s {:?} reads {id:?}, which that eye has not written",
                        pass.kind()
                    ));
                }
                for id in pass.writes() {
                    let own = self
                        .targets
                        .iter()
                        .any(|target| target.id == id && target.eye == Some(index));
                    let adds = pass.is_the_frames() && self.shared.contains(&id);
                    if !own && !adds && !self.reused.contains(&id) {
                        return Err(format!(
                            "eye {index}'s {:?} writes {id:?}, neither its own nor reused in order",
                            pass.kind()
                        ));
                    }
                    written.push(id);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

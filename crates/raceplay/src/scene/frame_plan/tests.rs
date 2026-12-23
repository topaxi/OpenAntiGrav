use super::*;
use crate::scene::frame_plan::{BeforePass, FinishPass, PreparePass};

/// A whole picture on a circuit with HD's planar sea, its eye `eye_y` high.
fn mirrored(eye_y: f32) -> FrameFacts {
    FrameFacts {
        layer: Layer::Whole,
        frame_work: true,
        portal: false,
        mapped_shadows: false,
        glass: Some(GlassFacts::Reflection {
            drawn: behind_glass::REFLECTION_SIZE,
            mirror: Mirror::DEFAULT,
        }),
        probes: false,
        post: Some(PostChain::Hd),
        bloom_under_hud: false,
        motion_blur: false,
        extent: (1280, 720),
        view: Mat4::from_translation(Vec3::new(0.0, -eye_y, 0.0)),
        projection: Mat4::from_scale(Vec3::new(0.97, 1.73, -1.0)),
        viewport: (0.0, 0.0, 1280.0, 720.0),
        eye: Vec3::new(0.0, eye_y, 0.0),
    }
}

/// A split's view `index` of `views`, on HD's circuit with the sea.
fn split_view(index: usize) -> FrameFacts {
    FrameFacts {
        layer: if index == 0 {
            Layer::First
        } else {
            Layer::Next
        },
        frame_work: index == 0,
        viewport: (0.0, 360.0 * index as f32, 1280.0, 360.0),
        ..mirrored(20.0 + index as f32)
    }
}

/// A two-view split whose views and frame agree on the chain, as `Scene::frame_facts` reads it.
fn split(post: Option<PostChain>, bloom: bool, bloom_on: bool) -> FramePlan {
    let view = |index| FrameFacts {
        post: post.or((bloom && bloom_on).then_some(PostChain::Bloom)),
        ..split_view(index)
    };
    plan_split(
        &[view(0), view(1)],
        SplitFacts {
            frame_work: true,
            post,
            bloom,
            bloom_on,
            bloom_under_hud: false,
            motion_blur: true,
        },
    )
}

fn kinds(plan: &FramePlan) -> Vec<PassKind> {
    plan.passes().map(Pass::kind).collect()
}

fn steps(steps: &Steps) -> Vec<PassKind> {
    steps.passes.iter().map(Pass::kind).collect()
}

fn main_view(plan: &FramePlan) -> &ViewPlan {
    plan.view(0).main_view()
}

/// Whether every target a pass reads was written by an earlier pass of the plan, naming the
/// first that was not.
fn first_unwritten_read(plan: &FramePlan) -> Option<(usize, PassKind, TargetId)> {
    let passes: Vec<&Pass> = plan.passes().collect();
    passes.iter().enumerate().find_map(|(at, pass)| {
        pass.reads()
            .into_iter()
            .find(|target| !passes[..at].iter().any(|p| p.writes().contains(target)))
            .map(|target| (at, pass.kind(), target))
    })
}

/// Where the first pass whose view writes `target` is, and where the first whose view reads it.
fn written_then_read(plan: &FramePlan, target: TargetId) -> (usize, usize) {
    let views = || {
        plan.passes()
            .enumerate()
            .filter_map(|(at, pass)| Some((at, pass.view()?)))
    };
    let written = views()
        .find(|(_, view)| view.writes.contains(&target))
        .map(|(at, _)| at)
        .unwrap_or_else(|| panic!("nothing writes {target:?}: {:?}", kinds(plan)));
    let read = views()
        .find(|(_, view)| view.reads.contains(&target))
        .map(|(at, _)| at)
        .unwrap_or_else(|| panic!("nothing reads {target:?}: {:?}", kinds(plan)));
    (written, read)
}

#[test]
fn the_frame_plan_file_names_no_gpu_type() {
    let source = include_str!("../frame_plan.rs");
    assert!(
        !source.contains(concat!("w", "gpu")),
        "frame_plan.rs names a GPU type"
    );
}

#[test]
fn a_planar_reflection_is_written_before_the_view_that_reads_it() {
    let plan = plan_frame(&mirrored(20.0));
    let (written, read) = written_then_read(&plan, TargetId::Reflection);
    assert!(
        written < read,
        "the reflection is written at {written} and read at {read}: {:?}",
        kinds(&plan)
    );
    assert_eq!(
        plan.passes()
            .nth(read)
            .expect("a pass")
            .view()
            .map(|v| v.role),
        Some(ViewRole::Main)
    );
    let mirror = plan
        .passes()
        .nth(written)
        .expect("a pass")
        .view()
        .expect("a view");
    assert_eq!(mirror.role, ViewRole::Reflection { drawn: true });
    // The mirror's camera is the main one reflected in `y' = h - y`, and its projection is
    // flipped in clip `x`, as `behind_glass` draws it.
    assert_eq!(
        mirror.view,
        main_view(&plan).view * Mirror::DEFAULT.matrix()
    );
    assert_eq!(
        mirror.projection,
        behind_glass::flip_x() * main_view(&plan).projection
    );
    let (width, height) = behind_glass::REFLECTION_SIZE;
    assert_eq!(mirror.viewport, (0.0, 0.0, width as f32, height as f32));
    assert!(plan.declares_its_targets());
}

#[test]
fn below_the_water_the_reflection_still_clears_before_the_view() {
    let plan = plan_frame(&mirrored(Mirror::DEFAULT.plane_height - 1.0));
    let (written, read) = written_then_read(&plan, TargetId::Reflection);
    assert!(written < read, "{:?}", kinds(&plan));
    assert_eq!(
        plan.passes()
            .nth(written)
            .expect("a pass")
            .view()
            .map(|v| v.role),
        Some(ViewRole::Reflection { drawn: false })
    );
}

#[test]
fn the_tunnel_glass_is_drawn_narrowed_before_the_view() {
    let plan = plan_frame(&FrameFacts {
        glass: Some(GlassFacts::BehindGlass {
            drawn: behind_glass::SIZE,
        }),
        ..mirrored(20.0)
    });
    let (written, read) = written_then_read(&plan, TargetId::BehindGlass);
    assert!(written < read, "{:?}", kinds(&plan));
    let glass = plan
        .passes()
        .nth(written)
        .expect("a pass")
        .view()
        .expect("a view");
    assert_eq!(glass.view, main_view(&plan).view);
    assert_eq!(
        glass.projection,
        behind_glass::view_projection(main_view(&plan).projection)
    );
}

#[test]
fn a_whole_picture_runs_every_pass_in_the_encoding_order() {
    let plan = plan_frame(&FrameFacts {
        probes: true,
        motion_blur: true,
        post: Some(PostChain::Bloom),
        ..mirrored(20.0)
    });
    assert_eq!(
        kinds(&plan),
        [
            PassKind::PortalView,
            PassKind::ShadowMaps,
            PassKind::AdvertCards,
            PassKind::Glass,
            PassKind::ProbeBlend,
            PassKind::View,
            PassKind::OverScene,
            PassKind::Post,
            PassKind::BoostZoom,
            PassKind::MotionBlur,
            PassKind::PhotoFx,
            PassKind::Hud,
            PassKind::BloomComposite,
        ]
    );
    // The scene draws into the caller's colour under the PSP bloom, into the linear target
    // under HD's chain.
    assert!(main_view(&plan).writes.contains(&TargetId::Scene));
    let hd = plan_frame(&mirrored(20.0));
    assert!(main_view(&hd).writes.contains(&TargetId::SceneLinear));
}

#[test]
fn a_later_split_view_redraws_only_its_own_shadow_map_and_runs_no_chain() {
    let plan = plan_split(
        &[
            split_view(0),
            FrameFacts {
                mapped_shadows: true,
                ..split_view(1)
            },
        ],
        SplitFacts {
            frame_work: true,
            post: Some(PostChain::Hd),
            bloom: false,
            bloom_on: false,
            bloom_under_hud: false,
            motion_blur: false,
        },
    );
    assert_eq!(
        steps(plan.view(1)),
        [
            PassKind::ShadowMaps,
            PassKind::Glass,
            PassKind::View,
            PassKind::OverScene,
            PassKind::BoostZoom,
        ]
    );
    assert_eq!(
        plan.view(1).passes[0],
        Pass::ShadowMaps { mapped_only: true }
    );
    // It reads the maps and cards the first view drew.
    for target in [TargetId::ShadowMaps, TargetId::AdvertCards] {
        assert!(
            plan.view(1).main_view().reads.contains(&target),
            "{target:?}"
        );
    }
}

#[test]
fn a_later_split_view_reads_only_what_an_earlier_pass_of_the_frame_wrote() {
    for (post, bloom) in [
        (Some(PostChain::Hd), false),
        (Some(PostChain::Omega), false),
        (Some(PostChain::Wo), false),
        (None, true),
        (None, false),
    ] {
        let plan = split(post, bloom, true);
        assert_eq!(first_unwritten_read(&plan), None, "{:?}", kinds(&plan));
    }
    // The second view reads the shadow maps and advert cards only the first view draws.
    let plan = split(Some(PostChain::Hd), false, true);
    assert!(!steps(plan.view(1)).contains(&PassKind::AdvertCards));
    let passes: Vec<PassKind> = kinds(&plan);
    let second_view = passes
        .iter()
        .rposition(|kind| *kind == PassKind::View)
        .expect("two views");
    let cards = passes
        .iter()
        .position(|kind| *kind == PassKind::AdvertCards)
        .expect("the first view draws the cards");
    assert!(cards < second_view, "{passes:?}");
}

#[test]
fn a_split_runs_its_chains_bloom_and_blur_after_its_last_view() {
    let plan = split(Some(PostChain::Hd), true, true);
    assert_eq!(
        steps(&plan.after),
        [
            PassKind::SplitPost,
            PassKind::SplitBloom,
            PassKind::SplitBlur,
            PassKind::Hud,
            PassKind::BloomComposite,
        ]
    );
    assert_eq!(steps(&plan.before), [PassKind::PortalView]);
    for index in 0..2 {
        let view = steps(plan.view(index));
        for kind in [PassKind::Post, PassKind::MotionBlur, PassKind::PhotoFx] {
            assert!(!view.contains(&kind), "view {index}: {view:?}");
        }
        assert_eq!(
            plan.view(index).main_view().viewport,
            split_view(index).viewport
        );
    }
    // Each view under its own camera.
    assert_ne!(plan.view(0).main_view().view, plan.view(1).main_view().view);
}

#[test]
fn a_split_with_its_bloom_off_still_clears_its_lanes_and_composites_none() {
    let plan = split(None, true, false);
    assert!(plan.declares_its_targets());
    assert!(steps(&plan.after).contains(&PassKind::SplitBloom));
    assert!(!steps(&plan.after).contains(&PassKind::BloomComposite));
}

#[test]
fn a_window_after_the_first_reuses_the_frames_work() {
    let plan = plan_split(
        &[split_view(1)],
        SplitFacts {
            frame_work: false,
            post: None,
            bloom: false,
            bloom_on: false,
            bloom_under_hud: false,
            motion_blur: false,
        },
    );
    assert!(plan.before.passes.is_empty());
    assert!(!steps(plan.view(0)).contains(&PassKind::ShadowMaps));
    assert!(!steps(plan.view(0)).contains(&PassKind::AdvertCards));
}

#[test]
fn a_whole_picture_reads_only_what_an_earlier_pass_wrote() {
    for post in [
        Some(PostChain::Hd),
        Some(PostChain::Omega),
        Some(PostChain::Wo),
        Some(PostChain::Bloom),
        None,
    ] {
        let plan = plan_frame(&FrameFacts {
            post,
            probes: true,
            motion_blur: true,
            ..mirrored(20.0)
        });
        assert_eq!(first_unwritten_read(&plan), None, "{:?}", kinds(&plan));
    }
}

/// The scene's attachments are declared at their own size, which a view's rectangle is a
/// part of: a split's two views of 1280x360 draw into one 1280x720 target.
#[test]
fn the_scenes_attachments_are_declared_at_their_size() {
    for plan in [
        plan_frame(&mirrored(20.0)),
        split(Some(PostChain::Hd), false, true),
    ] {
        for id in [
            TargetId::Scene,
            TargetId::SceneLinear,
            TargetId::Depth,
            TargetId::Velocity,
        ] {
            let target = plan.targets.iter().find(|target| target.id == id);
            assert_eq!(target.and_then(|t| t.size), Some((1280, 720)), "{id:?}");
        }
    }
}

#[test]
fn a_portal_view_ends_at_its_scene_pass() {
    let plan = plan_frame(&FrameFacts {
        layer: Layer::Window,
        portal: true,
        ..mirrored(20.0)
    });
    assert_eq!(kinds(&plan).last(), Some(&PassKind::View));
    assert!(!kinds(&plan).contains(&PassKind::PortalView));
    assert!(main_view(&plan).writes.contains(&TargetId::Portal));
}

/// What the loop of `next` takes off `steps` until it answers `None`.
fn drain<T>(mut next: impl FnMut() -> Option<T>) -> Vec<T> {
    std::iter::from_fn(&mut next).collect()
}

#[test]
fn each_loop_takes_its_own_passes_in_the_plans_order() {
    let plan = plan_frame(&mirrored(20.0));
    let before = drain(|| plan.before.next_before());
    assert_eq!(before, [BeforePass::PortalView]);
    let view = plan.view(0);
    let prepare = drain(|| view.next_prepare());
    assert!(
        matches!(
            prepare[..],
            [
                PreparePass::ShadowMaps,
                PreparePass::AdvertCards,
                PreparePass::Glass(_)
            ]
        ),
        "{prepare:?}"
    );
    assert_eq!(view.next_scene(), Some(()));
    assert_eq!(
        drain(|| view.next_finish()),
        [
            FinishPass::OverScene,
            FinishPass::Post(PostChain::Hd),
            FinishPass::BoostZoom,
            FinishPass::PhotoFx,
        ]
    );
    plan.finish();
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "is behind")]
fn a_pass_moved_behind_another_stages_fails() {
    let plan = plan_frame(&mirrored(20.0));
    // The scene loop before the prepare loop has run.
    plan.view(0).next_scene();
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "never encoded")]
fn a_planned_pass_no_loop_took_fails() {
    let plan = plan_frame(&mirrored(20.0));
    plan.before.next_before();
    plan.finish();
}

#[test]
fn pures_bloom_composite_lands_before_the_hud_and_pulses_over_it() {
    let plan = |bloom_under_hud| {
        plan_frame(&FrameFacts {
            post: Some(PostChain::Bloom),
            bloom_under_hud,
            ..mirrored(20.0)
        })
    };
    assert_eq!(
        steps(&plan(true).after),
        [PassKind::BloomComposite, PassKind::Hud]
    );
    assert_eq!(
        steps(&plan(false).after),
        [PassKind::Hud, PassKind::BloomComposite]
    );
}

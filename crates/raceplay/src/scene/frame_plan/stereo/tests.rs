use super::*;
use oag_display::stereo::Layout;
use oag_mesh::stereo::{EyePair, eyes};

/// A whole HD picture on a circuit with the planar sea, the eye 20 units up.
fn hd_sea(glass: Option<GlassFacts>, frame_work: bool) -> FrameFacts {
    FrameFacts {
        extent: (1280, 720),
        layer: Layer::Whole,
        frame_work,
        portal: false,
        mapped_shadows: false,
        glass,
        probes: true,
        post: Some(PostChain::Hd),
        bloom_under_hud: false,
        motion_blur: true,
        view: Mat4::from_translation(Vec3::new(0.0, -20.0, 0.0)),
        projection: Mat4::from_scale(Vec3::new(0.97, 1.73, -1.0)),
        viewport: (0.0, 0.0, 1280.0, 720.0),
        eye: Vec3::new(0.0, 20.0, 0.0),
    }
}

fn sea() -> Option<GlassFacts> {
    Some(GlassFacts::Reflection {
        drawn: behind_glass::REFLECTION_SIZE,
        mirror: Mirror::DEFAULT,
    })
}

/// HD's race camera at full power (`docs/rendering/stereo.md`).
const HD: EyePair = EyePair {
    a: 0.12,
    b: 0.040625,
};

fn kinds(steps: &Steps) -> Vec<PassKind> {
    steps.passes.iter().map(Pass::kind).collect()
}

#[test]
fn a_stereo_plan_holds_two_views_in_eye_order_each_with_its_eyes_matrices() {
    let facts = hd_sea(sea(), true);
    let [left, right] = eyes(HD);
    let plan = plan_stereo(&facts, [left, right], Layout::Anaglyph);
    assert_eq!(plan.views.len(), 2);
    for (index, eye) in [left, right].iter().enumerate() {
        let main = plan.view(index).main_view();
        assert_eq!(main.view, eye.view(facts.view), "eye {index}");
        assert_eq!(
            main.projection,
            eye.projection(facts.projection),
            "eye {index}"
        );
        assert_eq!(
            main.viewport, facts.viewport,
            "eye {index}: the whole picture"
        );
    }
    // The left eye sits left of the mono camera, the right eye right of it.
    let x = |index: usize| plan.view(index).main_view().view.inverse().w_axis.x;
    assert!(x(0) < 0.0 && x(1) > 0.0, "{} {}", x(0), x(1));
    // Each eye draws a whole picture's passes and then its own HUD; the output closes the frame.
    // But for the shadow maps, which the left eye draws for both.
    let once = |kind: &PassKind| *kind == PassKind::ShadowMaps;
    assert!(kinds(plan.view(0)).iter().any(once));
    let rest: Vec<PassKind> = kinds(plan.view(0))
        .into_iter()
        .filter(|kind| !once(kind))
        .collect();
    assert_eq!(rest, kinds(plan.view(1)));
    assert_eq!(kinds(plan.view(0)).last(), Some(&PassKind::Hud));
    assert_eq!(kinds(&plan.after), [PassKind::EyeOutput]);
}

#[test]
fn each_eyes_reflection_is_written_before_that_eyes_view_reads_it() {
    for glass in [sea(), Some(GlassFacts::BehindGlass { drawn: (960, 540) })] {
        let plan = plan_stereo(&hd_sea(glass, true), eyes(HD), Layout::Anaglyph);
        for index in 0..2 {
            let passes = &plan.view(index).passes;
            let glass_at = passes
                .iter()
                .position(|pass| pass.kind() == PassKind::Glass);
            let view_at = passes.iter().position(|pass| pass.kind() == PassKind::View);
            let (Some(glass_at), Some(view_at)) = (glass_at, view_at) else {
                panic!("eye {index} lacks its glass or its view: {passes:?}");
            };
            assert!(glass_at < view_at, "eye {index}: {passes:?}");
            let glass = passes[glass_at].view().expect("the glass is a view");
            let main = passes[view_at].view().expect("a view");
            assert!(
                glass.writes.iter().all(|id| main.reads.contains(id)),
                "eye {index}'s view reads its own glass"
            );
            // The mirror is composed with this eye's view, not the mono camera's.
            if let ViewRole::Reflection { .. } = glass.role {
                assert_eq!(glass.view, main.view * Mirror::DEFAULT.matrix());
            }
        }
    }
}

#[test]
fn no_target_is_shared_between_eyes_unless_the_plan_says_so() {
    let plan = plan_stereo(&hd_sea(sea(), true), eyes(HD), Layout::Anaglyph);
    assert_eq!(plan.eyes_keep_apart(), Ok(()));
    // Each eye's colour is its own target.
    let scenes: Vec<_> = plan
        .targets
        .iter()
        .filter(|target| target.id == TargetId::Scene)
        .map(|target| target.eye)
        .collect();
    assert_eq!(scenes, [Some(0), Some(1)]);
    // The rest of what an eye draws is one allocation both eyes rewrite in order.
    for id in [
        TargetId::SceneLinear,
        TargetId::Depth,
        TargetId::Velocity,
        TargetId::Reflection,
        TargetId::ProbeMaps,
    ] {
        assert!(plan.reused.contains(&id), "{id:?} in {:?}", plan.reused);
    }
    assert!(!plan.reused.contains(&TargetId::Scene));
    // The portal view, the maps and the cards are the frame's: both eyes read what was drawn once.
    assert_eq!(
        plan.shared,
        [
            TargetId::Portal,
            TargetId::ShadowMaps,
            TargetId::SunOcclusion,
            TargetId::AdvertCards
        ]
    );
}

#[test]
fn an_eye_reading_what_only_the_other_eye_wrote_is_refused() {
    let mut plan = plan_stereo(&hd_sea(sea(), true), eyes(HD), Layout::Anaglyph);
    // Eye 1 loses its own mirror pass: its view would read eye 0's reflection.
    plan.views[1]
        .passes
        .retain(|pass| pass.kind() != PassKind::Glass);
    let refused = plan
        .eyes_keep_apart()
        .expect_err("eye 1 reads eye 0's mirror");
    assert!(refused.contains("Reflection"), "{refused}");
    // A target no eye owns and the plan does not reuse.
    let mut plan = plan_stereo(&hd_sea(sea(), true), eyes(HD), Layout::Anaglyph);
    plan.reused.retain(|id| *id != TargetId::Depth);
    assert!(plan.eyes_keep_apart().is_err());
}

#[test]
fn at_zero_power_both_eyes_are_the_mono_camera() {
    let facts = hd_sea(sea(), true);
    let plan = plan_stereo(&facts, eyes(EyePair { a: 0.0, b: 0.0 }), Layout::Anaglyph);
    for index in 0..2 {
        let main = plan.view(index).main_view();
        assert_eq!(main.view, facts.view);
        assert_eq!(main.projection, facts.projection);
    }
}

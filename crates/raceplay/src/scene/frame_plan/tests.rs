use super::*;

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
        motion_blur: false,
        view: Mat4::from_translation(Vec3::new(0.0, -eye_y, 0.0)),
        projection: Mat4::from_scale(Vec3::new(0.97, 1.73, -1.0)),
        viewport: (0.0, 0.0, 1280.0, 720.0),
        eye: Vec3::new(0.0, eye_y, 0.0),
    }
}

fn kinds(plan: &FramePlan) -> Vec<PassKind> {
    plan.passes.iter().map(Pass::kind).collect()
}

/// Where the first pass whose view writes `target` is, and where the first whose view reads it.
fn written_then_read(plan: &FramePlan, target: TargetId) -> (usize, usize) {
    let views = || {
        plan.passes
            .iter()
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
        plan.passes[read].view().map(|v| v.role),
        Some(ViewRole::Main)
    );
    let mirror = plan.passes[written].view().expect("a view");
    assert_eq!(mirror.role, ViewRole::Reflection { drawn: true });
    // The mirror's camera is the main one reflected in `y' = h - y`, and its projection is
    // flipped in clip `x`, as `behind_glass` draws it.
    assert_eq!(
        mirror.view,
        plan.main_view().view * Mirror::DEFAULT.matrix()
    );
    assert_eq!(
        mirror.projection,
        behind_glass::flip_x() * plan.main_view().projection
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
        plan.passes[written].view().map(|v| v.role),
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
    let glass = plan.passes[written].view().expect("a view");
    assert_eq!(glass.view, plan.main_view().view);
    assert_eq!(
        glass.projection,
        behind_glass::view_projection(plan.main_view().projection)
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
    assert!(plan.main_view().writes.contains(&TargetId::Scene));
    let hd = plan_frame(&mirrored(20.0));
    assert!(hd.main_view().writes.contains(&TargetId::SceneLinear));
}

#[test]
fn a_later_split_view_redraws_only_its_own_shadow_map_and_runs_no_chain() {
    let plan = plan_frame(&FrameFacts {
        layer: Layer::Next,
        frame_work: false,
        mapped_shadows: true,
        ..mirrored(20.0)
    });
    assert_eq!(
        kinds(&plan),
        [
            PassKind::ShadowMaps,
            PassKind::Glass,
            PassKind::View,
            PassKind::OverScene,
            PassKind::BoostZoom,
            PassKind::Hud,
        ]
    );
    assert_eq!(plan.passes[0], Pass::ShadowMaps { mapped_only: true });
    // It reads the maps and cards the first view drew.
    for target in [TargetId::ShadowMaps, TargetId::AdvertCards] {
        assert!(plan.main_view().reads.contains(&target), "{target:?}");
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
    assert!(plan.main_view().writes.contains(&TargetId::Portal));
}

#[test]
fn the_recorder_follows_the_plan_and_skips_what_it_does_not_hold() {
    let plan = plan_frame(&mirrored(20.0));
    assert!(plan.runs(PassKind::PortalView));
    assert!(plan.runs(PassKind::ShadowMaps));
    assert!(plan.runs(PassKind::AdvertCards));
    assert!(plan.runs(PassKind::Glass));
    // No probes on this circuit: the site encodes nothing.
    assert!(!plan.runs(PassKind::ProbeBlend));
    assert!(plan.runs(PassKind::View));
    assert!(plan.runs(PassKind::OverScene));
    assert!(plan.runs(PassKind::Post));
    assert!(plan.runs(PassKind::BoostZoom));
    assert!(!plan.runs(PassKind::MotionBlur));
    assert!(plan.runs(PassKind::PhotoFx));
    plan.finish();
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "asked for before")]
fn a_site_out_of_the_plans_order_fails() {
    let plan = plan_frame(&mirrored(20.0));
    plan.runs(PassKind::View);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "never encoded")]
fn a_planned_pass_no_site_took_fails() {
    let plan = plan_frame(&mirrored(20.0));
    plan.runs(PassKind::PortalView);
    plan.finish();
}

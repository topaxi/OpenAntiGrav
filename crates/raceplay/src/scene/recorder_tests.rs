//! The recorder follows the plan it is handed: a plan edited after `plan_frame` or
//! `plan_split` changes what the recorder's arms encode, in the same way
//! (`scene::frame_plan::stage`).

use oag_display::display::{Fov, MotionBlur, Shadows};

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::frame_plan::{FramePlan, Pass, PassKind, TargetId, recorded};
use super::*;
use crate::tests::craft_cull::target;
use crate::tests::race_with_a_grid;
use crate::tests::scene_build::{glowing_scene, test_gpu};

struct Gear<'a> {
    gpu: Gpu<'a>,
    scene: Scene,
    race: Race,
}

/// Runs `body` on a synthetic scene and grid; nothing where there is no GPU, and `false` then.
fn with_gear(body: impl FnOnce(&mut Gear<'_>)) -> bool {
    let Some((device, queue)) = test_gpu() else {
        return false;
    };
    let scene = glowing_scene(&device, &queue);
    let view = target(&device);
    let mut race = race_with_a_grid();
    race.tick(&oag_gameplay::PlayerInputs::none());
    body(&mut Gear {
        gpu: Gpu {
            device: &device,
            queue: &queue,
            view: &view,
        },
        scene,
        race,
    });
    true
}

/// The bloom's composite is the caller's, and owed by the prepare of the frame.
fn composite(gear: &Gear<'_>) {
    let Gpu {
        device,
        queue,
        view,
    } = gear.gpu;
    let mut encoder = device.create_command_encoder(&Default::default());
    gear.scene
        .composite_bloom(&mut encoder, view, (0.0, 0.0, 64.0, 64.0));
    queue.submit([encoder.finish()]);
}

fn settings<'a>() -> ViewSettings<'a> {
    ViewSettings {
        fov: Fov::AUTHORED,
        cull: true,
        pvs_cull: true,
        anim_seconds: None,
        shadows: Shadows::Original,
        camera_jitter: None,
        zone_spectrum: &[],
        portal: None,
    }
}

fn effects<'a>() -> WindowEffects<'a> {
    WindowEffects {
        motion_blur: MotionBlur::High,
        ..Default::default()
    }
}

/// One whole picture recorded with its plan passed through `edit`.
fn whole(gear: &Gear<'_>, edit: impl Fn(&mut FramePlan) + 'static) -> Vec<PassKind> {
    recorded::with_edit(edit, || {
        let mut encoder = gear.gpu.device.create_command_encoder(&Default::default());
        gear.scene.render(
            Encoding {
                gpu: gear.gpu,
                encoder: &mut encoder,
            },
            &gear.race,
            (0.0, 0.0, 64.0, 64.0),
            settings(),
            effects(),
        );
        gear.gpu.queue.submit([encoder.finish()]);
        composite(gear);
    })
}

/// Two views of a split recorded with `recording`, each plan passed through `edit`.
fn split(
    gear: &Gear<'_>,
    recording: Recording,
    edit: impl Fn(&mut FramePlan) + 'static,
) -> Vec<PassKind> {
    gear.scene.set_split_recording(recording);
    recorded::with_edit(edit, || {
        gear.scene.render_viewports(
            gear.gpu,
            &gear.race,
            (0.0, 0.0, 64.0, 64.0),
            settings(),
            effects(),
        );
        composite(gear);
    })
}

fn position(passes: &[Pass], kind: PassKind) -> usize {
    passes
        .iter()
        .position(|pass| pass.kind() == kind)
        .unwrap_or_else(|| panic!("the plan holds no {kind:?}: {passes:?}"))
}

fn swap(passes: &mut [Pass], a: PassKind, b: PassKind) {
    let (a, b) = (position(passes, a), position(passes, b));
    passes.swap(a, b);
}

fn drop_pass(passes: &mut Vec<Pass>, kind: PassKind) {
    passes.remove(position(passes, kind));
}

/// The plan's order, of a whole picture with the PSP bloom and the motion blur.
const WHOLE: [PassKind; 9] = [
    PassKind::PortalView,
    PassKind::ShadowMaps,
    PassKind::AdvertCards,
    PassKind::View,
    PassKind::OverScene,
    PassKind::Post,
    PassKind::BoostZoom,
    PassKind::MotionBlur,
    PassKind::PhotoFx,
];

/// The plan reads the attachments' size off the scene that owns them.
#[test]
fn the_plan_declares_the_size_the_scene_allocated() {
    with_gear(|gear| {
        let allocated = gear.scene.depth.size();
        let sizes = std::rc::Rc::new(std::cell::Cell::new(None));
        let seen = std::rc::Rc::clone(&sizes);
        whole(gear, move |plan| {
            seen.set(
                plan.targets
                    .iter()
                    .find(|target| target.id == TargetId::Depth)
                    .and_then(|target| target.size),
            );
        });
        assert_eq!(sizes.get(), Some((allocated.width, allocated.height)));
    });
}

#[test]
fn an_unedited_plan_records_in_its_own_order() {
    with_gear(|gear| {
        assert_eq!(whole(gear, |_| {}), WHOLE);
    });
}

#[test]
fn a_moved_pass_is_recorded_where_the_plan_holds_it() {
    with_gear(|gear| {
        let recorded = whole(gear, |plan| {
            let view = &mut plan.views[0].passes;
            swap(view, PassKind::ShadowMaps, PassKind::AdvertCards);
            swap(view, PassKind::OverScene, PassKind::MotionBlur);
        });
        let mut wanted = WHOLE;
        wanted.swap(1, 2);
        wanted.swap(4, 7);
        assert_eq!(recorded, wanted);
    });
}

#[test]
fn a_pass_left_out_is_not_recorded_and_one_added_is_recorded_twice() {
    with_gear(|gear| {
        let recorded = whole(gear, |plan| {
            let view = &mut plan.views[0].passes;
            drop_pass(view, PassKind::AdvertCards);
            drop_pass(view, PassKind::Post);
            let at = position(view, PassKind::BoostZoom);
            view.insert(at, Pass::BoostZoom);
        });
        assert_eq!(
            recorded,
            [
                PassKind::PortalView,
                PassKind::ShadowMaps,
                PassKind::View,
                PassKind::OverScene,
                PassKind::BoostZoom,
                PassKind::BoostZoom,
                PassKind::MotionBlur,
                PassKind::PhotoFx,
            ]
        );
    });
}

/// A pass no loop takes is what the check at the end of the frame is for: `after` of a whole
/// picture holds only the caller's passes.
#[test]
#[cfg(debug_assertions)]
fn a_pass_no_loop_takes_fails_the_frame() {
    with_gear(|gear| {
        let failure = catch_unwind(AssertUnwindSafe(|| {
            whole(gear, |plan| {
                plan.after.passes.insert(0, Pass::OverScene);
            });
        }))
        .expect_err("a pass no loop takes was recorded without complaint");
        let message = failure.downcast_ref::<String>().map_or("", String::as_str);
        assert!(message.contains("never encoded"), "{message}");
    });
}

/// Both a split that records view by view and one that records every view after preparing all.
#[test]
fn a_splits_views_and_after_passes_follow_the_plan() {
    with_gear(|gear| {
        assert_eq!(gear.race.set_viewport_count(2), 2);
        for recording in [Recording::Interleaved, Recording::Reversed] {
            let unedited = split(gear, recording, |_| {});
            let edited = split(gear, recording, |plan| {
                drop_pass(&mut plan.views[1].passes, PassKind::OverScene);
                swap(
                    &mut plan.after.passes,
                    PassKind::SplitBloom,
                    PassKind::SplitBlur,
                );
            });
            let after = |kinds: &[PassKind]| {
                kinds
                    .iter()
                    .copied()
                    .filter(|kind| matches!(kind, PassKind::SplitBloom | PassKind::SplitBlur))
                    .collect::<Vec<_>>()
            };
            let count =
                |kinds: &[PassKind], kind| kinds.iter().filter(|held| **held == kind).count();
            assert_eq!(
                after(&unedited),
                [PassKind::SplitBloom, PassKind::SplitBlur],
                "{recording:?}: {unedited:?}"
            );
            assert_eq!(
                after(&edited),
                [PassKind::SplitBlur, PassKind::SplitBloom],
                "{recording:?}: {edited:?}"
            );
            for kind in [PassKind::View, PassKind::BoostZoom] {
                assert_eq!(count(&edited, kind), 2, "{recording:?}: {edited:?}");
            }
            assert_eq!(count(&unedited, PassKind::OverScene), 2, "{recording:?}");
            assert_eq!(count(&edited, PassKind::OverScene), 1, "{recording:?}");
        }
    });
}

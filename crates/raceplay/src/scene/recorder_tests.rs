//! The recorder follows the plan it is handed: a plan edited after `plan_frame` or
//! `plan_split` changes what the recorder's arms encode, in the same way
//! (`scene::frame_plan::stage`).

use oag_display::display::{Fov, MotionBlur, Shadows};

use super::frame_plan::{FramePlan, Pass, PassKind, TargetId, recorded};
use super::*;
use crate::tests::craft_cull::target;
use crate::tests::race_with_a_grid;
use crate::tests::scene_build::{glowing_scene, test_gpu};

struct Gear {
    device: wgpu::Device,
    queue: wgpu::Queue,
    scene: Scene,
    view: wgpu::TextureView,
    race: Race,
}

fn gear() -> Option<Gear> {
    let (device, queue) = test_gpu()?;
    let scene = glowing_scene(&device, &queue);
    let view = target(&device);
    let mut race = race_with_a_grid();
    race.tick(&oag_gameplay::PlayerInputs::none());
    Some(Gear {
        device,
        queue,
        scene,
        view,
        race,
    })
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
fn whole(gear: &Gear, edit: impl Fn(&mut FramePlan) + 'static) -> Vec<PassKind> {
    recorded::with_edit(edit, || {
        let mut encoder = gear.device.create_command_encoder(&Default::default());
        gear.scene.render(
            Encoding {
                gpu: Gpu {
                    device: &gear.device,
                    queue: &gear.queue,
                    view: &gear.view,
                },
                encoder: &mut encoder,
            },
            &gear.race,
            (0.0, 0.0, 64.0, 64.0),
            settings(),
            effects(),
        );
        gear.queue.submit([encoder.finish()]);
        // The bloom's composite is the caller's, and owed by the prepare above.
        let mut encoder = gear.device.create_command_encoder(&Default::default());
        gear.scene
            .composite_bloom(&mut encoder, &gear.view, (0.0, 0.0, 64.0, 64.0));
        gear.queue.submit([encoder.finish()]);
    })
}

/// Two views of a split recorded with `recording`, each plan passed through `edit`.
fn split(
    gear: &Gear,
    recording: Recording,
    edit: impl Fn(&mut FramePlan) + 'static,
) -> Vec<PassKind> {
    gear.scene.set_split_recording(recording);
    recorded::with_edit(edit, || {
        gear.scene.render_viewports(
            Gpu {
                device: &gear.device,
                queue: &gear.queue,
                view: &gear.view,
            },
            &gear.race,
            (0.0, 0.0, 64.0, 64.0),
            settings(),
            effects(),
        );
        let mut encoder = gear.device.create_command_encoder(&Default::default());
        gear.scene
            .composite_bloom(&mut encoder, &gear.view, (0.0, 0.0, 64.0, 64.0));
        gear.queue.submit([encoder.finish()]);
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
    let Some(gear) = gear() else {
        return;
    };
    let allocated = gear.scene.depth.size();
    let sizes = std::rc::Rc::new(std::cell::Cell::new(None));
    let seen = std::rc::Rc::clone(&sizes);
    whole(&gear, move |plan| {
        seen.set(
            plan.targets
                .iter()
                .find(|target| target.id == TargetId::Depth)
                .and_then(|target| target.size),
        );
    });
    assert_eq!(sizes.get(), Some((allocated.width, allocated.height)));
}

#[test]
fn an_unedited_plan_records_in_its_own_order() {
    let Some(gear) = gear() else {
        return;
    };
    assert_eq!(whole(&gear, |_| {}), WHOLE);
}

#[test]
fn a_moved_pass_is_recorded_where_the_plan_holds_it() {
    let Some(gear) = gear() else {
        return;
    };
    let recorded = whole(&gear, |plan| {
        let view = &mut plan.views[0].passes;
        swap(view, PassKind::ShadowMaps, PassKind::AdvertCards);
        swap(view, PassKind::OverScene, PassKind::MotionBlur);
    });
    let mut wanted = WHOLE;
    wanted.swap(1, 2);
    wanted.swap(4, 7);
    assert_eq!(recorded, wanted);
}

#[test]
fn a_pass_left_out_is_not_recorded_and_one_added_is_recorded_twice() {
    let Some(gear) = gear() else {
        return;
    };
    let recorded = whole(&gear, |plan| {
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
}

/// A pass no loop takes is what the check at the end of the frame is for: `after` of a whole
/// picture holds only the caller's passes.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "never encoded")]
fn a_pass_no_loop_takes_fails_the_frame() {
    let Some(gear) = gear() else {
        panic!("never encoded: no GPU, so nothing to fail");
    };
    whole(&gear, |plan| {
        plan.after.passes.insert(0, Pass::OverScene);
    });
}

/// Both a split that records view by view and one that records every view after preparing all.
#[test]
fn a_splits_views_and_after_passes_follow_the_plan() {
    let Some(gear) = gear() else {
        return;
    };
    let mut race = race_with_a_grid();
    assert_eq!(race.set_viewport_count(2), 2);
    let gear = Gear { race, ..gear };
    for recording in [Recording::Interleaved, Recording::Reversed] {
        let unedited = split(&gear, recording, |_| {});
        let edited = split(&gear, recording, |plan| {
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
        let count = |kinds: &[PassKind], kind| kinds.iter().filter(|held| **held == kind).count();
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
}

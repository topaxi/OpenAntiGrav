use super::super::recorded::tests::{PLAYED, recorded_scene, scene};
use super::super::tests::device;
use super::*;

/// The race begins before the pass has: it makes every pipeline itself, and the pass's threads
/// then find nothing to make.
#[test]
fn a_scene_takes_on_what_the_pass_has_not_begun() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let list = recorded_scene((&device, &queue));
    let kept = Mutex::new(Kept::default());
    let pass = Shared::default();
    let jobs = plan(&device, &kept, &list, &PLAYED, &pass);
    let planned = jobs.len() as u32;
    assert!(planned > 1);

    for workers in [2, 0] {
        let (built, met) = kept
            .lock()
            .unwrap()
            .build(|| scene((&device, &queue), PLAYED, workers));
        let begun_here = if workers == 2 { planned } else { 0 };
        assert_eq!(built, begun_here as usize, "each counts as built once");
        assert_eq!(met.untouched, begun_here);
    }
    work(&Mutex::new(jobs), &pass);
    assert_eq!(pass.compiled.load(Ordering::Relaxed), 0, "none made twice");
}

/// The race begins in the middle of a compile: it waits for that one, with workers or without.
#[test]
fn a_scene_waits_for_what_the_pass_is_compiling() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let list = recorded_scene((&device, &queue));
    for workers in [2, 0] {
        let kept = Mutex::new(Kept::default());
        let mut jobs = plan(&device, &kept, &list, &PLAYED, &Shared::default());
        let (request, pipeline) = jobs.pop_front().unwrap();
        assert!(pipeline.claim(compile::Claim::Ahead));
        let (_, met) = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(200));
                pipeline.land(Some(request.create()));
            });
            kept.lock()
                .unwrap()
                .build(|| super::super::recorded::tests::scene((&device, &queue), PLAYED, workers))
        });
        assert_eq!(met.compiling, 1);
        assert_eq!(met.untouched as usize, jobs.len());
    }
}

/// A new plan drops what an earlier one never began, and keeps what is made.
#[test]
fn a_new_plan_drops_the_old_ones_unbegun_pipelines() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let list = recorded_scene((&device, &queue));
    let kept = Mutex::new(Kept::default());
    let pass = Shared::default();
    let mut jobs = plan(&device, &kept, &list, &PLAYED, &pass);
    let first = jobs.pop_front().unwrap();
    work(&Mutex::new(VecDeque::from([first])), &pass);
    let other = Settings {
        samples: 4,
        ..PLAYED
    };
    let again = plan(&device, &kept, &list, &other, &pass);
    assert_eq!(kept.lock().unwrap().pipelines(), 1 + again.len());

    pass.stop.store(true, Ordering::Release);
    assert!(plan(&device, &kept, &list, &PLAYED, &pass).is_empty());
}

/// A pipeline the pass could not make is made again by the scene, which reports why.
#[test]
fn a_scene_asks_again_for_a_pipeline_the_pass_gave_up_on() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let list = recorded_scene((&device, &queue));
    let kept = Mutex::new(Kept::default());
    let jobs = plan(&device, &kept, &list, &PLAYED, &Shared::default());
    let (_, pipeline) = &jobs[0];
    assert!(pipeline.claim(compile::Claim::Ahead));
    pipeline.land(None);
    let (built, met) = kept
        .lock()
        .unwrap()
        .build(|| scene((&device, &queue), PLAYED, 2));
    assert_eq!(built, jobs.len(), "that one and those not begun");
    assert_eq!(met.untouched as usize, jobs.len() - 1);
}

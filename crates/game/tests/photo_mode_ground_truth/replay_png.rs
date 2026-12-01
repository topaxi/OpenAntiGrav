//! A photo opened again (`oag-game --replay-png`, or dropped on the main menu): photo mode on
//! the shot's tick and camera, with its HUD row, and no boot movie or intro screen first. The
//! game binary is the one `photo_mode_ground_truth` names, which is what the test groups list.
//!
//! The first photo is of the chase view, craft and engine plume in frame, hundreds of ticks into
//! the race: the plume's memory is longer than a viewer seek's pre-roll, so it matches only if the
//! open runs from tick 0 (`docs/ui/replays.md`, "A screenshot opens the viewer").

use super::shot_fidelity::{from_png, meta_of};
use super::*;

/// Most of a picture's pixels that may differ by more than [`CLOSE`] levels in some channel:
/// the animation drawn from the clock (measured 20 and 3,211 pixels differing at all, of
/// 1,175,040, and 1 and 5 by more than [`CLOSE`]).
const MOST_APART: usize = 1_175;
const CLOSE: u8 = 8;

/// Photo mode's chase view as it opens, then the free lens walked and turned off the craft with
/// the HUD row off and on: three shots.
const THREE_PHOTOS: &str = "escape; until stage=menu; select photo_mode; press cross; \
     until photo=free within 200; ticks 20; press cross; ticks 5; hold right 30; hold left 10; \
     rstick 0.4 0 20; ticks 5; press cross; ticks 5; press square; ticks 5; press cross; ticks 5";

/// The reopened mode takes the shot again.
const AGAIN: &str = "until photo=free within 8000; ticks 15; press cross; ticks 8";

/// `--replay-png` in a profile of its own: no `boot` step, so nothing presses through a front
/// end, with the debug lines that name the movies read.
fn reopen(image: &Path, tag: &str, script: &str, args: &[&str]) -> Run {
    let shots = oag_testdata::scratch::dir(&format!("photo-reopen-{tag}-shots"));
    let run = drive_binary_in(
        GAME,
        image,
        &format!("reopen-{tag}"),
        script,
        &shots,
        args,
        Launch::UnmoddedDebug,
    );
    assert!(run.status.success(), "{tag}: {}", run.stderr);
    run
}

fn reopened_from(image: &Path, tag: &str, photo: &Path) -> Run {
    let photo = photo.display().to_string();
    reopen(image, tag, AGAIN, &["--replay-png", &photo])
}

/// How many pixels of `a` and `b` differ by more than [`CLOSE`] levels in some channel.
fn apart(a: &Path, b: &(u32, u32, Vec<u8>)) -> usize {
    let a = decode(a);
    assert_eq!((a.0, a.1), (b.0, b.1), "the pictures are not one size");
    a.2.as_chunks::<4>()
        .0
        .iter()
        .zip(b.2.as_chunks::<4>().0)
        .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > CLOSE))
        .count()
}

/// The last value the run reported for `key`.
fn last<'a>(run: &'a Run, key: &str) -> Option<&'a str> {
    run.states
        .iter()
        .rev()
        .find_map(|state| state.get(key)?.as_str())
}

/// The shot the reopened mode took is `original`'s camera, tick, state and HUD row.
fn the_same_shot(run: &Run, original: &Path) -> PathBuf {
    let again = the_photos(run);
    assert_eq!(again.len(), 1, "{again:?}");
    let (was, now) = (meta_of(original), meta_of(&again[0]));
    assert_eq!(
        (now.shot.tick, &now.shot.state_hash, now.shot.hud),
        (was.shot.tick, &was.shot.state_hash, was.shot.hud)
    );
    let (was, now) = (was.camera.expect("a camera"), now.camera.expect("a camera"));
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-3);
    assert!(
        near(&was.eye, &now.eye)
            && near(&was.forward, &now.forward)
            && near(&was.up, &now.up)
            && (was.fov_deg.expect("a field") - now.fov_deg.expect("a field")).abs() < 1.0e-3,
        "the camera moved: {was:?} against {now:?}"
    );
    match (was.shape, now.shape) {
        (Some(a), Some(b)) => assert!(near(&a, &b), "{a:?} against {b:?}"),
        (a, b) => assert_eq!(a, b, "the lens' shear"),
    }
    again[0].clone()
}

/// Three photos of `image`; the walked HUD-off one drawn again by `--from-png` without a HUD, and
/// reopened by `--replay-png` onto its own camera, as is the craft-in-frame one. Returns the walked
/// one's reopened run, the walked photos and the run that took them, which holds their files.
fn a_photo_reopens(image: &Path, tag: &str, sheared: bool) -> (Run, Vec<PathBuf>, Run) {
    let shots = oag_testdata::scratch::dir(&format!("photo-reopen-{tag}-take-shots"));
    let take = drive_unmodded(
        image,
        &format!("reopen-{tag}-take"),
        &format!("{TO_THE_RACE} {THREE_PHOTOS}"),
        &shots,
        &[],
    );
    assert!(take.status.success(), "{}", take.stderr);
    let mut photos = the_photos(&take);
    assert_eq!(photos.len(), 3, "{photos:?}");
    let framed = photos.remove(0);
    let off = meta_of(&photos[0]);
    assert_eq!(off.shot.hud, Some(false));
    assert_eq!(meta_of(&photos[1]).shot.hud, Some(true));
    assert_eq!(
        off.camera.as_ref().expect("a camera").shape.is_some(),
        sheared,
        "{:?}",
        off.camera
    );
    assert!(off.reproduce.flags.contains(&"--no-hud".to_string()));

    let out = take.dir.join("rerender.png");
    let (stdout, redrawn) = from_png(GAME, image, &take, &photos[0], &out, &[]);
    assert!(stdout.contains("MATCH"), "{stdout}");
    let hud = apart(&photos[0], &redrawn);
    println!("{tag}: --from-png against the HUD-off shot, {hud} pixels apart");
    assert!(hud < MOST_APART, "{tag}: --from-png drew a HUD ({hud})");

    let run = reopened_from(image, tag, &photos[0]);
    assert!(
        run.states.iter().all(|state| state["stage"] != "frontend"),
        "{tag}: an intro screen came up"
    );
    assert_eq!(last(&run, "photo"), Some("free"));
    assert!(last(&run, "photo_fx").is_some_and(|fx| fx.contains("hud=0")));
    let again = the_same_shot(&run, &photos[0]);
    let first = apart(&again, &redrawn);
    println!("{tag}: the reopened shot against --from-png, {first} pixels apart");
    assert!(first < MOST_APART, "{tag}: another picture ({first})");

    let framed_run = reopened_from(image, &format!("{tag}-framed"), &framed);
    let craft = apart(&the_same_shot(&framed_run, &framed), &decode(&framed));
    println!("{tag}: the craft in frame, {craft} pixels apart");
    assert!(
        craft < MOST_APART,
        "{tag}: the craft or its plume differs ({craft})"
    );
    (run, photos, take)
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_pulse_photo_opens_photo_mode_on_its_camera_with_its_hud_row_and_no_intro() {
    let Some(image) = pulse() else {
        return;
    };
    let (run, photos, _take) = a_photo_reopens(&image, "pulse", false);
    // No boot movie was read: the menu's backdrop (270 pictures) is, the 1200 of the intro
    // are not.
    assert!(
        run.stderr.contains("270 picture(s)") && !run.stderr.contains("1200 picture(s)"),
        "{}",
        run.stderr
    );

    // The HUD row on comes back on.
    let on = reopened_from(&image, "pulse-hud", &photos[1]);
    assert!(last(&on, "photo_fx").is_some_and(|fx| fx.contains("hud=1")));
    let again = the_same_shot(&on, &photos[1]);
    let differing = apart(&again, &decode(&photos[1]));
    assert!(
        differing < MOST_APART,
        "the HUD is not as it was ({differing})"
    );

    // Dropped on the main menu, the same.
    let dropped = reopen(
        &image,
        "pulse-drop",
        &format!("boot; drop {}; {AGAIN}", photos[0].display()),
        &[],
    );
    assert_eq!(last(&dropped, "photo"), Some("free"));
    the_same_shot(&dropped, &photos[0]);
}

/// Pure's chase view is not a rotation: the shot's shear is carried into the reopened lens.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_pure_photo_of_the_sheared_view_opens_photo_mode_on_its_camera() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    a_photo_reopens(&image, "pure", true);
}

/// HD adapts its exposure over the frames it draws, and a headless drive draws almost none: the
/// shot and its redraw are the same picture only because a still shot's exposure is its own.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn an_hd_photo_is_drawn_again_at_the_exposure_it_was_saved_with() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let shots = oag_testdata::scratch::dir("photo-exposure-take-shots");
    let take = drive_unmodded(
        &image,
        "exposure-take",
        &format!("{TO_THE_RACE} {THREE_PHOTOS}"),
        &shots,
        &[],
    );
    assert!(take.status.success(), "{}", take.stderr);
    for (at, photo) in the_photos(&take).iter().enumerate() {
        let out = take.dir.join(format!("exposure-{at}.png"));
        let (stdout, redrawn) = from_png(GAME, &image, &take, photo, &out, &[]);
        assert!(stdout.contains("MATCH"), "{stdout}");
        let differing = apart(photo, &redrawn);
        println!("hd photo {at}: {differing} pixels apart from --from-png");
        assert!(differing < MOST_APART, "photo {at}: {differing}");
    }
}

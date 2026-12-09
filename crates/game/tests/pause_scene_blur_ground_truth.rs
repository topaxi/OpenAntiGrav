//! 2048's pause screen blurs the race under it (`PostFx_SceneBlur`, `0x8103b632`, switched on
//! by `PauseMenuTop`'s `<SceneBlur>`): `docs/ghidra/functions/vita-2048-eu-v104/scene-blur.md`.

use super::photo_mode_ground_truth::drive_binary;

/// The mean step between neighbouring pixels' grey over a patch of the track and the craft,
/// clear of every tile (x 30 to 55 %, y 35 to 75 % of the frame): what a blur takes away.
fn edge_energy(shot: &std::path::Path) -> f64 {
    let png = oag_texture::replacer::decode_png(&std::fs::read(shot).expect("the screenshot"))
        .expect("a PNG");
    let (w, h) = (png.width as usize, png.height as usize);
    let grey = |x: usize, y: usize| {
        let at = (y * w + x) * 4;
        png.rgba[at..at + 3]
            .iter()
            .map(|c| f64::from(*c))
            .sum::<f64>()
            / 3.0
    };
    let (mut sum, mut count) = (0.0, 0.0);
    for y in h * 35 / 100..h * 75 / 100 {
        for x in w * 30 / 100..w * 55 / 100 {
            sum += (grey(x + 1, y) - grey(x, y)).abs();
            count += 1.0;
        }
    }
    sum / count
}

/// The pause screen blurs the race under it, as the disc's `<SceneBlur>` in `PauseMenuTop`
/// switches on (`docs/ghidra/functions/vita-2048-eu-v104/scene-blur.md`): 1.5 s into the
/// pause, past the blur's 1.1 s ramp, the race's edges are mostly gone (a sixth of the race's
/// in the shots this was set from; the panel alone leaves nine tenths), and they are back the
/// moment the race runs again.
#[test]
#[ignore = "needs the extracted 2048 package in data/extracted/vita/PCSF00007 and a GPU adapter"]
fn the_pause_screen_blurs_the_race_and_the_resume_drops_it_at_once() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let shots = oag_testdata::scratch::dir("pause-scene-blur");
    let run = drive_binary(
        env!("CARGO_BIN_EXE_oag-game"),
        &source,
        "pause-y2048-blur",
        "boot; ticks 100; draw; screenshot SHOTS/y2048-race.png; press start; \
         until stage=menu; expect page=pause; ticks 90; draw; \
         screenshot SHOTS/y2048-paused.png; press start; until stage=race; ticks 1; draw; \
         screenshot SHOTS/y2048-resumed.png",
        &shots,
        &[],
    );
    assert!(run.status.success(), "{}", run.stderr);
    let race = edge_energy(&shots.join("y2048-race.png"));
    let paused = edge_energy(&shots.join("y2048-paused.png"));
    let resumed = edge_energy(&shots.join("y2048-resumed.png"));
    assert!(
        paused < 0.35 * race,
        "the paused race is blurred: edge energy {paused:.2} against the race's {race:.2}"
    );
    assert!(
        resumed > 0.6 * race,
        "the resumed race is sharp again: {resumed:.2} against {race:.2}"
    );
}

//! A display faster than 60 Hz draws the front end between its 60 Hz steps: `frames 0.25` makes
//! each frame a quarter of a tick, so consecutive shots land inside one step
//! (`docs/rendering/between-ticks.md`, "The front end"). Each test reads the picture that
//! moves while a step is held; with the blend dropped the shots of one step are identical.

use super::{drive, pulse};

/// The shots a script wrote, decoded.
fn shots(dir: &std::path::Path, names: &[&str]) -> Vec<oag_texture::replacer::Image> {
    names
        .iter()
        .map(|name| {
            let bytes = std::fs::read(dir.join(format!("{name}.png"))).expect("a screenshot");
            oag_texture::replacer::decode_png(&bytes).expect("a PNG")
        })
        .collect()
}

/// Pixels whose colour differs by more than 30 summed levels.
fn differing(a: &oag_texture::replacer::Image, b: &oag_texture::replacer::Image) -> usize {
    a.rgba
        .chunks_exact(4)
        .zip(b.rgba.chunks_exact(4))
        .filter(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c]) as u32).sum::<u32>() > 30)
        .count()
}

/// A page change zooms and fades the page being left and the page arriving: three shots inside
/// one step of the half-second change each differ from the last. The change's final step is
/// blended too, but a drive cannot hold it for a shot.
#[test]
#[ignore = "needs pulse-psp-eu.chd under data/images and a GPU adapter"]
fn a_page_change_moves_between_the_60_hz_steps() {
    let Some(image) = pulse() else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-between-change");
    let shot = |name: &str| dir.join(format!("{name}.png")).display().to_string();
    let script = format!(
        "boot; select racebox; frames 0.25; press cross; ticks 80; \
         screenshot {}; screenshot {}; screenshot {}",
        shot("a"),
        shot("b"),
        shot("c")
    );
    let run = drive(&image, "between-change", &script, None);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let frames = shots(&dir, &["a", "b", "c"]);
    for pair in frames.windows(2) {
        let moved = differing(&pair[0], &pair[1]);
        assert!(
            moved > 5000,
            "the change moves inside a step: {moved} pixels"
        );
    }
}

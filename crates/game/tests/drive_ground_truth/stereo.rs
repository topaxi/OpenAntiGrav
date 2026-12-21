//! Stereo 3D in the window's own code path on HD (`docs/rendering/stereo.md`, "Wired"): the
//! front end, a race and the pause screen are drawn into both halves of a packed output, the
//! halves are equal at `3D Power` 0 and differ at 100, and a pointer in either half lands on the
//! same row.

use super::drive_with;
use oag_texture::replacer::{Image, decode_png};
use std::path::Path;

fn shot(path: &Path) -> Image {
    decode_png(&std::fs::read(path).expect("a screenshot")).expect("a PNG")
}

/// Pixels that differ between a side-by-side picture's two halves.
fn halves_differ(image: &Image) -> usize {
    let half = image.width as usize / 2;
    image
        .rgba
        .chunks_exact(image.width as usize * 4)
        .map(|row| {
            row[..half * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .zip(row[half * 4..half * 8].as_chunks::<4>().0)
                .filter(|(left, right)| left != right)
                .count()
        })
        .sum()
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn a_side_by_side_race_is_readable_and_clickable_in_both_halves() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-shots");
    let path = |name: &str| dir.join(name);
    // The RACEBOX tab's place in each half of a 1440x816 window, so either click lands only
    // through the packing.
    for (power, tag, tab) in [("0", "flat", "268 148"), ("100", "deep", "988 148")] {
        let script = format!(
            "boot; ticks 30; screenshot {menu}; mouse {tab}; click; until page=race; \
             ticks 20; set race.mode=single_race; select launch_race; press cross; \
             until screen=picker; press cross; until screen.id=ship-select; press cross; \
             until stage=race within 3000; ticks 320; screenshot {race}; escape; ticks 60; \
             screenshot {pause}",
            menu = path(&format!("{tag}-menu.png")).display(),
            race = path(&format!("{tag}-race.png")).display(),
            pause = path(&format!("{tag}-pause.png")).display(),
        );
        let run = drive_with(
            &image,
            &format!("stereo-{tag}"),
            &script,
            None,
            &[("OAG_STEREO", "side-by-side"), ("OAG_STEREO_POWER", power)],
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
    }
    for name in ["flat-menu", "flat-race", "flat-pause", "deep-menu"] {
        let image = shot(&path(&format!("{name}.png")));
        assert_eq!(halves_differ(&image), 0, "{name}");
    }
    // Not vacuous: at full power the two eyes are two pictures.
    for name in ["deep-race", "deep-pause"] {
        let image = shot(&path(&format!("{name}.png")));
        assert!(halves_differ(&image) > 10_000, "{name}");
    }
}

/// The DISPLAY page's rows alone, with no environment switch, turn stereo on, change its output
/// and turn it off again, each at once.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_3d_rows_switch_the_output_while_the_game_runs() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-rows");
    let path = |name: &str| dir.join(format!("{name}.png")).display().to_string();
    let script = format!(
        "boot; ticks 30; mouse 952 150; click; until page=options; select display; \
         press cross; until page=display; set stereo.mode=on; ticks 10; screenshot {on}; \
         set stereo.output=frame-packed; ticks 10; screenshot {packed}; \
         set stereo.mode=off; ticks 10; screenshot {off}",
        on = path("on"),
        packed = path("packed"),
        off = path("off"),
    );
    let run = drive_with(&image, "stereo-rows", &script, None, &[]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let on = shot(&dir.join("on.png"));
    assert_eq!(halves_differ(&on), 0, "side by side");
    // Frame-packed: two 720-line eyes and a 30-line gap, letterboxed into the window.
    let packed = shot(&dir.join("packed.png"));
    let row = |y: u32| {
        let at = (y * packed.width * 4) as usize;
        &packed.rgba[at..at + packed.width as usize * 4]
    };
    for y in 0..400 {
        assert_eq!(row(y), row(y + 416), "frame-packed row {y}");
    }
    assert!(
        halves_differ(&shot(&dir.join("off.png"))) > 10_000,
        "mono again"
    );
}

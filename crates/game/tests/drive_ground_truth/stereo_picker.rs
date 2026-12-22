//! The ship-select craft in stereo 3D (`docs/rendering/stereo.md`, "The ship-select craft"): the
//! eyes are equal at `3D Power` 0, the craft sits behind the screen at 100 and the screen's text
//! stays on it. Pure's screen draws stills and no craft, so its eyes are equal at both.

use super::drive_with;
use super::stereo::{halves_differ, shift, shot};

/// The craft in the left half, and how far right of it the right eye's is, in half-width pixels.
type Craft = ((usize, usize, usize, usize), std::ops::RangeInclusive<i32>);

/// Where one title's picture is read, in a side-by-side 1440x816 window.
struct Page {
    image: &'static str,
    tag: &'static str,
    craft: Option<Craft>,
    /// The screen's title, which does not move.
    title: (usize, usize, usize, usize),
}

fn check(page: &Page) {
    let Some(image) = oag_testdata::image(page.image) else {
        return;
    };
    let dir = oag_testdata::scratch::dir(&format!("drive-stereo-picker-{}", page.tag));
    let mods = dir.join("no-mods");
    for power in ["0", "100"] {
        let still = dir.join(format!("{power}.png"));
        let preview = if page.craft.is_some() {
            "until screen.preview=Assegai within 100000; "
        } else {
            ""
        };
        let script = format!(
            "boot; select racebox; press cross; until page=race; ticks 20; \
             select launch_race; press cross; until screen=picker; press cross; \
             until screen.id=ship-select; {preview}ticks 90; screenshot {}",
            still.display()
        );
        let run = drive_with(
            &image,
            &format!("stereo-picker-{}-{power}", page.tag),
            &script,
            None,
            &[
                ("OAG_STEREO", "side-by-side"),
                ("OAG_STEREO_POWER", power),
                ("OAG_MODS", mods.to_str().expect("a path")),
            ],
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let picture = shot(&still);
        let half = picture.width as usize / 2;
        let differ = halves_differ(&picture);
        let Some((craft, moved)) = page.craft.clone().filter(|_| power == "100") else {
            assert_eq!(differ, 0, "{} at {power}", page.tag);
            continue;
        };
        let by = shift((&picture, &picture), craft, (half, 0));
        assert!(
            moved.contains(&by),
            "{}: the craft moved {by} half px, want {moved:?}",
            page.tag
        );
        let by = shift((&picture, &picture), page.title, (half, 0));
        assert_eq!(by, 0, "{}: the screen's title moved", page.tag);
    }
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_ship_select_draws_its_craft_at_depth() {
    check(&Page {
        image: "hdfury-ps3-eu-dec.iso",
        tag: "hd",
        craft: Some(((290, 230, 300, 250), 8..=12)),
        title: (80, 70, 170, 50),
    });
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_ship_select_draws_its_craft_at_depth() {
    check(&Page {
        image: "pulse-psp-eu.chd",
        tag: "pulse",
        craft: Some(((100, 210, 230, 345), 5..=9)),
        title: (70, 10, 150, 40),
    });
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_ship_select_has_no_craft_to_move() {
    check(&Page {
        image: "pure-psp-eu.chd",
        tag: "pure",
        craft: None,
        title: (0, 0, 1, 1),
    });
}

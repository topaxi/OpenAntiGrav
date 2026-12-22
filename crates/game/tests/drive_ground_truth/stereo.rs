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
    // The tab and menu places below are those of a run with no mods.
    let mods = dir.join("no-mods");
    let mods = mods.to_str().expect("a path");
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
            &[
                ("OAG_STEREO", "side-by-side"),
                ("OAG_STEREO_POWER", power),
                ("OAG_MODS", mods),
            ],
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
    let mods = dir.join("no-mods");
    let run = drive_with(
        &image,
        "stereo-rows",
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
    );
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

/// The title chooser belongs to no title and follows the player's mode: both halves the same.
#[test]
#[ignore = "needs a disc image under data/images"]
fn the_title_chooser_is_packed_too() {
    let Some(_) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-chooser");
    let still = dir.join("chooser.png");
    let status = super::game_binary()
        .args(["--launcher", "--no-audio", "--no-soundtrack"])
        .args([
            "--drive",
            &format!("ticks 120; screenshot {}", still.display()),
        ])
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("OAG_MODS", dir.join("no-mods"))
        .env("OAG_TRACKS", dir.join("no-tracks"))
        .env("OAG_STEREO", "side-by-side")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .status()
        .expect("running oag-game");
    assert!(status.success());
    let image = shot(&still);
    assert_eq!(halves_differ(&image), 0, "the chooser's halves");
    let left_lit = image
        .rgba
        .chunks_exact(image.width as usize * 4)
        .flat_map(|row| row[..image.width as usize * 2].as_chunks::<4>().0)
        .filter(|pixel| pixel[..3].iter().any(|&c| c > 128))
        .count();
    assert!(left_lit > 1000, "a blank half");
}

/// The pause screen draws its button hints over the race, so a DISPLAY page long enough to
/// scroll has to stop its rows where the front end's footer is.
#[test]
#[ignore = "needs a disc image under data/images"]
fn the_rows_opened_from_pause_stop_above_the_button_hints() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-pause-rows");
    let still = dir.join("display.png");
    let script = format!(
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker; press cross; until screen.id=ship-select; press cross; \
         until stage=race within 6000; ticks 300; escape; ticks 60; select \"game options\"; \
         press cross; until page=options; select display; press cross; until page=display; \
         select back; ticks 60; screenshot {}",
        still.display()
    );
    let mods = dir.join("no-mods");
    let run = drive_with(
        &image,
        "stereo-pause-rows",
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
    );
    assert!(
        run.output.status.success(),
        "{}",
        String::from_utf8_lossy(&run.output.stderr)
    );
    // BACK is the last row and focused, so the lowest selection red is the list's end.
    let image = shot(&still);
    let lowest = image
        .rgba
        .chunks_exact(image.width as usize * 4)
        .enumerate()
        .filter(|(_, row)| {
            row[181 * 4..530 * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] > 90 && p[1] < 40 && p[2] < 70)
                .count()
                > 100
        })
        .map(|(y, _)| y)
        .next_back()
        .expect("a focused row");
    assert!(lowest < 700, "the list ends at y={lowest}, under the hints");
}

/// From a boot to a race on the grid, by the title's own menus.
const TO_A_RACE: &str = "boot; select racebox; press cross; until page=race; \
    select launch_race; press cross; until screen=picker; press cross; \
    until screen.id=ship-select; press cross; until stage=race within 6000";

/// While 3D draws two eyes, a Pulse (PSP or PS2) or Pure race sorts its blended scenery by
/// depth whatever the player's SCENERY SORT says, with the pipelines it needs built; with 3D off
/// the player's own choice is back. Switched in the pause menu, the sort that race draws with
/// follows at once (`docs/rendering/stereo.md`, "Pulse and Pure").
#[test]
#[ignore = "needs a Pulse PSP, a Pulse PS2 and a Pure disc image under data/images"]
fn a_race_in_3d_sorts_its_scenery_by_depth_and_gives_it_back() {
    for name in ["pulse-psp-eu.chd", "pulse-ps2-eu.chd", "pure-psp-eu.chd"] {
        let Some(image) = oag_testdata::image(name) else {
            continue;
        };
        let dir = oag_testdata::scratch::dir("drive-stereo-sort");
        let mods = dir.join("no-mods");
        // Pause, change `stereo.mode`, resume.
        let toggle = |mode: &str| {
            format!(
                "press start; until stage=menu; expect page=pause; config stereo.mode={mode}; \
                 select continue; press cross; until stage=race within 300"
            )
        };
        // A drive draws only the frames it is asked for, so each check takes a picture first.
        let shot = |name: &str| format!("screenshot {}", dir.join(name).display());
        let script = format!(
            "{TO_A_RACE}; ticks 30; {mono}; expect scenery_sort=original; \
             {on}; ticks 30; {deep}; expect scenery_sort=depth; \
             until foliage_pending=0 within 1200; ticks 60; {built}; expect foliage_missed=0; \
             {off}; ticks 30; {again}; expect scenery_sort=original; quit",
            on = toggle("on"),
            off = toggle("off"),
            mono = shot("mono.png"),
            deep = shot("deep.png"),
            built = shot("built.png"),
            again = shot("again.png"),
        );
        let run = drive_with(
            &image,
            "stereo-sort",
            &script,
            None,
            &[("OAG_MODS", mods.to_str().expect("a path"))],
        );
        assert!(
            run.output.status.success(),
            "{name}: {}",
            run.why_not_success()
        );
        // A race that starts in 3D builds the pipelines at load.
        let started = drive_with(
            &image,
            "stereo-sort-loaded",
            &format!(
                "{TO_A_RACE}; ticks 30; screenshot {}; expect scenery_sort=depth; \
                 expect foliage_pending=0; expect foliage_missed=0; quit",
                dir.join("loaded.png").display()
            ),
            None,
            &[
                ("OAG_MODS", mods.to_str().expect("a path")),
                ("OAG_STEREO", "side-by-side"),
            ],
        );
        assert!(
            started.output.status.success(),
            "{name}: {}",
            started.why_not_success()
        );
    }
}

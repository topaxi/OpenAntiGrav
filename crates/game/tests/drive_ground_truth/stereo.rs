//! Stereo 3D in the window's own code path on HD (`docs/rendering/stereo.md`, "Wired"): the
//! front end, a race and the pause screen are drawn into both halves of a packed output, the
//! halves are equal at `3D Power` 0 and differ at 100, and a pointer in either half lands on the
//! same row.

use super::drive_with;
use super::screens::TO_THE_SEATS;
use oag_texture::replacer::{Image, decode_png};
use std::path::Path;

pub(super) fn shot(path: &Path) -> Image {
    decode_png(&std::fs::read(path).expect("a screenshot")).expect("a PNG")
}

/// The horizontal shift of `right`'s region against `left`'s, in pixels, that makes them most
/// alike: positive means the right eye's content sits to the right. The region is given in
/// `left`'s coordinates and read `(dx, dy)` further on in `right`.
pub(super) fn shift(
    (left, right): (&Image, &Image),
    (x, y, w, h): (usize, usize, usize, usize),
    (dx, dy): (usize, usize),
) -> i32 {
    let patch = |image: &Image, x: usize, y: usize| -> Vec<f64> {
        let mut values: Vec<f64> = (y..y + h)
            .flat_map(|row| (x..x + w).map(move |column| (column, row)))
            .map(|(column, row)| {
                let at = (row * image.width as usize + column) * 4;
                image.rgba[at..at + 3].iter().map(|&c| f64::from(c)).sum()
            })
            .collect();
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        values.iter_mut().for_each(|v| *v -= mean);
        values
    };
    let from = patch(left, x, y);
    (-40..=40)
        .map(|by| {
            let to = patch(right, (x + dx).wrapping_add_signed(by as isize), y + dy);
            let dot: f64 = from.iter().zip(&to).map(|(a, b)| a * b).sum();
            let norm: f64 = to.iter().map(|b| b * b).sum::<f64>().sqrt();
            (by, dot / norm.max(1.0))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |best| best.0)
}

/// Where the strongly red pixels of a region sit, horizontally, from the region's left edge:
/// the lock-on ring against the track.
fn red_centre(image: &Image, (x, y, w, h): (usize, usize, usize, usize)) -> Option<f64> {
    let columns: Vec<usize> = (y..y + h)
        .flat_map(|row| (x..x + w).map(move |column| (column, row)))
        .filter(|&(column, row)| {
            let at = (row * image.width as usize + column) * 4;
            image.rgba[at] > 180 && image.rgba[at + 1] < 70 && image.rgba[at + 2] < 70
        })
        .map(|(column, _)| column - x)
        .collect();
    (columns.len() > 100).then(|| columns.iter().sum::<usize>() as f64 / columns.len() as f64)
}

/// The front end's animated backdrop sits behind the screen by the mode-1 pair, and its text on
/// it (`docs/rendering/stereo.md`, "Sights, the race camera and the backdrop, read live"). Top
/// and bottom keeps the full width, so a shift reads in picture pixels.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_menu_backdrop_sits_behind_the_screen_and_its_text_on_it() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-backdrop");
    let still = dir.join("menu.png");
    let mods = dir.join("no-mods");
    let run = drive_with(
        &image,
        "stereo-backdrop",
        &format!("boot; ticks 240; screenshot {}", still.display()),
        None,
        &[
            ("OAG_STEREO", "top-bottom"),
            ("OAG_MODS", mods.to_str().expect("a path")),
        ],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let image = shot(&still);
    let half = image.height as usize / 2;
    // The title and the navigation legend stay put.
    for region in [(180, 40, 460, 30), (180, 355, 320, 16)] {
        let by = shift((&image, &image), region, (0, half));
        assert_eq!(by, 0, "text at {region:?} moved between the eyes");
    }
    // The cloud: uncrossed, so the right eye's content sits to the right, and no farther than
    // the far field's `2 * (65 / 900) * 0.2 * 720` = 20.8 px of this 1440.
    for region in [(780, 10, 220, 35), (850, 100, 450, 120)] {
        let by = shift((&image, &image), region, (0, half));
        assert!(
            (5..=22).contains(&by),
            "the backdrop at {region:?} moved {by} px"
        );
    }
}

/// The capture path and the window's own path draw the lock-on ring at the marked craft's depth
/// and the HUD around it on the screen: the Missile ring sits apart between the eyes, the lap
/// counter does not.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_missile_sight_is_drawn_at_depth_in_the_capture_and_the_window() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-sight");
    let mods = dir.join("no-mods");
    let mods = mods.to_str().expect("a path");
    let capture = dir.join("sight.png");
    let status = super::game_binary()
        .arg(&image)
        .args([
            "--race",
            "--mode",
            "single_race",
            "--no-audio",
            "--no-soundtrack",
        ])
        .args(["--track", r"Data\Environments\01_Vineta_K\track.vex"])
        .args([
            "--give",
            "missile",
            "--ticks",
            "420",
            "--size",
            "1280x720",
            "--screenshot",
        ])
        .arg(&capture)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("OAG_MODS", mods)
        .env("OAG_STEREO", "anaglyph")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .status()
        .expect("running oag-game");
    assert!(status.success());
    let [left, right] = ["sight-left.png", "sight-right.png"].map(|name| shot(&dir.join(name)));
    let ring = (520, 210, 90, 90);
    let at = |image: &Image| red_centre(image, ring).expect("a ring");
    let disparity = at(&left) - at(&right);
    // Uncrossed, at most the far field's 52 px of 1280.
    assert!(
        (-52.5..-25.0).contains(&disparity),
        "capture: {disparity} px"
    );
    let lap = (90, 60, 110, 100);
    let by = shift((&left, &right), lap, (0, 0));
    assert_eq!(by, 0, "capture: the lap counter moved");

    // The window's own path, side by side: each eye is squeezed to half the 1440.
    let window = dir.join("window.png");
    let script = format!(
        "boot; ticks 30; mouse 268 148; click; until page=race; ticks 20; \
         set race.mode=single_race; select launch_race; press cross; until screen=picker; \
         press cross; until screen.id=ship-select; press cross; until stage=race within 3000; \
         ticks 320; press cross; ticks 420; screenshot {}",
        window.display()
    );
    let status = super::game_binary()
        .arg(&image)
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--seed",
            "2",
            "--give",
            "missile",
            "--drive",
            &script,
        ])
        .env("XDG_CONFIG_HOME", dir.join("window-config"))
        .env("XDG_DATA_HOME", dir.join("window-data"))
        .env("XDG_STATE_HOME", dir.join("window-state"))
        .env("OAG_MODS", mods)
        .env("OAG_STEREO", "side-by-side")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .status()
        .expect("running oag-game");
    assert!(status.success());
    let window = shot(&window);
    let half = window.width as usize / 2;
    let ring = (290, 245, 80, 90);
    let moved = red_centre(&window, ring).expect("a ring")
        - red_centre(&window, (ring.0 + half, ring.1, ring.2, ring.3)).expect("a ring");
    // The far field's 52 px of 1280 is 29.25 half pixels here, and the marked craft is near it. A
    // ring that shrank with the HUD's safe area would move a tenth less.
    assert!((-29.5..-27.5).contains(&moved), "window: {moved} half px");
    let lap = (60, 75, 80, 100);
    let by = shift((&window, &window), lap, (half, 0));
    assert_eq!(by, 0, "window: the lap counter moved");
}

/// Pixels that differ between a side-by-side picture's two halves.
pub(super) fn halves_differ(image: &Image) -> usize {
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
    for name in ["flat-menu", "flat-race", "flat-pause"] {
        let image = shot(&path(&format!("{name}.png")));
        assert_eq!(halves_differ(&image), 0, "{name}");
    }
    // Not vacuous: at full power the two eyes are two pictures.
    for name in ["deep-menu", "deep-race", "deep-pause"] {
        let image = shot(&path(&format!("{name}.png")));
        assert!(halves_differ(&image) > 10_000, "{name}");
    }
}

/// A two-seat race in 3D through the window's own draw: side by side, both eyes are drawn (equal
/// at `3D Power` 0, different at 100) with no warning that the split is drawn mono.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_split_screen_race_in_3d_has_two_eyes_in_the_window() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-split");
    let mods = dir.join("no-mods");
    for (power, tag) in [("0", "flat"), ("100", "deep")] {
        let still = dir.join(format!("{tag}.png"));
        let script = format!(
            "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
             press cross; until screen=picker; ticks 30; press cross; \
             until screen.id=ship-select; ticks 30; press cross; ticks 10; press cross@1; \
             until stage=race within 6000; ticks 320; screenshot {}",
            still.display()
        );
        let run = super::drive_args(
            &image,
            &format!("stereo-split-{tag}"),
            &script,
            None,
            &[
                ("OAG_STEREO", "side-by-side"),
                ("OAG_STEREO_POWER", power),
                ("OAG_MODS", mods.to_str().expect("a path")),
            ],
            &["--players", "2", "--preseat"],
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let image = shot(&still);
        let differ = halves_differ(&image);
        if power == "0" {
            assert_eq!(differ, 0, "the eyes are not one picture at 0");
        } else {
            assert!(differ > 10_000, "{differ} pixels differ at 100");
        }
    }
}

/// The 3D BUTTON row reads a combination, keeps it in the settings, and the combination then
/// switches 3D on and off in the menus and in a race. A lone button the game uses is not
/// taken, and Back alone unbinds.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_3d_button_is_read_in_and_switches_3d_anywhere() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-button");
    let path = |name: &str| dir.join(format!("{name}.png")).display().to_string();
    let press = "shortcut down Select; shortcut down RightThumb; \
                 shortcut up RightThumb; shortcut up Select; ticks 10";
    let script = format!(
        "boot; ticks 30; mouse 952 150; click; until page=options; select display; \
         press cross; until page=display; select 3D; press cross; until page=stereo; \
         {press}; expect page=stereo; screenshot {unbound}; \
         press circle; until page=display; press circle; until page=options; ticks 30; \
         select controls; press cross; until page=controls; \
         select \"3D BUTTON\"; press cross; ticks 5; screenshot {asking}; \
         shortcut down South; shortcut up South; ticks 5; {press}; screenshot {bound}; \
         {press}; screenshot {on}; {press}; screenshot {off}; \
         press circle; until page=options; \
         ticks 30; press circle; until page=main; ticks 60; mouse 480 148; click; until page=race; \
         select launch_race; press cross; until screen.id=track-select; ticks 30; press cross; until screen.id=ship-select; ticks 30; press cross; until stage=race within 6000; ticks 300; \
         {press}; ticks 30; screenshot {race}",
        unbound = path("unbound"),
        asking = path("asking"),
        bound = path("bound"),
        on = path("on"),
        off = path("off"),
        race = path("race"),
    );
    let mods = dir.join("no-mods");
    let run = drive_with(
        &image,
        "stereo-button",
        &script,
        None,
        &[
            ("OAG_MODS", mods.to_str().expect("a path")),
            // Both eyes one picture, so two of them side by side are told from one by equality.
            ("OAG_STEREO_POWER", "0"),
        ],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let differ = |name: &str| halves_differ(&shot(&dir.join(format!("{name}.png"))));
    for mono in ["unbound", "bound", "off"] {
        assert_ne!(differ(mono), 0, "{mono} is drawn once");
    }
    for stereo in ["on", "race"] {
        assert_eq!(differ(stereo), 0, "{stereo} is two eyes side by side");
    }
}

/// The 3D page's rows alone, with no environment switch, turn stereo on, change its output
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
         press cross; until page=display; select 3D; press cross; until page=stereo; set stereo.mode=on; set stereo.power=0; ticks 10; screenshot {on}; \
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

/// 3D switched off, frames drawn mono, and on again: the right eye starts from the left eye's
/// backdrop and exposure and not from those of the frames before, so at `3D Power` 0 the eyes are
/// equal at once.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_right_eye_keeps_no_old_backdrop_after_3d_off() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-stereo-toggle");
    let config = dir.join("config");
    std::fs::create_dir_all(config.join("oag")).expect("a config dir");
    std::fs::write(
        config.join("oag/settings.toml"),
        "[stereo]\nmode = true\npower = 0\noutput = \"side-by-side\"\n",
    )
    .expect("a settings file");
    let (on, again) = (dir.join("on.png"), dir.join("again.png"));
    let off = format!("screenshot {}; ticks 40; ", dir.join("off.png").display());
    let script = format!(
        "boot; ticks 60; screenshot {}; config stereo.mode=off; ticks 40; {off}{off}\
         config stereo.mode=on; ticks 1; screenshot {}; quit",
        on.display(),
        again.display()
    );
    let status = super::game_binary()
        .arg(&image)
        .args([
            "--no-audio",
            "--no-effects",
            "--no-intro",
            "--no-soundtrack",
            "--drive",
            &script,
        ])
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("OAG_MODS", dir.join("no-mods"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .status()
        .expect("running oag-game");
    assert!(status.success());
    assert_eq!(halves_differ(&shot(&on)), 0, "3D on");
    assert_eq!(halves_differ(&shot(&again)), 0, "3D on again");
}

/// The title chooser belongs to no title and follows the player's mode: its focused card stands in
/// front of the screen, its heading and footer on it, and both eyes are one picture at `3D Power` 0.
#[cfg(unix)]
#[test]
#[ignore = "needs the Pulse and Pure PSP images in data/images/"]
fn the_title_chooser_has_its_focused_card_in_front() {
    let dir = oag_testdata::scratch::dir("drive-stereo-chooser");
    let images = dir.join("data/images");
    std::fs::create_dir_all(&images).expect("a library");
    for name in ["pulse-psp-eu.chd", "pure-psp-eu.chd"] {
        let Some(image) = oag_testdata::image(name) else {
            return;
        };
        std::os::unix::fs::symlink(image, images.join(name)).expect("a link");
    }
    let shots = ["0", "100"].map(|power| {
        let still = dir.join(format!("chooser-{power}.png"));
        let status = super::game_binary()
            .args(["--launcher", "--no-audio", "--no-soundtrack"])
            .args([
                "--drive",
                &format!("wait 4000; ticks 120; screenshot {}", still.display()),
            ])
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_DATA_HOME", dir.join("data-home"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("OAG_MODS", dir.join("no-mods"))
            .env("OAG_TRACKS", dir.join("no-tracks"))
            .env("OAG_STEREO", "side-by-side")
            .env("OAG_STEREO_POWER", power)
            .env_remove("OAG_IMAGE")
            .env_remove("APPIMAGE")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .current_dir(&*dir)
            .status()
            .expect("running oag-game");
        assert!(status.success());
        shot(&still)
    });
    let [flat, deep] = shots;
    assert_eq!(halves_differ(&flat), 0, "3D Power 0");
    assert!(halves_differ(&deep) > 10_000, "the focused card");
    let height = deep.height as usize;
    for (name, rows) in [
        ("heading", 0..height / 5),
        ("footer", height * 19 / 20..height),
    ] {
        let band = Image {
            width: deep.width,
            height: rows.len() as u32,
            rgba: deep.rgba
                [rows.start * deep.width as usize * 4..rows.end * deep.width as usize * 4]
                .to_vec(),
        };
        assert_eq!(halves_differ(&band), 0, "the {name} is on the screen");
    }
}

/// The pause screen draws its button hints over the race, so a 3D page long enough to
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
         select 3D; press cross; until page=stereo; \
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
/// The menus walked from the boot to a race launched, on Pulse and Pure.
pub(super) const TO_A_RACE_ON_PULSE: &str = "boot; select racebox; press cross; until page=race; \
    select launch_race; press cross; until screen=picker; press cross; \
    until screen.id=ship-select; press cross";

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

/// A race on HD in the window's own path, eight frames drawn in a row, and the state hash and
/// last picture of it.
fn eight_frames(
    image: &Path,
    tag: &str,
    env: &[(&str, &str)],
    reconstruction: &str,
) -> (String, Image) {
    let dir = oag_testdata::scratch::dir(&format!("drive-{tag}-shots"));
    let still = dir.join("frame.png");
    let shots: String = (0..8)
        .map(|_| format!("ticks 1; screenshot {}; ", still.display()))
        .collect();
    let script = format!(
        "boot; select racebox; press cross; until page=race; ticks 20; \
         set race.mode=single_race; select launch_race; press cross; until screen=picker; \
         press cross; until screen.id=ship-select; press cross; until stage=race within 3000; \
         until sim_tick=200 within 6000; {shots}quit"
    );
    let mods = dir.join("no-mods");
    let mut env = env.to_vec();
    env.push(("OAG_MODS", mods.to_str().expect("a path")));
    let run = super::drive_args(
        image,
        tag,
        &script,
        None,
        &env,
        &["--reconstruction", reconstruction, "--render-scale", "60"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let hash = run
        .states
        .iter()
        .rev()
        .find_map(|state| super::text(state, &["hash"]))
        .expect("a race state")
        .to_string();
    (hash, shot(&still))
}

/// FSR 3 in 3D at `3D Power` 0: both eyes come out the same after several frames, side by side
/// and frame-packed, with the warm-up frames the game draws before the race counted only once.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn fsr3_eyes_are_equal_at_zero_power_in_both_packings() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let (_, side) = eight_frames(
        &image,
        "stereo-fsr3-zero-side",
        &[("OAG_STEREO", "side-by-side"), ("OAG_STEREO_POWER", "0")],
        "fsr3",
    );
    assert_eq!(halves_differ(&side), 0, "side by side");
    let (_, packed) = eight_frames(
        &image,
        "stereo-fsr3-zero-packed",
        &[("OAG_STEREO", "frame-packed"), ("OAG_STEREO_POWER", "0")],
        "fsr3",
    );
    let row = |y: u32| {
        let at = (y * packed.width * 4) as usize;
        &packed.rgba[at..at + packed.width as usize * 4]
    };
    let differing: usize = (0..400)
        .map(|y| {
            row(y)
                .as_chunks::<4>()
                .0
                .iter()
                .zip(row(y + 416).as_chunks::<4>().0)
                .filter(|(first, second)| first != second)
                .count()
        })
        .sum();
    assert_eq!(differing, 0, "frame-packed");
}

/// The window's own path runs FSR 3 for both eyes: at the same simulated instant, each half
/// differs from what FSR 1 shows. Fails when the window resolves stereo spatially.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_window_reconstructs_both_eyes_with_fsr3() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let env = [("OAG_STEREO", "side-by-side")];
    let (temporal_hash, temporal) = eight_frames(&image, "stereo-fsr3-deep", &env, "fsr3");
    let (spatial_hash, spatial) = eight_frames(&image, "stereo-fsr1-deep", &env, "fsr1");
    assert_eq!(
        temporal_hash, spatial_hash,
        "the two runs differ in their race"
    );
    let half = temporal.width as usize / 2;
    let differing = |from: usize| {
        temporal
            .rgba
            .chunks_exact(temporal.width as usize * 4)
            .zip(spatial.rgba.chunks_exact(spatial.width as usize * 4))
            .map(|(a, b)| {
                a[from * 4..(from + half) * 4]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(b[from * 4..(from + half) * 4].as_chunks::<4>().0)
                    .filter(|(a, b)| a != b)
                    .count()
            })
            .sum::<usize>()
    };
    let (left, right) = (differing(0), differing(half));
    assert!(left > 10_000, "the left eye: {left} pixels differ");
    assert!(right > 10_000, "the right eye: {right} pixels differ");
}

//! A picture in the skin folder is a row of Ship Select and the paint of the race that follows,
//! on both Pulse discs (`docs/gameplay/player-skins.md`).

/// Puts one picture in the profile's own skin folder, takes Ship Select to it and into a race.
/// The player's pictures close the row, after the disc's skins and hulls, so one step to the left
/// of the first value is the picture however many the disc offers.
fn drive_a_picked_skin(image: &str, tag: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let folder = scratch.join("data/oag/skins/wipeout-pulse/Feisar");
    std::fs::create_dir_all(&folder).expect("the skin folder");
    let pixels: Vec<u8> = [200u8, 30, 30, 255].repeat(256 * 256);
    std::fs::write(
        folder.join("Loud.png"),
        oag_texture::png::encode_rgba(256, 256, &pixels),
    )
    .expect("writing the picture");

    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker within 600; press cross; until screen.id=ship-select; \
         select Feisar; until screen.preview=Feisar within 3600; \
         press left; ticks 30; press cross; \
         until stage=race within 6000; config graphics.perf_overlay=fps",
        None,
        &[(
            "RUST_LOG",
            "oag_game=debug,oag_raceplay=debug,oag_livery=debug",
        )],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        race_flew_it(&run.stderr()),
        "the race flew no player skin:\n{}",
        run.stderr()
    );

    // The next launch: Ship Select opens on the pick, so a bare confirm flies it again.
    const AGAIN: &str = "boot; select racebox; press cross; until page=race; \
        select launch_race; press cross; until screen=picker within 600; press cross; \
        until screen.id=ship-select; until screen.preview=Feisar within 3600; press cross; \
        until stage=race within 6000";
    let again = super::drive_again(run, &image, AGAIN, LOG);
    assert!(again.output.status.success(), "{}", again.why_not_success());
    assert!(
        race_flew_it(&again.stderr()),
        "the pick was not remembered:\n{}",
        again.stderr()
    );

    // The file gone: the same pick races the normal paint and says why at debug level only.
    std::fs::remove_file(
        again
            .profile
            .join("data/oag/skins/wipeout-pulse/Feisar/Loud.png"),
    )
    .expect("removing the picture");
    let gone = super::drive_again(again, &image, AGAIN, LOG);
    assert!(gone.output.status.success(), "{}", gone.why_not_success());
    let stderr = gone.stderr();
    assert!(!race_flew_it(&stderr), "{stderr}");
    assert!(stderr.contains("racing the normal paint"), "{stderr}");
    assert!(!stderr.contains("[ERROR"), "{stderr}");
}

const LOG: &[(&str, &str)] = &[(
    "RUST_LOG",
    "oag_game=debug,oag_raceplay=debug,oag_livery=debug",
)];

/// Whether the race's own hull took the picture: a preview's report line starts with `preview `.
fn race_flew_it(stderr: &str) -> bool {
    stderr.lines().any(|line| {
        line.contains("Loud.png: player skin at 256x256")
            && !line.contains("preview ")
            && !line.contains(" 0 texture slot(s)")
    })
}

/// A solid picture, saved whole over `path`.
fn save(path: &std::path::Path, colour: [u8; 3]) {
    let pixels: Vec<u8> = [colour[0], colour[1], colour[2], 255].repeat(256 * 256);
    let png = oag_texture::png::encode_rgba(256, 256, &pixels);
    oag_io::write(path, &png).expect("writing the picture");
}

/// How many pixels of the drive's `name` screenshot are mostly red, and mostly blue.
fn paint_of(profile: &std::path::Path, name: &str) -> (usize, usize) {
    let count = |strong: usize, weak: usize| {
        pixels_of(profile, name, |p| {
            p[strong] > 60 && p[weak] < p[strong] / 3 && p[1] < p[strong] / 3
        })
    };
    (count(0, 2), count(2, 0))
}

/// How many pixels of the drive's `name` screenshot `wanted` accepts.
fn pixels_of(profile: &std::path::Path, name: &str, wanted: impl Fn(&[u8; 4]) -> bool) -> usize {
    let bytes = std::fs::read(profile.join(name)).expect("the screenshot");
    let image = oag_texture::replacer::decode_png(&bytes).expect("a PNG");
    image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| wanted(p))
        .count()
}

/// A picture saved while Ship Select shows it repaints the craft, and one dropped in beside it
/// joins the row, without leaving the screen.
/// `offered` is how many values the disc itself puts on the row.
fn drive_a_saved_skin(image: &str, tag: &str, offered: usize) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let folder = scratch.join("data/oag/skins/wipeout-pulse/Feisar");
    std::fs::create_dir_all(&folder).expect("the skin folder");
    save(&folder.join("Loud.png"), [220, 20, 20]);
    let before = scratch.join("before.png");
    let script = format!(
        "boot; select racebox; press cross; until page=race; select launch_race; press cross; \
         until screen=picker within 600; press cross; until screen.id=ship-select; \
         select Feisar; until screen.preview=Feisar within 3600; \
         press left; ticks 90; \
         until screen.preview=Feisar within 100000; ticks 30; screenshot {before}; \
         until screen.repaints>=1 within 100000; ticks 30; screenshot {after}; \
         until screen.liveries>={both} within 100000; press right; ticks 90; \
         until screen.preview=Feisar within 100000; ticks 30; screenshot {second}",
        before = before.display(),
        after = scratch.join("after.png").display(),
        second = scratch.join("second.png").display(),
        both = offered + 2,
    );
    let painter = std::thread::spawn(move || {
        let waited = std::time::Instant::now();
        let mut saved = false;
        while waited.elapsed() < std::time::Duration::from_secs(240) {
            if !saved && before.is_file() {
                save(&folder.join("Loud.png"), [20, 40, 220]);
                saved = true;
            }
            if saved && before.with_file_name("after.png").is_file() {
                save(&folder.join("Second.png"), [20, 200, 40]);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    });

    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        &script,
        None,
        LOG,
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    painter.join().expect("the painter");
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let (red_before, blue_before) = paint_of(&run.profile, "before.png");
    let (red_after, blue_after) = paint_of(&run.profile, "after.png");
    assert!(
        red_before > 2000 && blue_after > 2000 && red_after < red_before / 4,
        "red {red_before} to {red_after}, blue {blue_before} to {blue_after}"
    );
    let (red, blue) = paint_of(&run.profile, "second.png");
    assert!(
        blue < blue_after / 4 && red < red_before / 4,
        "the new row's craft is still wearing the other skin: red {red}, blue {blue}"
    );
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_saved_while_shown_repaints_the_craft_on_psp() {
    drive_a_saved_skin("data/images/pulse-psp-eu.chd", "skin-live-psp", 5);
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_saved_while_shown_repaints_the_craft_on_ps2() {
    drive_a_saved_skin("data/images/pulse-ps2-eu.chd", "skin-live-ps2", 4);
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_picked_in_ship_select_flies_on_psp() {
    drive_a_picked_skin("data/images/pulse-psp-eu.chd", "player-skin-psp");
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_picked_in_ship_select_flies_on_ps2() {
    drive_a_picked_skin("data/images/pulse-ps2-eu.chd", "player-skin-ps2");
}

/// Pure's Ship Select draws a player's look on the team's hull, redraws it when the picture is
/// saved, and Left takes it off again.
fn drive_a_pure_skin(image: &str, tag: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let folder = scratch.join("data/oag/skins/wipeout-pure/feisar");
    std::fs::create_dir_all(&folder).expect("the skin folder");
    save(&folder.join("Loud.png"), [255, 20, 200]);
    let shot = scratch.join("painted.png");
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select within 600; press cross; \
         until screen.id=ship-select within 600; until screen.preview=Feisar within 100000; \
         ticks 120; screenshot {disc}; press right; ticks 30; \
         until screen.preview=Feisar within 100000; ticks 120; screenshot {painted}; \
         until screen.repaints>=1 within 100000; ticks 30; \
         until screen.preview=Feisar within 100000; ticks 120; screenshot {saved}; \
         press left; ticks 30; until screen.preview=Feisar within 100000; ticks 120; \
         screenshot {back}",
        disc = scratch.join("disc.png").display(),
        painted = shot.display(),
        saved = scratch.join("saved.png").display(),
        back = scratch.join("back.png").display(),
    );
    let painter = std::thread::spawn(move || {
        let waited = std::time::Instant::now();
        while waited.elapsed() < std::time::Duration::from_secs(240) {
            if shot.is_file() {
                save(&folder.join("Loud.png"), [20, 40, 220]);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    });
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        &script,
        None,
        LOG,
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    painter.join().expect("the painter");
    assert!(run.output.status.success(), "{}", run.why_not_success());
    // The craft may be caught mid-crossfade, so the blue counted is a blended one.
    let blue = |name: &str| {
        pixels_of(&run.profile, name, |p| {
            p[2] > 190 && p[0] < 180 && p[1] < 180
        })
    };
    let (painted_blue, saved_blue) = (blue("painted.png"), blue("saved.png"));
    assert!(
        saved_blue > painted_blue + 3000,
        "blue pixels before and after the save: {painted_blue}, {saved_blue}"
    );
    let magenta = |name: &str| {
        pixels_of(&run.profile, name, |p| {
            p[0] > 180 && p[2] > 120 && p[1] < 80
        })
    };
    let (disc, painted, back) = (
        magenta("disc.png"),
        magenta("painted.png"),
        magenta("back.png"),
    );
    assert!(
        painted > disc + 3000 && back < disc + 500,
        "magenta pixels: disc {disc}, the player's look {painted}, back again {back}"
    );
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_is_drawn_in_pures_ship_select_on_the_eu_disc() {
    drive_a_pure_skin("data/images/pure-psp-eu.chd", "skin-pure-eu");
}

#[test]
#[ignore = "needs a disc image"]
fn a_skin_is_drawn_in_pures_ship_select_on_the_usa_disc() {
    drive_a_pure_skin("data/images/pure-psp-usa.chd", "skin-pure-usa");
}

/// The pixels in `area`, as fractions of the picture (left, top, right, bottom), that are not the
/// page's white.
fn inked(profile: &std::path::Path, name: &str, area: [f32; 4]) -> usize {
    let bytes = std::fs::read(profile.join(name)).expect("the screenshot");
    let image = oag_texture::replacer::decode_png(&bytes).expect("a PNG");
    let at = |share: f32, of: u32| (share * of as f32) as u32;
    let [left, top, right, bottom] = area;
    (at(top, image.height)..at(bottom, image.height))
        .flat_map(|y| (at(left, image.width)..at(right, image.width)).map(move |x| (x, y)))
        .filter(|(x, y)| image.rgba[((y * image.width + x) * 4) as usize] < 235)
        .count()
}

/// The pixels of `area` of the drive's `name` screenshot.
fn region(profile: &std::path::Path, name: &str, area: [f32; 4]) -> Vec<u8> {
    let bytes = std::fs::read(profile.join(name)).expect("the screenshot");
    let image = oag_texture::replacer::decode_png(&bytes).expect("a PNG");
    let at = |share: f32, of: u32| (share * of as f32) as u32;
    let [left, top, right, bottom] = area;
    (at(top, image.height)..at(bottom, image.height))
        .flat_map(|y| {
            let row = (y * image.width) as usize * 4;
            let (from, to) = (at(left, image.width), at(right, image.width));
            image.rgba[row + from as usize * 4..row + to as usize * 4].to_vec()
        })
        .collect()
}

/// Pure's Ship Select while a player's look is being painted: a look step and a settled team have
/// their stat bars and a picture, another team never shows the last one's, and quick presses end
/// on the team they stop on.
fn drive_without_a_blank(image: &str, tag: &str) {
    const BARS: [f32; 4] = [0.52, 0.66, 0.96, 0.76];
    const PICTURE: [f32; 4] = [0.52, 0.22, 0.98, 0.52];
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let folder = scratch.join("data/oag/skins/wipeout-pure/feisar");
    std::fs::create_dir_all(&folder).expect("the skin folder");
    save(&folder.join("Loud.png"), [255, 20, 200]);
    let shot = |name: &str| scratch.join(name).display().to_string();
    let quick_looks = "press right; ticks 2; press left; ticks 2; press right; ticks 30";
    let quick_teams = "press down; ticks 2; press up; ticks 2; press down; ticks 2; press up; \
                       wait 500";
    // `ticks` run unpaced, so no read lands inside 30 of them.
    let three_on = "press down; ticks 2; press down; ticks 2; press down; wait 500; \
                    until screen.preview=AG_Systems within 100000; ticks 120";
    // A screenshot without a wait for `screen.preview` is taken while the paint is under way.
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select within 600; press cross; \
         until screen.id=ship-select within 600; until screen.preview=Feisar within 100000; \
         ticks 120; screenshot {disc}; press right; ticks 30; expect screen.preview=none; \
         screenshot {look}; until screen.preview=Feisar within 100000; press down; ticks 30; \
         screenshot {next}; until screen.preview=Auricom within 100000; press up; wait 500; \
         screenshot {team}; \
         until screen.preview=Feisar within 100000; {quick_looks}; screenshot {looks}; \
         {quick_teams}; screenshot {teams}; until screen.preview=Feisar within 100000; \
         {three_on}; screenshot {quick}; press up; wait 500; press down; wait 500; \
         until screen.preview=AG_Systems within 100000; ticks 120; screenshot {direct}",
        disc = shot("disc.png"),
        look = shot("look.png"),
        team = shot("team.png"),
        looks = shot("looks.png"),
        teams = shot("teams.png"),
        next = shot("next.png"),
        quick = shot("quick.png"),
        direct = shot("direct.png"),
    );
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        &script,
        None,
        LOG,
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let bars = inked(&run.profile, "disc.png", BARS);
    let picture = inked(&run.profile, "disc.png", PICTURE);
    for name in ["look.png", "team.png", "looks.png", "teams.png"] {
        let (now_bars, now_picture) = (
            inked(&run.profile, name, BARS),
            inked(&run.profile, name, PICTURE),
        );
        assert!(
            now_bars > bars * 3 / 4 && now_picture > picture / 2,
            "{name}: stat bars {now_bars} of {bars}, picture {now_picture} of {picture}"
        );
    }
    // Feisar's painted hull is the magenta on screen when the cursor moves on.
    let pink = |name: &str| {
        pixels_of(&run.profile, name, |p| {
            p[0] > 180 && p[2] > 120 && p[1] < 80
        })
    };
    // The page's own pink text is in both; the disc's look has no more than that.
    let (page, next) = (pink("disc.png"), pink("next.png"));
    assert!(
        next < page + 5000,
        "the next team is named over Feisar's picture: {next} pink pixels, {page} on the page"
    );
    // The four stat rows alone: the rules under them change colour as they stand.
    let bars_of = |name: &str| region(&run.profile, name, [0.52, 0.62, 0.96, 0.75]);
    assert!(
        bars_of("quick.png") == bars_of("direct.png"),
        "three quick steps did not end on the team's own stat bars"
    );
}

#[test]
#[ignore = "needs a disc image"]
fn pures_ship_select_never_blanks_while_it_paints_on_the_eu_disc() {
    drive_without_a_blank("data/images/pure-psp-eu.chd", "skin-blank-eu");
}

#[test]
#[ignore = "needs a disc image"]
fn pures_ship_select_never_blanks_while_it_paints_on_the_usa_disc() {
    drive_without_a_blank("data/images/pure-psp-usa.chd", "skin-blank-usa");
}

/// Ship Select opening on a saved look has the disc's drawing and the stat bars while the look
/// is painted.
fn drive_an_opening_on_a_saved_look(image: &str, tag: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    let folder = scratch.join("data/oag/skins/wipeout-pure/feisar");
    std::fs::create_dir_all(&folder).expect("the skin folder");
    save(&folder.join("Loud.png"), [255, 20, 200]);
    std::fs::create_dir_all(scratch.join("config/oag")).expect("the settings folder");
    std::fs::write(
        scratch.join("config/oag/settings.toml"),
        "[race]\nteam = \"Feisar\"\nskin = \"user:Loud\"\n",
    )
    .expect("the saved pick");
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select within 600; press cross; \
         until screen.id=ship-select within 600; ticks 60; expect screen.preview=none; \
         screenshot {open}; until screen.preview=Feisar within 100000; ticks 120; \
         screenshot {painted}",
        open = scratch.join("open.png").display(),
        painted = scratch.join("painted.png").display(),
    );
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        &script,
        None,
        LOG,
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let bars = |name: &str| inked(&run.profile, name, [0.52, 0.66, 0.96, 0.76]);
    let picture = |name: &str| inked(&run.profile, name, [0.52, 0.22, 0.98, 0.52]);
    let magenta = |name: &str| {
        pixels_of(&run.profile, name, |p| {
            p[0] > 180 && p[2] > 120 && p[1] < 80
        })
    };
    assert!(
        bars("open.png") > bars("painted.png") * 3 / 4 && picture("open.png") > 3000,
        "open: stat bars {} of {}, picture {}",
        bars("open.png"),
        bars("painted.png"),
        picture("open.png")
    );
    assert!(
        magenta("painted.png") > magenta("open.png") + 3000,
        "the saved look never arrived: {} then {}",
        magenta("open.png"),
        magenta("painted.png")
    );
}

#[test]
#[ignore = "needs a disc image"]
fn pures_ship_select_opens_on_a_saved_look_without_a_blank_on_the_eu_disc() {
    drive_an_opening_on_a_saved_look("data/images/pure-psp-eu.chd", "skin-open-eu");
}

#[test]
#[ignore = "needs a disc image"]
fn pures_ship_select_opens_on_a_saved_look_without_a_blank_on_the_usa_disc() {
    drive_an_opening_on_a_saved_look("data/images/pure-psp-usa.chd", "skin-open-usa");
}

/// Ship Select on FEISAR with a saved pick and the Pure texture pack on or off: how many of the
/// craft's drawings the loader took from the pack, and the pixels of the skin's magenta.
fn feisar_with_a_pack(
    image: &std::path::Path,
    tag: &str,
    pack: bool,
    skin: bool,
) -> (usize, usize) {
    let scratch = oag_testdata::scratch::dir(&format!("drive-{tag}-{pack}-{skin}"));
    let folder = scratch.join("data/oag/skins/wipeout-pure/feisar");
    std::fs::create_dir_all(&folder).expect("the skin folder");
    save(&folder.join("Loud.png"), [255, 20, 200]);
    let mut settings = String::from("[race]\nteam = \"Feisar\"\n");
    if skin {
        settings.push_str("skin = \"user:Loud\"\n");
    }
    if pack {
        settings.push_str("[mods]\nenabled = [\"ppsspp.wipeout-pure-hd-texture-pack\"]\n");
    }
    std::fs::create_dir_all(scratch.join("config/oag")).expect("the settings folder");
    std::fs::write(scratch.join("config/oag/settings.toml"), settings).expect("the settings");
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select within 600; press cross; \
         until screen.id=ship-select within 600; until screen.preview=Feisar within 100000; \
         ticks 60; screenshot {shot}",
        shot = scratch.join("shot.png").display(),
    );
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        image,
        &script,
        None,
        LOG,
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let log = String::from_utf8_lossy(&run.output.stderr);
    let drawings = log
        .lines()
        .filter(|line| line.contains(r"slideshow image Data\Ships\Feisar\"))
        .filter(|line| line.contains("from the texture pack"))
        .count();
    let magenta = pixels_of(&run.profile, "shot.png", |p| {
        p[0] > 180 && p[2] > 120 && p[1] < 80
    });
    (drawings, magenta)
}

#[test]
#[ignore = "needs a disc image and the Pure texture pack"]
fn a_texture_packs_ship_drawings_show_and_a_players_skin_still_wins() {
    let pack = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/texture-packs/WipEout-Pure-HD-Texture-Pack/textures.ini");
    let (Some(image), true) = (
        oag_testdata::image("data/images/pure-psp-eu.chd"),
        pack.is_file(),
    ) else {
        return;
    };
    let (disc, plain) = feisar_with_a_pack(&image, "skin-pack", false, false);
    let (packed, _) = feisar_with_a_pack(&image, "skin-pack", true, false);
    let (_, skinned) = feisar_with_a_pack(&image, "skin-pack", false, true);
    let (_, both) = feisar_with_a_pack(&image, "skin-pack", true, true);
    assert_ne!(
        disc, packed,
        "the pack's drawings never reached the stills' sheet"
    );
    assert!(
        plain < 5000 && skinned > 20000 && both > skinned / 2,
        "magenta: plain {plain}, skin {skinned}, skin with the pack {both}"
    );
}

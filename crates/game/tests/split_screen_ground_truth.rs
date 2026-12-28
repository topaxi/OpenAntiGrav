//! Split screen on a real circuit: `--players N` draws `N` different cameras into
//! `N` rectangles of one frame.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project
//! does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game split_screen_ground_truth:: --run-ignored all
//! ```
//!
//! # What only a drawn frame can say here
//!
//! Every failure this guards against still draws *something* in every rectangle:
//!
//! - one encoder for all the views, so each rectangle draws with the last view's
//!   matrices: four copies of one picture;
//! - every view clearing the whole target, so only the last rectangle has
//!   anything in it;
//! - a view that follows the player's camera instead of its own craft;
//! - a post chain that runs once per view (HD's, Omega's, which 2048 shares with HD):
//!   its encode pass clears the target and samples the linear scene from the
//!   top-left, so the top view went black and a later one showed the first view's
//!   picture.
//!
//! So the check is on pixels: each rectangle holds a picture, no two rectangles
//! hold the same one, the gap between them is the clear colour, and `--players 1`
//! is the same frame as no flag at all.

use std::path::Path;

const SIZE: (usize, usize) = (960, 544);

/// The RGBA pixels of a screenshot.
fn rgba_of(png: &[u8]) -> Vec<[u8; 4]> {
    let image = oag_texture::replacer::decode_png(png).expect("the screenshot is a PNG");
    assert_eq!(
        (image.width as usize, image.height as usize),
        (SIZE.0, SIZE.1),
        "the frame's size"
    );
    image.rgba.as_chunks::<4>().0.to_vec()
}

fn frame(
    image: &Path,
    scratch: &Path,
    name: &str,
    players: Option<u8>,
    msaa: &str,
) -> Vec<[u8; 4]> {
    frame_with(
        image,
        scratch,
        name,
        players,
        msaa,
        &["--render-scale", "100"],
    )
}

/// [`frame`] with `extra` in place of a full-size render: the render scale and what resolves
/// the frame, or a pinned seed.
fn frame_with(
    image: &Path,
    scratch: &Path,
    name: &str,
    players: Option<u8>,
    msaa: &str,
    extra: &[&str],
) -> Vec<[u8; 4]> {
    let out = scratch.join(format!("{name}.png"));
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--mode",
            "single_race",
            "--autopilot",
        ])
        .args(["--size", &format!("{}x{}", SIZE.0, SIZE.1)])
        .args(extra)
        .args(["--msaa", msaa])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--ticks", "600"])
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"));
    if let Some(players) = players {
        command.args(["--players", &players.to_string()]);
    }
    assert!(command.status().expect("running oag-game").success());
    rgba_of(&std::fs::read(&out).expect("the frame"))
}

type Rect = (usize, usize, usize, usize);

fn pixels(frame: &[[u8; 4]], (x, y, w, h): Rect) -> Vec<[u8; 4]> {
    (y..y + h)
        .flat_map(|row| {
            frame[row * SIZE.0 + x..row * SIZE.0 + x + w]
                .iter()
                .copied()
        })
        .collect()
}

/// The fraction of `a`'s pixels that differ from `b`'s by more than noise.
fn differing(a: &[[u8; 4]], b: &[[u8; 4]]) -> f32 {
    let far = |p: &[u8; 4], q: &[u8; 4]| (0..3).any(|i| p[i].abs_diff(q[i]) > 12);
    a.iter().zip(b).filter(|(p, q)| far(p, q)).count() as f32 / a.len() as f32
}

/// The fraction of pixels that are not the clear colour.
fn drawn(rect: &[[u8; 4]]) -> f32 {
    rect.iter()
        .filter(|p| p[..3].iter().any(|&c| c > 8))
        .count() as f32
        / rect.len() as f32
}

/// Every view holds a picture, and no two hold the same one.
fn distinct_views(name: &str, frame: &[[u8; 4]], rects: &[Rect]) {
    let views: Vec<_> = rects.iter().map(|&rect| pixels(frame, rect)).collect();
    for (i, view) in views.iter().enumerate() {
        let filled = drawn(view);
        assert!(
            filled > 0.5,
            "{name}: view {i} is {filled:.2} drawn, a later view cleared it"
        );
    }
    for i in 0..views.len() {
        for j in i + 1..views.len() {
            let apart = differing(&views[i], &views[j]);
            assert!(
                apart > 0.15,
                "{name}: views {i} and {j} differ in {apart:.2} of their pixels, one camera drawn twice"
            );
        }
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn players_draws_distinct_cameras_into_distinct_rectangles() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("split-screen");

    let none = frame(&image, &scratch, "none", None, "off");
    let one = frame(&image, &scratch, "one", Some(1), "off");
    assert!(
        none == one,
        "--players 1 is the frame with no flag, to the byte"
    );

    let two = frame(&image, &scratch, "two", Some(2), "off");
    let four = frame(&image, &scratch, "four", Some(4), "off");
    std::fs::remove_dir_all(&scratch).ok();

    let (w, h) = SIZE;
    // `oag_render::viewport::layout`'s own cut, with its two-pixel gap.
    let half = (h - 2) / 2;
    let two_up: [Rect; 2] = [(0, 0, w, half), (0, h - half, w, half)];
    let col = (w - 2) / 2;
    let quads: [Rect; 4] = [
        (0, 0, col, half),
        (w - col, 0, col, half),
        (0, h - half, col, half),
        (w - col, h - half, col, half),
    ];

    distinct_views("two", &two, &two_up);
    distinct_views("four", &four, &quads);

    // The gap between two views is what the target was cleared to, and the split
    // really is two views and not the whole frame drawn as one.
    let gap = pixels(&two, (0, half, w, 2));
    assert!(
        drawn(&gap) < 0.01,
        "the gap between two views is clear colour"
    );
    let single = &none;
    assert!(
        differing(&pixels(single, (0, 0, w, half)), &pixels(&two, two_up[0])) > 0.05,
        "the two-up top view is a different picture from the full-screen one's top half"
    );
}

/// The stored player name reaches the tag over seat 1's craft. Two captures of the same two-view
/// race, one with `[player] name` in the settings: the bottom view (seat 2's) tags seat 1's craft,
/// and that tag is the only thing that moves; the top view tags seat 2, who has no stored name,
/// and is the same frame to the byte. With the name dropped on the way to the race the two
/// bottom regions would be equal.
///
/// The witness needs seat 1's craft framed ahead of seat 2's camera at the capture tick, which is
/// how the field drives, so the seed is pinned to one where it is: at tick 600 of seed 46 the tag
/// sits whole inside the bottom region. A steering change can move the field off it; the test then
/// fails on the bottom assertion, and the fix is a seed where seat 1 is ahead again.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn the_stored_name_is_the_tag_over_the_first_seats_craft() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("split-name");
    let seeded = ["--render-scale", "100", "--seed", "46"];
    let plain = frame_with(&image, &scratch, "plain", Some(2), "off", &seeded);
    let settings = scratch.join("config").join("oag");
    std::fs::create_dir_all(&settings).expect("creating the settings directory");
    std::fs::write(settings.join("settings.toml"), "[player]\nname = \"Ada\"\n")
        .expect("writing the settings");
    let named = frame_with(&image, &scratch, "named", Some(2), "off", &seeded);
    std::fs::remove_dir_all(&scratch).ok();

    let (top_tag, bottom_tag): (Rect, Rect) = ((420, 105, 140, 40), (420, 455, 140, 40));
    assert_eq!(
        pixels(&plain, top_tag),
        pixels(&named, top_tag),
        "seat 2 has no stored name: its tag keeps `Player 2`"
    );
    let moved = differing(&pixels(&plain, bottom_tag), &pixels(&named, bottom_tag));
    assert!(
        moved > 0.01,
        "seat 1's tag is the same picture with a name stored ({moved:.4} of the region moved)"
    );
}

/// The window's default is multisampled, and a multisample resolve rewrites the
/// whole target: the later views have to load the multisampled colour, not only
/// the resolved one.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn four_views_survive_a_multisample_resolve() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("split-msaa");
    let four = frame(&image, &scratch, "four", Some(4), "4x");
    std::fs::remove_dir_all(&scratch).ok();
    let (w, h) = SIZE;
    let (half, col) = ((h - 2) / 2, (w - 2) / 2);
    let quads: [Rect; 4] = [
        (0, 0, col, half),
        (w - col, 0, col, half),
        (0, h - half, col, half),
        (w - col, h - half, col, half),
    ];
    distinct_views("four, msaa", &four, &quads);
}

/// Only the last view of a multisampled split resolves, over the whole target, so what a
/// view draws after its own pass (the borrowed boost zoom here) has to wait for it. Both
/// craft are boosting at this seed and tick.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn every_view_of_a_multisampled_split_keeps_its_boost_zoom() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("split-zoom");

    let take = |name, msaa| {
        let extra = ["--render-scale", "100", "--seed", "2"];
        frame_with(&image, &scratch, name, Some(2), msaa, &extra)
    };

    let plain = take("plain", "4x");
    let settings = scratch.join("config/oag");
    std::fs::create_dir_all(&settings).expect("the settings directory");
    std::fs::write(
        settings.join("settings.toml"),
        "[graphics]\nboost_zoom = true\n",
    )
    .expect("the settings file");
    let zoomed = take("zoomed", "4x");
    let aliased = take("aliased", "off");

    let (w, h) = SIZE;
    let half = (h - 2) / 2;
    for (view, rect) in [(0, 0, w, half), (0, h - half, w, half)]
        .into_iter()
        .enumerate()
    {
        let ringed = pixels(&zoomed, rect);
        let without = differing(&pixels(&plain, rect), &ringed);
        assert!(
            without > 0.2,
            "view {view} has no zoom: {without:.2} of it changed with the setting"
        );
        let against_aliased = differing(&pixels(&aliased, rect), &ringed);
        assert!(
            against_aliased < 0.1,
            "view {view}'s zoom is not the one MSAA off draws: {against_aliased:.2} of it differs"
        );
    }
}

/// FSR 3.1 over a split resolves each view from its own rectangle of the scene: two views at
/// half scale, presented, each a picture of its own and the gap between them cleared. A chain
/// that read its view from the target's corner instead (no input offset) would draw the top
/// view twice. The rectangles are the scene's (480 x 272, the layout's 2 pixel gap) mapped onto
/// the presented frame, the gap with them.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn fsr3_resolves_each_view_from_its_own_rectangle() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("split-fsr3");
    let two = frame_with(
        &image,
        &scratch,
        "two",
        Some(2),
        "off",
        &[
            "--render-scale",
            "50",
            "--reconstruction",
            "fsr3",
            "--presented",
        ],
    );
    std::fs::remove_dir_all(&scratch).ok();
    let w = SIZE.0;
    distinct_views("fsr3 two", &two, &[(0, 0, w, 270), (0, 274, w, 270)]);
    assert!(
        drawn(&pixels(&two, (0, 271, w, 2))) < 0.01,
        "the gap between two views is clear colour"
    );
}

/// Two views, top and bottom, each holding a picture of its own.
fn two_up_draws_two_pictures(source: &Path, tag: &str) {
    let scratch = oag_testdata::scratch::dir(&format!("split-{tag}"));
    let two = frame(source, &scratch, "two", Some(2), "off");
    std::fs::remove_dir_all(&scratch).ok();
    let (w, h) = SIZE;
    let half = (h - 2) / 2;
    distinct_views(tag, &two, &[(0, 0, w, half), (0, h - half, w, half)]);
}

/// HD runs its bloom chain over a linear float scene and encodes into the frame:
/// per view, that wiped every earlier view.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_two_views_each_keep_their_picture() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    two_up_draws_two_pictures(&image, "hd two");
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_four_views_each_keep_their_picture() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("split-hd-four");
    let four = frame(&image, &scratch, "four", Some(4), "off");
    std::fs::remove_dir_all(&scratch).ok();
    let (w, h) = SIZE;
    let (half, col) = ((h - 2) / 2, (w - 2) / 2);
    let quads: [Rect; 4] = [
        (0, 0, col, half),
        (w - col, 0, col, half),
        (0, h - half, col, half),
        (w - col, h - half, col, half),
    ];
    distinct_views("hd four", &four, &quads);
}

/// Omega's tone map is the other chain that encodes into the frame per call.
#[test]
#[ignore = "needs data/extracted/ps4 and a GPU adapter"]
fn omega_two_views_each_keep_their_picture() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    two_up_draws_two_pictures(&source, "omega two");
}

/// 2048 runs its own `wo_*` chain, which also resolves into the frame once per view
/// (`oag_post::wo_composite::Chain::run_view`).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU adapter"]
fn vita_2048_two_views_each_keep_their_picture() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    two_up_draws_two_pictures(&source, "2048 two");
}

/// The two eyes of a two-player split in 3D: `<name>-left.png` and `<name>-right.png`.
fn eye_frames(
    source: &Path,
    scratch: &Path,
    name: &str,
    (layout, power): (&str, &str),
) -> [Vec<[u8; 4]>; 2] {
    let out = scratch.join(format!("{name}.png"));
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(source)
        .args(["--race", "--no-audio", "--no-soundtrack", "--no-effects"])
        .args(["--mode", "single_race", "--autopilot", "--players", "2"])
        .args(["--size", &format!("{}x{}", SIZE.0, SIZE.1)])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--ticks", "600"])
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_STEREO", layout)
        .env("OAG_STEREO_POWER", power)
        .status()
        .expect("running oag-game");
    assert!(status.success());
    ["left", "right"].map(|eye| {
        rgba_of(&std::fs::read(scratch.join(format!("{name}-{eye}.png"))).expect("an eye"))
    })
}

/// In 3D both seats of a split get two eyes that differ, and with no depth each eye is the 2D
/// split's own picture to the byte. Frame packed keeps each eye at the frame's shape, so the
/// comparison is not blurred by a squeeze.
fn a_split_in_3d(source: &Path, tag: &str) {
    let scratch = oag_testdata::scratch::dir(&format!("split-3d-{tag}"));
    let (w, h) = SIZE;
    let half = (h - 2) / 2;
    let rects: [Rect; 2] = [(0, 0, w, half), (0, h - half, w, half)];
    let [left, right] = eye_frames(source, &scratch, "deep", ("side-by-side", "100"));
    for (seat, &rect) in rects.iter().enumerate() {
        let apart = differing(&pixels(&left, rect), &pixels(&right, rect));
        assert!(
            apart > 0.01,
            "{tag}: seat {seat}'s eyes differ in {apart:.4} of their pixels"
        );
    }
    // 3D sorts the scenery by depth whatever the profile says, so the 2D split is drawn the
    // same way.
    let flat = frame_with(
        source,
        &scratch,
        "flat",
        Some(2),
        "off",
        &["--render-scale", "100", "--scenery-sort", "depth"],
    );
    let [left, right] = eye_frames(source, &scratch, "none", ("frame-packed", "0"));
    for (eye, picture) in [("left", left), ("right", right)] {
        let apart = picture.iter().zip(&flat).filter(|(a, b)| a != b).count();
        assert_eq!(
            apart, 0,
            "{tag}: the {eye} eye is not the 2D split at no depth"
        );
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn pulse_two_views_each_have_two_eyes_in_3d() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    a_split_in_3d(&image, "pulse");
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn pure_two_views_each_have_two_eyes_in_3d() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    a_split_in_3d(&image, "pure");
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn hd_two_views_each_have_two_eyes_in_3d() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    a_split_in_3d(&image, "hd");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU adapter"]
fn vita_2048_two_views_each_have_two_eyes_in_3d() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    a_split_in_3d(&source, "2048");
}

#[test]
#[ignore = "needs data/extracted/ps4 and a GPU adapter"]
fn omega_two_views_each_have_two_eyes_in_3d() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    a_split_in_3d(&source, "omega");
}

/// **A seated person's pick reaches their own craft**, loaded off the real disc.
///
/// Slot 1 of a two-seat race flies the team the second person picked, in the
/// paint they picked, with that team's own handling; slot 0 is exactly what it is
/// with no second seat, and no team is flown twice by the opponents. Dropping
/// `Options::seat_picks` from the load fails the first assertion; dropping the
/// per-slot paint fails the texel one.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_seated_persons_pick_reaches_their_craft() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let options = |picks: Vec<oag_raceplay::SeatPick>| oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some("Assegai".to_string()),
        seat_picks: picks,
        no_effects: true,
        ..oag_raceplay::Options::default()
    };
    let pick = |skin: Option<&str>| oag_raceplay::SeatPick {
        team: "Qirex".to_string(),
        hull_variant: None,
        skin: skin.map(str::to_string),
        livery: None,
    };
    let alone = oag_raceplay::load(&options(Vec::new())).expect("the race of one");
    let plain = oag_raceplay::load(&options(vec![pick(None)])).expect("the two-seat race");
    let painted =
        oag_raceplay::load(&options(vec![pick(Some("Alternative"))])).expect("the painted one");

    // The pick lands in slot 1 and nowhere else, and the opponents keep every
    // other team once.
    assert_eq!(painted.setup.slot_teams[0], alone.setup.slot_teams[0]);
    assert_eq!(painted.setup.slot_teams[1], "Qirex");
    assert_eq!(
        painted
            .setup
            .slot_teams
            .iter()
            .filter(|t| *t == "Qirex")
            .count(),
        1,
        "{:?}",
        painted.setup.slot_teams
    );
    let mut distinct = painted.setup.slot_teams.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), painted.setup.slot_teams.len());
    assert_eq!(painted.liveries[1].team, "Qirex");

    // Its own team's physics, not the player's.
    let own = painted.setup.opponent_handling[1].expect("slot 1 has its own tuning");
    assert_ne!(own, painted.setup.handling, "Qirex flies Qirex's tuning");

    // Its paint: the texels move, and slot 0's do not.
    let texels = |loaded: &oag_raceplay::Loaded, slot: usize| -> Vec<Vec<u8>> {
        loaded.liveries[slot]
            .hull
            .textures
            .iter()
            .flatten()
            .map(|texture| texture.rgba().map(<[u8]>::to_vec).unwrap_or_default())
            .collect()
    };
    assert_ne!(
        texels(&plain, 1),
        texels(&painted, 1),
        "the second person's skin repaints their hull"
    );
    assert_eq!(texels(&plain, 0), texels(&painted, 0));
    assert_eq!(texels(&alone, 0), texels(&painted, 0));
}

/// The intro flyby is the player's own camera, and the extra views have none: it
/// plays full screen, and the split starts on the tick it ends.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_flyby_plays_full_screen_and_the_split_starts_after_it() {
    use oag_gameplay::PlayerInputs;
    use oag_raceplay as race;

    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        views: 2,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    oag_game::split_screen::apply(&mut race, 2, oag_render::viewport::Cut::Horizontal);
    assert_eq!(race.view_state().viewport_count(), 2, "a two-person split");
    assert_eq!(
        race.views_drawn(),
        2,
        "a flyby that has not begun leaves the split alone"
    );
    assert!(race.begin_intro(), "a Pulse single race opens on its flyby");
    assert!(race.view_state().in_intro());

    let mut flyby_ticks = 0;
    while race.view_state().in_intro() {
        assert_eq!(race.views_drawn(), 1, "the flyby is one full-screen view");
        race.tick_intro(&PlayerInputs::none());
        flyby_ticks += 1;
        assert!(flyby_ticks < 60 * 60, "the flyby ends by itself");
    }
    assert!(flyby_ticks > 0);
    assert_eq!(
        race.views_drawn(),
        2,
        "the split starts when the flyby ends"
    );
}

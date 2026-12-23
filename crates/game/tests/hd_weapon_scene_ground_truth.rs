//! Wipeout HD's weapon drawables are shaded from the circuit's fog, light and
//! eye, on a real disc: the Mine's halo, the Rocket's body, the Bomb's body,
//! the Cannon's muzzle flash and the Plasma explosion's shells.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game hd_weapon_scene_ground_truth:: --run-ignored all
//! ```
//!
//! # What only a frame can say here
//!
//! A drawable nothing writes a scene block holds `Scene::off`: fog off, a
//! stand-in light and a camera at the world's origin. Every HD weapon program
//! reads those the way a hull's does, so the model, the program and the
//! placement can all be right and the picture still wrong
//! (`weapon_models::write_fog`). Each test below pins the player's own
//! weapon at a tick the run reaches with **no rival on the grid**, so nothing
//! here follows the AI, and counts the pixels that tell the written drawable
//! from the unwritten one. The thresholds sit between the two measured values,
//! which are in each test's comment (written, then the write dropped).

const SIZE: (usize, usize) = (960, 544);

/// Every pixel of a screenshot, as `[r, g, b]`.
fn rgb_of(png: &[u8]) -> Vec<[u8; 3]> {
    let image = oag_texture::replacer::decode_png(png).expect("the screenshot is a PNG");
    assert_eq!(
        (image.width as usize, image.height as usize),
        (SIZE.0, SIZE.1),
        "the frame's size"
    );
    image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

/// Talon's Junction, the player alone, a `weapon` fired at tick 300 and the
/// frame at `ticks`, from the chase camera or from `pose`.
fn frame_of(weapon: &str, ticks: u32, pose: Option<&str>) -> Option<Vec<[u8; 3]>> {
    let image = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    let scratch = oag_testdata::scratch::dir(&format!("hd-weapon-scene-{weapon}-{ticks}"));
    let out = scratch.join("frame.png");
    let script = scratch.join("fire.inputs");
    std::fs::write(&script, "300 cross\n2 cross square\n2000 cross\n").expect("the input script");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--size",
            "960x544",
        ])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--shadows", "off"])
        .args(["--ticks", &ticks.to_string()])
        .args(["--give", weapon, "--input-script"])
        .arg(&script)
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"));
    if let Some(pose) = pose {
        command.arg(format!("--camera-pose={pose}"));
    }
    assert!(command.status().expect("running oag-game").success());
    let frame = rgb_of(&std::fs::read(&out).expect("the frame"));
    std::fs::remove_dir_all(&scratch).ok();
    Some(frame)
}

/// Pixels of `frame` inside `[x0, x1) x [y0, y1)` for which `keep` holds.
fn count(
    frame: &[[u8; 3]],
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    keep: impl Fn([u8; 3]) -> bool,
) -> usize {
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| frame[y * SIZE.0 + x]))
        .filter(|&p| keep(p))
        .count()
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_laid_mine_shows_its_green_halo_spikes() {
    // The first two mines of the volley lie left of the middle at tick 312, the camera 7 units from
    // the craft that laid them. Green pixels: 6,189 written.
    let Some(frame) = frame_of("mine", 312, Some("12.5,-46.5,-190.0,0,-0.51,-0.85,0,1,0")) else {
        return;
    };
    let green = count(&frame, (0, 0, SIZE.0, SIZE.1), |[r, g, b]| {
        // Windows scaled by 0.73 (the encoded value of one half, 2026-10-09): HD's
        // lit programs end on a /2 output scale.
        g > 146 && r < 88 && b < 95
    });
    println!("green pixels: {green}");
    assert!(
        green > 2000,
        "the halo's spikes are faint: the eye is the world's origin again"
    );
}

/// A laid Mine wears `HD_Mine_halo`: at tick 346 the volley's first is 0.77 s old, so its shell is
/// at `0.7 + 3 fmod(1.5 age, 1)` = 1.15 and its ramp at the white end
/// (`docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`). Near-white pixels in the 130 x 150 box
/// round that mine: 6,816 with the shell, 594 without the title naming its model.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_laid_mine_wears_its_pulsing_shell() {
    let Some(frame) = frame_of("mine", 346, Some("7.7,-41,-184,0,-0.51,-0.85,0,1,0")) else {
        return;
    };
    let white = count(&frame, (375, 290, 505, 440), |[r, g, b]| {
        r > 190 && g > 235 && b > 190
    });
    println!("near-white pixels round the first mine: {white}");
    assert!(white > 2000, "the mine wears no shell: {white}");
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_rockets_body_is_lit_not_flat_black() {
    // The first rocket is at (24.6, -50.98, -196.54) at tick 304. Pixels with
    // every channel under 40 in the rocket's box: 57 written, 1,675 dropped.
    // **Re-measured 2026-10-19: 1,472 written.** The road under the rocket is the
    // start line, which draws HD's authored dark constant diffuse since the
    // normal map stopped being drawn as its colour (it was bright purple), so
    // about 1,400 black pixels are the road and the margin to a flat-black
    // rocket is the rocket's own area on top of them, not the old 57 to 1,675.
    let Some(frame) = frame_of(
        "rocket",
        304,
        Some("24.60,-47.48,-190.74,0,-0.51,-0.85,0,1,0"),
    ) else {
        return;
    };
    let black = count(&frame, (470, 230, 780, 390), |p| {
        p.into_iter().max() < Some(40)
    });
    println!("black pixels in the rocket's box: {black}");
    assert!(
        black < 2300,
        "the rocket is flat black: no light rig reached it"
    );
}

/// A rocket's smoke ribbon reads its two colour taps decoded on fetch.
///
/// Unit 0 and unit 1 of the ribbon's draws carry gamma nibble 7 on two live shots
/// (`docs/rendering/hd-unlit-programs.md`, "The weapon units, read live"), and the
/// packer then encodes the product, so a pale smoke stores darker and bluer than the
/// raw tap did. The chase camera at tick 324, the ribbon in the 160 x 140 box ahead of
/// the nose at (400, 170): the box's summed mean channels are 472 decoded and 494 raw.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_rockets_smoke_reads_its_colour_taps_decoded() {
    let Some(frame) = frame_of("rocket", 324, None) else {
        return;
    };
    let mut sum = 0u64;
    let mut pixels = 0u64;
    for y in 170..310 {
        for x in 400..560 {
            sum += frame[y * SIZE.0 + x]
                .into_iter()
                .map(u64::from)
                .sum::<u64>();
            pixels += 1;
        }
    }
    let mean = sum as f64 / pixels as f64;
    println!("summed mean channels in the smoke's box: {mean:.1}");
    assert!(
        mean < 483.0,
        "the smoke reads its colour taps raw, as the console does not: {mean:.1}"
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_laid_bombs_body_is_lit_by_the_circuits_rig() {
    // The bomb lies at (10.04, -50.05, -195.83) at tick 310. Pixels with every
    // channel under 40 in its box: 1,463 written, 2,297 dropped.
    let Some(frame) = frame_of(
        "bomb",
        310,
        Some("10.04,-46.55,-190.03,0,-0.51,-0.85,0,1,0"),
    ) else {
        return;
    };
    let black = count(&frame, (360, 170, 560, 300), |p| {
        p.into_iter().max() < Some(40)
    });
    println!("black pixels in the bomb's box: {black}");
    assert!(
        black < 1900,
        "the bomb is as dark as the stand-in light left it"
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn the_cannons_muzzle_flash_takes_the_circuits_scene() {
    // The chase camera at tick 304, the flash in a 66 x 72 box ahead of the
    // nose. Near-white pixels: 1,742 written, 1,576 dropped (2,916 and 2,849
    // before the hull's `VertexColour1` became a factor on its light, which
    // darkened the hull pixels this box also holds). The frame is
    // deterministic, so 1,660 sits between the two.
    // **Re-measured 2026-10-19: 1,167 written.** The box holds the start line
    // too, which was a bright purple strip and is its authored dark constant
    // diffuse now, so the near-white count fell by what the strip supplied. The
    // stand-in figure under the new road was not measured: 1,000 keeps the
    // flash's own pixels and has lost the old margin.
    let Some(frame) = frame_of("cannon", 304, None) else {
        return;
    };
    let white = count(&frame, (383, 246, 449, 318), |p| {
        p.into_iter().max() > Some(168)
    });
    println!("near-white pixels in the flash's box: {white}");
    assert!(
        white > 1000,
        "the muzzle flash is shaded from the stand-in scene"
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_plasma_explosions_shells_glow_violet_from_the_real_eye() {
    // The bolt bursts near (289.5, -39.4, -194.0) by about tick 430, on the climb's wall:
    // HD's floor follower turns the bolt parallel to the floor, so it no longer bends with
    // the road past it (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "On Moa Therma's
    // bank"). Its halo, ring and sphere are about 46 across at 447; the camera is 90 units off
    // along the same viewing direction as before. Violet pixels: 8,079 written.
    let Some(frame) = frame_of(
        "plasma",
        447,
        Some("204.94,-19.58,-168.85,0.94,-0.22,-0.28,0.00,1.00,0.00"),
    ) else {
        return;
    };
    let violet = count(&frame, (0, 0, SIZE.0, SIZE.1), |[r, g, b]| {
        let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
        b > 124 && r > 80 && r < 172 && g + 15 < r && b > g + 37
    });
    println!("violet pixels: {violet}");
    assert!(
        violet > 3000,
        "the shells are ghosts: their rim is read from the world's origin"
    );
}

/// The sphere's own program fades it: alpha `2 rim^(2 t) sum(c) (1 - 0.585 t)`, `t` the
/// blast's age, so it is a full marbled ball at first and thins to its rim, where the lit
/// stand-in drew the same dome until the models hide
/// (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The blast's three programs").
/// Both frames are judged while the sphere model is still drawn: a second on it is gone
/// with or without the fade.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_plasma_explosions_sphere_fades_with_its_age() {
    const POSE: &str = "204.94,-19.58,-168.85,0.94,-0.22,-0.28,0.00,1.00,0.00";
    // A box on the sphere's upper left, clear of the striped hoarding behind it.
    const BOX: (usize, usize, usize, usize) = (360, 160, 510, 310);
    // A box on the sphere's lower body, inside its rim, over the road.
    const BODY: (usize, usize, usize, usize) = (430, 300, 560, 380);
    let violet = |frame: &[[u8; 3]], area| {
        count(frame, area, |[r, g, b]| {
            let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
            r - g > 20 && b - g > 20
        })
    };
    let (Some(young), Some(later)) = (
        frame_of("plasma", 447, Some(POSE)),
        frame_of("plasma", 455, Some(POSE)),
    ) else {
        return;
    };
    let (young, later) = (violet(&young, BOX), violet(&later, BODY));
    println!("violet pixels: {young} in the young sphere's box, {later} in its body 8 ticks on");
    // 10,800 of the box's 22,500 at tick 447. 1,238 of the body's 10,400 at tick 455; a
    // sphere whose alpha does not fall with its age reads 3,238 there.
    assert!(young > 6000, "the young sphere fills its box: {young}");
    assert!(later < 2200, "the sphere does not thin as it ages: {later}");
}

/// Talon's Junction in Detonator mode, Square held for two ticks from tick 385 and the frame at
/// tick 388, with the weapon lights on or off.
fn detonator_volley_frame(weapon_lights: bool) -> Option<Vec<[u8; 3]>> {
    let image = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    let scratch = oag_testdata::scratch::dir(&format!("det-volley-{weapon_lights}"));
    let out = scratch.join("frame.png");
    let script = scratch.join("fire.inputs");
    std::fs::write(&script, "385 none\n2 square\n1 none\n").expect("the input script");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
    command
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--size",
            "960x544",
        ])
        .args(["--track", r"Data\Environments\Talons_Junction\track.vex"])
        .args(["--team", "FEISAR", "--mode", "detonator"])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--shadows", "off"])
        .args(["--ticks", "388", "--input-script"])
        .arg(&script)
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"));
    if !weapon_lights {
        command.arg("--no-weapon-lights");
    }
    assert!(command.status().expect("running oag-game").success());
    let frame = rgb_of(&std::fs::read(&out).expect("the frame"));
    std::fs::remove_dir_all(&scratch).ok();
    Some(frame)
}

/// **The Detonator cannon's muzzle lights reach the frame** (`Scene::with_hull_lights`): the
/// same volley drawn with and without the weapon lights differs on the hull beside the muzzles
/// (1,008 pixels over a summed difference of 12 on the measured frame; none when the scene's
/// wiring or the title's flag is dropped).
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn the_detonator_cannons_lights_reach_the_frame() {
    let (Some(lit), Some(dark)) = (detonator_volley_frame(true), detonator_volley_frame(false))
    else {
        return;
    };
    let differing = lit
        .iter()
        .zip(&dark)
        .filter(|(a, b)| {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| i32::from(*x).abs_diff(i32::from(*y)))
                .sum::<u32>()
                > 12
        })
        .count();
    println!("pixels the cannon's lights change: {differing}");
    assert!(differing > 300, "the lights never reached the frame");
}

/// **A charging Plasma's shockwave ring reaches the frame** (HD's chain, `Chain::set_rings`): the
/// ring adds its two samples of the scene around the nose, which saturates the road there.
/// White pixels around the nose at tick 340: 17,679 drawn, 5,816 with the chain's wiring dropped.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU adapter"]
fn a_charging_plasmas_shockwave_ring_lights_the_road_at_the_nose() {
    let Some(frame) = frame_of("plasma", 340, None) else {
        return;
    };
    let white = count(&frame, (200, 100, 760, 300), |[r, g, b]| {
        r.min(g).min(b) > 168
    });
    println!("white pixels: {white}");
    assert!(
        white > 11_000,
        "no ring around the charging Plasma: {white}"
    );
}

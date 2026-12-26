//! Tech De Ra Reverse's gantry lettering: an opaque unlit gradient, a blended halo and a
//! nearly clear glass film over it (`docs/formats/rcsmaterial.md`, "The Tech De Ra gantry
//! holograms").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! The camera and boxes are those of a PS3 original frame: the logo and the word are orange
//! there, and the rock behind shows through the glass between the letters.

#[test]
#[ignore = "needs the HD disc image"]
fn tech_de_ras_gantry_lettering_is_orange_and_the_rock_shows_through_its_glass() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("hd-gantry-hologram");
    let shot = scratch.join("gantry.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args(["--race", "--mode", "time_trial", "--no-audio"])
        .args([
            "--track",
            r"Data\Environments\Tech_De_Ra\track_reversed.vex",
        ])
        .arg(
            "--camera-pose=-563.299955,-2.541276,-45.364162,\
             0.219803,-0.206752,0.953384,0.037817,0.978355,0.203449",
        )
        .args(["--camera-fov", "60", "--size", "1920x1080", "--screenshot"])
        .arg(&shot)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .output()
        .expect("running oag-game");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let png = std::fs::read(&shot).expect("the screenshot");
    let frame = oag_texture::replacer::decode_png(&png).expect("a PNG");
    let pixel = |x: usize, y: usize| {
        let at = 4 * (y * frame.width as usize + x);
        [0, 1, 2].map(|c| f64::from(frame.rgba[at + c]))
    };
    for (x0, y0, x1, y1) in [(775, 318, 845, 388), (850, 340, 1080, 380)] {
        let [mut red, mut blue] = [0.0; 2];
        for y in y0..y1 {
            for x in x0..x1 {
                red += pixel(x, y)[0];
                blue += pixel(x, y)[2];
            }
        }
        let count = ((x1 - x0) * (y1 - y0)) as f64;
        let spread = (red - blue) / count;
        assert!(spread > 35.0, "box {x0},{y0}: red minus blue {spread}");
    }
    let greys: Vec<f64> = (352..366)
        .flat_map(|y| (885..945).map(move |x| (x, y)))
        .map(|(x, y)| pixel(x, y).iter().sum::<f64>() / 3.0)
        .collect();
    let mean = greys.iter().sum::<f64>() / greys.len() as f64;
    let spread =
        (greys.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / greys.len() as f64).sqrt();
    assert!(
        spread > 12.0,
        "the glass hides the rock: deviation {spread}"
    );
}

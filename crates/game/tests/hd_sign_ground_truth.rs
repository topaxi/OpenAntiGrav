//! HD's start sign on Chenghou Project is amber where the original's is, not white.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! The camera, clock and box are those of a PS3 original frame, where the letter stroke in the
//! box reads blue/red 0.61; a sign whose `VertexColour1` is also added as vertex light reads 0.95
//! (`docs/formats/rcsmaterial.md`, "The signs against the original").

#[test]
#[ignore = "needs the HD disc image"]
fn chenghous_sign_letter_is_amber_as_the_original_is() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("hd-sign");
    let shot = scratch.join("sign.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args([
            "--race",
            "--mode",
            "time_trial",
            "--no-audio",
            "--no-effects",
        ])
        .args([
            "--track",
            r"Data\Environments\04_Chenghou_Project\track.vex",
        ])
        .arg(
            "--camera-pose=-241.917368,30.970796,477.436009,\
             -0.710931,-0.099832,0.696140,-0.072904,0.995002,0.068237",
        )
        .args(["--camera-fov", "60", "--anim-seconds", "421.666"])
        .args(["--size", "1920x1080", "--screenshot"])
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
    let [mut red, mut blue] = [0u64; 2];
    for y in 232..252 {
        for x in 1340..1450 {
            let at = 4 * (y * frame.width as usize + x);
            red += u64::from(frame.rgba[at]);
            blue += u64::from(frame.rgba[at + 2]);
        }
    }
    let ratio = blue as f64 / red as f64;
    assert!((0.55..0.70).contains(&ratio), "blue/red {ratio:.3}");
}

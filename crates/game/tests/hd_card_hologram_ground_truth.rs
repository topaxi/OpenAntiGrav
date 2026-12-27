//! Tech De Ra's red EG.X signs are billboard cards on `scanlinebillboard` quads.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! The camera and boxes are those of a PS3 original frame, where both boxes are dark red. The
//! card rebind once replaced the quad's scanline and layer pictures with 1x1 stand-ins, which
//! left the hanging signs black (`docs/formats/rcsmaterial.md`, "The billboard cards keep the
//! hologram's own pictures").

#[test]
#[ignore = "needs the HD disc image"]
fn tech_de_ras_hanging_signs_are_red_as_the_originals_are() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("hd-card-hologram");
    let shot = scratch.join("signs.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args(["--race", "--mode", "time_trial", "--no-audio"])
        .args(["--track", r"Data\Environments\Tech_De_Ra\track.vex"])
        .arg(
            "--camera-pose=-545.958710,26.777355,-184.911834,\
             0.300284,0.102574,-0.948318,-0.051226,0.994501,0.091348",
        )
        .args([
            "--camera-fov",
            "59.9985",
            "--size",
            "1920x1080",
            "--screenshot",
        ])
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
    for (x0, y0, x1, y1) in [(590, 30, 650, 60), (1240, 160, 1300, 200)] {
        let [mut red, mut blue] = [0u64; 2];
        for y in y0..y1 {
            for x in x0..x1 {
                let at = 4 * (y * frame.width as usize + x);
                red += u64::from(frame.rgba[at]);
                blue += u64::from(frame.rgba[at + 2]);
            }
        }
        let count = ((x1 - x0) * (y1 - y0)) as u64;
        assert!(
            red / count > 12 && red > 2 * blue,
            "box {x0},{y0}: red {} blue {}",
            red / count,
            blue / count
        );
    }
}

//! Ubermall Reverse's road edge: `d_s_n_r` weights its sun lobe by a map's colour
//! (`docs/formats/rcsmaterial.md`, "The specular map of `d_s_n_r`").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! The camera and box are those of a PS3 original frame, where a quarter of the box is near
//! white (cream stripes between dark lanes). Weighted by the albedo's solid alpha, the lobe
//! washed over 60 % of it.

#[test]
#[ignore = "needs the HD disc image"]
fn ubermalls_road_edge_keeps_its_dark_lanes() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("hd-road-specular");
    let shot = scratch.join("road.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args(["--race", "--mode", "time_trial", "--no-audio"])
        .args([
            "--track",
            r"Data\Environments\05_Ubermall\track_reversed.vex",
        ])
        .arg(
            "--camera-pose=827.241866,85.461450,-188.548937,\
             -0.984549,0.022116,-0.173705,-0.047861,0.920231,0.388439",
        )
        .args([
            "--camera-fov",
            "60.0000",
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
    let (x0, y0, x1, y1) = (200, 900, 600, 1080);
    let white = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| 4 * (y * frame.width as usize + x)))
        .filter(|&at| frame.rgba[at..at + 3].iter().all(|&c| c > 244))
        .count();
    let share = white * 100 / ((x1 - x0) * (y1 - y0));
    assert!(share < 40, "{share} % of the road edge is white");
}

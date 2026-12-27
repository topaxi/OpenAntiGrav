//! The road a spot light falls on reads as the PS3 original's does, at one place under Metropia's
//! scale of 2.0 and one under Chenghou's 0.8 (`docs/rendering/hd-spot-lights.md`, "Against the
//! original").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! Each patch's expected value is the mean grey of the same pixels in a frame of the original.

/// A patch as `(x0, y0, x1, y1)` and the original's mean grey there.
type Patch = ((usize, usize, usize, usize), f64);

fn road_reads(label: &str, track: &str, camera: &str, fov: &str, patches: &[Patch]) {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(label);
    let shot = scratch.join("road.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args(["--race", "--mode", "time_trial", "--no-audio"])
        .args(["--track", track])
        .arg(format!("--camera-pose={camera}"))
        .args(["--camera-fov", fov, "--size", "1920x1080", "--screenshot"])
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
    let read: Vec<f64> = patches
        .iter()
        .map(|&((x0, y0, x1, y1), _)| {
            let sum: f64 = (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| 4 * (y * frame.width as usize + x)))
                .map(|at| {
                    let [r, g, b] = [0, 1, 2].map(|c| f64::from(frame.rgba[at + c]));
                    0.299 * r + 0.587 * g + 0.114 * b
                })
                .sum();
            sum / ((x1 - x0) * (y1 - y0)) as f64
        })
        .collect();
    assert!(
        read.iter()
            .zip(patches)
            .all(|(ours, &(_, original))| (ours - original).abs() <= 5.0),
        "{label}: ours {read:.1?} against the original's {patches:?}"
    );
}

#[test]
#[ignore = "needs the HD disc image"]
fn metropias_road_reads_as_the_originals() {
    road_reads(
        "hd-spot-road-metropia",
        r"Data\Environments\02_Track\track.vex",
        "905.132235,-8.288775,118.319420,0.400724,-0.029010,0.915740,-0.024685,0.998794,0.042443",
        "59.9991",
        &[((150, 760, 330, 860), 78.0), ((1350, 850, 1550, 940), 79.0)],
    );
}

#[test]
#[ignore = "needs the HD disc image"]
fn chenghous_road_reads_as_the_originals() {
    road_reads(
        "hd-spot-road-chenghou",
        r"Data\Environments\04_Chenghou_Project\track_reversed.vex",
        "-10.970751,-3.250097,-421.659319,-0.968930,-0.002543,0.247320,-0.003631,0.999986,-0.003945",
        "60.0000",
        &[((380, 850, 560, 950), 88.0), ((1350, 850, 1550, 950), 78.0)],
    );
}

//! The cloud drift is blended between ticks: two draws of one tick at
//! different `--draw-alpha` differ in the sky of HD's Sol 2.
//!
//! **`#[ignore]`d, needs a disc image** (`just test-data`).

use std::path::Path;

/// Sky filled by the cloud bank at [`POSE`], in a 1920x1080 capture:
/// `x0, y0, x1, y1`.
const SKY: (usize, usize, usize, usize) = (200, 150, 600, 450);

/// Changed pixels in [`SKY`] that only the clouds' drift can account for.
/// The same pair of captures changes 590 there with the drift not blended and
/// 15742 with it.
const BLENDED: usize = 1500;

const POSE: &str = "--camera-pose=49.095544,11.163053,184.814281,\
                    -0.988212,-0.147289,-0.041754,-0.153067,0.945653,0.286899";

/// The held frame at `alpha`, RGBA.
fn held_frame(image: &Path, dir: &Path, alpha: &str) -> Vec<u8> {
    let out = dir.join(format!("{alpha}.png"));
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--mode",
            "time_trial",
        ])
        .args(["--track", r"Data\Environments\12_Sol_2\track.vex"])
        .args([POSE, "--camera-fov", "60", "--size", "1920x1080"])
        .args(["--pose-hold", "--ticks", "300", "--draw-alpha", alpha])
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .output()
        .expect("oag-game ran");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let file = std::fs::File::open(&out).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a buffer size")];
    let info = reader.next_frame(&mut pixels).expect("a frame");
    assert_eq!((info.width, info.height), (1920, 1080));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    pixels
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_cloud_drift_moves_between_ticks() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("cloud-drift");
    let (before, now) = (
        held_frame(&image, &dir, "0.0"),
        held_frame(&image, &dir, "1.0"),
    );
    let (x0, y0, x1, y1) = SKY;
    let changed = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (y * 1920 + x) * 4))
        .filter(|&at| before[at..at + 3] != now[at..at + 3])
        .count();
    assert!(changed > BLENDED, "{changed} sky pixels changed");
}

//! The road a spot light falls on reads as the PS3 original's does, at one place under Metropia's
//! scale of 2.0 and one under Chenghou's 0.8 (`docs/rendering/hd-spot-lights.md`, "Against the
//! original").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! Each patch's expected value is the mean grey of the same pixels in a frame of the original.

/// A patch as `(x0, y0, x1, y1)` and the original's mean grey there.
type Patch = ((usize, usize, usize, usize), f64);

/// Where the frame's craft was, as `--field-from` reads it: the team, then its left, up and
/// forward rows and its position.
struct Craft {
    team: &'static str,
    pose: &'static str,
}

fn road_reads(
    label: &str,
    track: &str,
    camera: &str,
    fov: &str,
    craft: Option<&Craft>,
    patches: &[Patch],
) {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir(label);
    let shot = scratch.join("road.png");
    let mut game = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
    if let Some(Craft { team, pose }) = craft {
        let field = scratch.join("field.csv");
        std::fs::write(
            &field,
            format!(
                "slot,team,left_x,left_y,left_z,up_x,up_y,up_z,fwd_x,fwd_y,fwd_z,pos_x,pos_y,pos_z,\
                 vel_x,vel_y,vel_z\n0,{team},{pose},0,0,0\n"
            ),
        )
        .expect("the craft's pose");
        game.args([
            "--team",
            team,
            "--pose-hold",
            "--ticks",
            "60",
            "--field-from",
        ])
        .arg(field);
    }
    let out = game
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
        None,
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
        None,
        &[((380, 850, 560, 950), 88.0), ((1350, 850, 1550, 950), 78.0)],
    );
}

/// The craft of the frame, held where it was: its shadow from the lamp falls behind it and the
/// lamp lights its hull (`docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md`, "Against the
/// original").
#[test]
#[ignore = "needs the HD disc image"]
fn metropias_lamp_lights_and_shadows_the_craft() {
    road_reads(
        "hd-spot-shadow-metropia",
        r"Data\Environments\02_Track\track.vex",
        "905.132235,-8.288775,118.319420,0.400724,-0.029010,0.915740,-0.024685,0.998794,0.042443",
        "59.9991",
        Some(&Craft {
            team: "Assegai",
            pose: "0.917709,0.040022,-0.395231,-0.064033,0.996805,-0.047743,0.392058,0.069122,0.91734,910.022705,-10.473114,129.086212",
        }),
        &[
            ((990, 960, 1040, 1000), 36.0),
            ((985, 930, 1020, 950), 11.1),
        ],
    );
}

#[test]
#[ignore = "needs the HD disc image"]
fn chenghous_lamp_lights_and_shadows_the_craft() {
    road_reads(
        "hd-spot-shadow-chenghou",
        r"Data\Environments\04_Chenghou_Project\track_reversed.vex",
        "-10.970751,-3.250097,-421.659319,-0.968930,-0.002543,0.247320,-0.003631,0.999986,-0.003945",
        "60.0000",
        Some(&Craft {
            team: "AG_Systems_c1",
            pose: "0.247363,0.004713,0.968911,0.09267,0.995289,-0.0285,-0.964481,0.096839,0.245761,-22.095598,-5.138898,-418.80069",
        }),
        &[
            ((940, 1000, 1060, 1060), 27.7),
            // The lit wings.
            ((780, 750, 850, 800), 90.3),
            ((1070, 750, 1140, 800), 77.0),
        ],
    );
}

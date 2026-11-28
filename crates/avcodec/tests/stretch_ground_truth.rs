//! The stretch decoder against the `ffmpeg` child: one H.264 picture of
//! Pulse's intro movie (`docs/formats/atrac3plus.md`, "libavcodec in
//! process").
//!
//! **`#[ignore]`d and never run in CI.** Needs a disc image and an `ffmpeg`.
#![cfg(feature = "stretch")]

use std::process::Command;

use oag_assets::Archive;
use oag_avcodec::first_h264_picture;
use oag_testdata::scratch;
use oag_video::pmf;

fn ffmpeg(args: &[&str], out: &std::path::Path) -> Vec<u8> {
    let mut command: Command = oag_ffmpeg::command(oag_ffmpeg::Tool::Ffmpeg);
    let done = command
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .arg(out)
        .output()
        .expect("ffmpeg runs");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    std::fs::read(out).expect("ffmpeg wrote the file")
}

#[test]
#[ignore = "needs a disc image in data/images/ and an ffmpeg"]
fn the_intro_picture_matches_the_ffmpeg_child() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let spec = format!("{}:PSP_GAME/USRDIR/Data.wad", image.display());
    let mut data = Archive::open(&spec).expect("opening Data.wad");
    let movie = data.read_name(r"Data\Movies\Intro.PMF").expect("Intro.PMF");
    let video = pmf::demux(&movie).expect("demuxes").video;

    let units = pmf::access_units(&video);
    let picture = first_h264_picture(units.iter().map(|r| &video[r.clone()]))
        .unwrap_or_else(|e| panic!("{e}"));

    let dir = scratch::dir("avcodec-h264");
    let input = dir.path().join("video.h264");
    std::fs::write(&input, &video).expect("writes the stream");
    let theirs = ffmpeg(
        &[
            "-i",
            input.to_str().expect("UTF-8"),
            "-frames:v",
            "1",
            "-pix_fmt",
            "yuv420p",
            "-f",
            "rawvideo",
        ],
        &dir.path().join("frame.yuv"),
    );
    println!(
        "h264: {}x{}, {} bytes",
        picture.width,
        picture.height,
        picture.planes.len()
    );
    assert_eq!((picture.width, picture.height), (480, 272));
    assert!(picture.planes == theirs, "the first picture differs");
}

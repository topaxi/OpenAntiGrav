//! The stretch decoders against the `ffmpeg` child: one H.264 picture of
//! Pulse's intro movie, and the first audio track of HD's studio logo reel
//! (`docs/formats/atrac3plus.md`, "libavcodec in process").
//!
//! **`#[ignore]`d and never run in CI.** Needs disc images and an `ffmpeg`.
#![cfg(feature = "stretch")]

use std::process::Command;

use oag_assets::Archive;
use oag_avcodec::{AudioDecoder, first_h264_picture, to_s16};
use oag_testdata::scratch;
use oag_video::{bik, pmf};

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

/// HD's studio logo reel: its first audio track's packets, as the `bink`
/// demuxer cuts them (a `u32` length ahead of each track's chunk in every
/// frame).
fn bink_packets(blob: &[u8], header: &bik::Header) -> Vec<Vec<u8>> {
    let tracks = header.audio.len();
    let table = bik::FIXED_HEADER_LEN + 12 * tracks;
    let u32_at = |at: usize| u32::from_le_bytes(blob[at..at + 4].try_into().unwrap()) as usize;
    (0..header.frame_count)
        .filter_map(|frame| {
            let at = u32_at(table + 4 * frame) & !1;
            let len = u32_at(at);
            (len >= 4).then(|| blob[at + 4..at + 4 + len].to_vec())
        })
        .collect()
}

#[test]
#[ignore = "needs an HD image in data/images/ and an ffmpeg"]
fn the_studio_logo_audio_matches_the_ffmpeg_child() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA02.PSARC", image.display());
    let mut archive = oag_assets::psarc::Archive::open(&spec).expect("the archive opens");
    let blob = archive
        .read_path("/data/fe/images/studioliverpool.bik")
        .expect("reading the logo reel");
    let header = bik::parse(&blob).expect("a Bink header");
    let track = header.audio[0];
    let name = if track.is_dct() {
        c"binkaudio_dct"
    } else {
        c"binkaudio_rdft"
    };
    let mut decoder = AudioDecoder::open(name, track.channels(), track.sample_rate, 0, &blob[..4])
        .unwrap_or_else(|e| panic!("{e}"));
    let mut samples = Vec::new();
    for packet in bink_packets(&blob, &header) {
        decoder
            .decode_packet(&packet, &mut samples)
            .unwrap_or_else(|e| panic!("{e}"));
    }
    decoder
        .finish(&mut samples)
        .unwrap_or_else(|e| panic!("{e}"));
    let ours: Vec<i16> = samples.into_iter().map(to_s16).collect();

    let dir = scratch::dir("avcodec-bink");
    let input = dir.path().join("logo.bik");
    std::fs::write(&input, &blob).expect("writes the movie");
    let raw = ffmpeg(
        &[
            "-i",
            input.to_str().expect("UTF-8"),
            "-map",
            "0:a:0",
            "-f",
            "s16le",
        ],
        &dir.path().join("track.s16"),
    );
    let (pairs, _) = raw.as_chunks::<2>();
    let theirs: Vec<i16> = pairs.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let differing = ours.iter().zip(&theirs).filter(|(a, b)| a != b).count();
    println!(
        "bink audio ({:?}, {} ch): ours {} samples, child {}, {differing} differ",
        name,
        track.channels(),
        ours.len(),
        theirs.len()
    );
    assert_eq!(ours.len(), theirs.len());
    assert_eq!(differing, 0);
}

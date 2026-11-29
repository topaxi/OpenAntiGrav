//! The in-process Bink audio decoder against the `ffmpeg` child, sample for
//! sample, on every audio track of every `.bik` HD/Fury ships
//! (`docs/formats/bik.md`, "Audio packets").
//!
//! **`#[ignore]`d and never run in CI.** Needs the decrypted HD image and an
//! `ffmpeg`.
#![cfg(oag_libavcodec)]

use std::path::Path;

use oag_assets::psarc::Archive;
use oag_music::{at3, inprocess};
use oag_testdata::scratch;
use oag_video::bik;

use crate::atrac3p_ground_truth::assert_matches_child;

const ARCHIVES: [&str; 7] = [
    "DATA00.PSARC",
    "DATA01.PSARC",
    "DATA02.PSARC",
    "DATA03.PSARC",
    "DATA04.PSARC",
    "DATA05.PSARC",
    "DATA06.PSARC",
];

/// `ffmpeg -map 0:a:<track>`, the reference decode.
fn child(file: &Path, track: usize, channels: u16, sample_rate: u32, dir: &Path) -> at3::Pcm {
    let out = dir.join(format!("a{track}.s16le"));
    let done = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(file)
        .args(["-vn", "-map", &format!("0:a:{track}")])
        .args(["-acodec", "pcm_s16le"])
        .args(["-ar", &sample_rate.to_string()])
        .args(["-ac", &channels.to_string()])
        .args(["-f", "s16le"])
        .arg(&out)
        .output()
        .expect("ffmpeg runs");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    let bytes = std::fs::read(&out).expect("ffmpeg wrote the track");
    at3::Pcm {
        samples: bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect(),
        channels,
        sample_rate,
    }
}

/// Every `.bik` with audio on the disc, every track of it.
#[test]
#[ignore = "needs an HD image in data/images/ and an ffmpeg"]
fn every_hd_bink_audio_track_matches_the_ffmpeg_child() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let dir = scratch::dir("avcodec-bink");
    let (mut files, mut tracks, mut codecs) = (0, 0, std::collections::BTreeSet::new());
    for archive in ARCHIVES {
        let spec = format!("{}:PS3_GAME/USRDIR/{archive}", image.display());
        let mut open = Archive::open(&spec).expect("the archive opens");
        let paths: Vec<String> = open
            .paths()
            .iter()
            .filter(|path| path.to_ascii_lowercase().ends_with(".bik"))
            .cloned()
            .collect();
        for path in paths {
            // The track count is in the fixed header, so a silent file is not
            // read whole.
            let head = open
                .peek_path(&path, bik::FIXED_HEADER_LEN as u64)
                .expect("peeking a .bik");
            if head[0x28..0x2c] == [0; 4] {
                continue;
            }
            let blob = open.read_path(&path).expect("reading a .bik");
            let header = bik::parse(&blob).expect("a Bink header");
            let file = dir.path().join("movie.bik");
            std::fs::write(&file, &blob).expect("writing the movie");
            files += 1;
            for (index, track) in header.audio.iter().enumerate() {
                let label = format!("{archive} {path} track {index}");
                // The route the game takes: the track's packets cut out of the
                // file, then decoded from memory.
                let audio = oag_video::packets::bink_audio(&blob, index)
                    .unwrap_or_else(|e| panic!("{label}: {e}"));
                let packets: Vec<&[u8]> = audio.packets().collect();
                let ours = inprocess::bink_packets(
                    track.is_dct(),
                    track.channels(),
                    track.sample_rate,
                    &audio.setup,
                    &packets,
                )
                .unwrap_or_else(|e| panic!("{label}: {e:#}"));
                let theirs = child(
                    &file,
                    index,
                    track.channels(),
                    track.sample_rate,
                    dir.path(),
                );
                assert!(ours.samples.iter().any(|&s| s != 0), "{label}: silence");
                assert_matches_child(&label, &ours, &theirs);
                codecs.insert((track.is_dct(), track.channels(), track.sample_rate));
                tracks += 1;
            }
        }
    }
    println!("{files} files, {tracks} tracks, {codecs:?}");
    assert_eq!(
        (files, tracks),
        (6, 12),
        "files with audio, and their tracks"
    );
}

//! A Wipeout Pulse ISO in the card's own ISO folder, told by what is in it, not by its name.
//! Read only.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use std::io::{Read as _, Seek as _, SeekFrom};

use crate::{Report, now};

/// Where the console's own menu looks for disc images.
pub const FOLDER: &str = "ms0:/ISO";

/// Where the speed test reads from, and how much.
const SPEED_AT: u64 = 64 << 20;
const SPEED_BYTES: usize = 4 << 20;
const CHUNK: usize = 64 << 10;

/// The files of the folder and of the folders in it.
fn files() -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![(String::from(FOLDER), 1)];
    while let Some((folder, deeper)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{folder}/{name}");
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if deeper > 0 {
                        folders.push((path, deeper - 1));
                    }
                }
                _ => found.push(path),
            }
        }
    }
    found
}

fn bytes_at<const N: usize>(path: &str, at: u64) -> Option<[u8; N]> {
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut bytes = [0; N];
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// Sequential reading of the image, in kilobytes a second.
fn speed(path: &str) -> Option<u64> {
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(SPEED_AT)).ok()?;
    let mut chunk = vec![0_u8; CHUNK];
    let began = now();
    for _ in 0..SPEED_BYTES / CHUNK {
        file.read_exact(&mut chunk).ok()?;
    }
    let micros = u64::from(now().wrapping_sub(began)).max(1);
    Some(SPEED_BYTES as u64 * 1_000_000 / 1024 / micros)
}

/// The first ISO that opens as Wipeout Pulse, its open time and read speed reported.
pub fn find(report: &mut Report) -> Option<String> {
    let files = files();
    report.say(format!("{} files there", files.len()));
    let (mut other, mut compressed) = (0, 0);
    for path in files {
        if bytes_at::<4>(&path, 0) == Some(*b"CISO") {
            compressed += 1;
            continue;
        }
        // The first volume descriptor of an ISO 9660 image.
        if bytes_at::<5>(&path, 0x8001) != Some(*b"CD001") {
            continue;
        }
        let began = now();
        let opened = oag_source::title::open_source(&path, Vec::new(), Vec::new());
        match opened {
            Ok(opened) if opened.title.name == oag_pulse::TITLE.name => {
                report.say(format!(
                    "Wipeout Pulse found, opened in {} ms",
                    now().wrapping_sub(began) / 1000
                ));
                if let Some(speed) = speed(&path) {
                    report.say(format!("card reads {speed} KiB/s (4 MiB in order)"));
                }
                return Some(path);
            }
            _ => other += 1,
        }
    }
    report.say(format!(
        "{other} other disc images, {compressed} compressed ones (CSO, not read)"
    ));
    None
}

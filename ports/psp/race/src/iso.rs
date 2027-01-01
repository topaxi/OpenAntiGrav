//! The disc images in the card's own ISO folder, told by what is in them, not by their names.
//! Read only.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;

use oag_disc::Platform;
use oag_title::Title;

use crate::{Report, now};

/// Where the console's own menu looks for disc images.
pub const FOLDER: &str = "ms0:/ISO";

/// Where the speed test reads from, and how much.
const SPEED_AT: u64 = 64 << 20;
const SPEED_BYTES: usize = 4 << 20;
const CHUNK: usize = 64 << 10;

/// An image the program can race.
#[derive(Clone)]
pub struct Game {
    pub path: String,
    pub serial: Option<String>,
    pub title: &'static Title,
}

impl Game {
    /// The file's own name.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

/// The folder's games, by path, and how many CSO images are there, which this engine does not
/// read. A game is a PSP disc of a title with a race ladder; the other discs of the folder are
/// the player's own.
pub fn games(report: &mut Report) -> (Vec<Game>, usize) {
    let began = now();
    let survey = oag_source::survey::folder(Path::new(FOLDER));
    let mut other = 0;
    let games: Vec<Game> = survey
        .found
        .into_iter()
        .filter_map(|found| {
            let title = found.title.ok().filter(|title| {
                found.platform == Platform::Psp && title.race.speed_classes.is_some()
            });
            let Some(title) = title else {
                other += 1;
                return None;
            };
            Some(Game {
                path: found.path.to_string_lossy().into_owned(),
                serial: found.serial,
                title,
            })
        })
        .collect();
    report.say(format!(
        "{FOLDER}: {} games, {other} other disc images, {} compressed ones, in {} ms",
        games.len(),
        survey.compressed,
        now().wrapping_sub(began) / 1000
    ));
    if let Some(first) = games.first()
        && let Some(speed) = speed(&first.path)
    {
        report.say(format!("card reads {speed} KiB/s (4 MiB in order)"));
    }
    (games, survey.compressed)
}

/// Sequential reading of the image, in kilobytes a second.
fn speed(path: &str) -> Option<u64> {
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(SPEED_AT)).ok()?;
    let mut chunk = std::vec![0_u8; CHUNK];
    let began = now();
    for _ in 0..SPEED_BYTES / CHUNK {
        file.read_exact(&mut chunk).ok()?;
    }
    let micros = u64::from(now().wrapping_sub(began)).max(1);
    Some(SPEED_BYTES as u64 * 1_000_000 / 1024 / micros)
}

/// The first Wipeout Pulse image, which the recorded races were recorded on.
pub fn recorded(report: &mut Report) -> Option<String> {
    games(report)
        .0
        .into_iter()
        .find(|game| game.title.name == oag_pulse::TITLE.name)
        .map(|game| game.path)
}

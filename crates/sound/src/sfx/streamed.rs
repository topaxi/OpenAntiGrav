//! Announcer lines kept as streamed files: a bank whose key-ons name ATRAC9 files instead of
//! waveforms ([`oag_title::StreamedSpeech`], 2048's `Speech_NGP.bnk`).
//!
//! Each cue's list is walked as any 2048 list is, and every file it keys is read and decoded
//! here, at load: nothing is read while the race runs. A stream bank may key waveforms of its
//! own as well (the Zone countdown's).

use std::sync::Arc;

use oag_assets::source::Archives;
use oag_audio::Sound;
use oag_formats::sblk::{self, timeline::WalkModel};
use oag_gameplay::cue::{Cue, PickupVoice, RaceVoice};

use super::layers::{Decoder, Layer, Timeline};
use super::{Banks, CueTables, Limits, Loaded};

impl Banks {
    /// Loads every line `table` lists in the voice of `team` (the player's), from the folder of
    /// `language` (the English name of the player's language), else the table's fallback.
    /// A line that will not load is a report line and silence. Never fails.
    pub fn load_streamed_speech(
        &mut self,
        archives: &mut Archives,
        table: &oag_title::StreamedSpeech,
        team: Option<&str>,
        language: Option<&str>,
        zone: bool,
    ) {
        self.speech_queue = Some(table.queue_ticks);
        let folders = language_folders(language, table.fallback_language);
        let walk = LineWalk {
            voice: team.map_or(0, |team| table.voice_of(team)),
            ..LineWalk::default()
        };
        let own = table.zone.filter(|_| zone);
        let main: Vec<_> = table
            .cues
            .iter()
            .filter(|(row, _)| own.is_none_or(|own| own.cues.iter().all(|(r, _)| r != row)))
            .copied()
            .collect();
        self.load_bank_lines(archives, table.bank, &main, table.streams, &folders, walk);
        if let Some(own) = own {
            // The Zone lines open on a zero wait.
            let walk = LineWalk {
                zero_waits: true,
                ..walk
            };
            self.load_bank_lines(archives, own.bank, own.cues, table.streams, &folders, walk);
        }
    }

    /// The `cues` rows of one streamed bank.
    fn load_bank_lines(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        cues: &[(&str, &str)],
        streams: &str,
        folders: &[String],
        walk: LineWalk,
    ) {
        let blob = match archives.read_name(entry) {
            Ok(blob) => blob,
            Err(e) => {
                self.report.push(format!("sfx: {entry} not read: {e}"));
                return;
            }
        };
        let bank = match sblk::Bank::parse_streams(&blob) {
            Ok(mut bank) => {
                bank.linear_levels = self.levels == oag_title::group_volume::GroupVolumeLaw::Linear;
                bank
            }
            Err(e) => {
                self.report
                    .push(format!("sfx: {entry} does not parse: {e}"));
                return;
            }
        };
        for cue in streamed_candidates() {
            let Some(&(_, name)) = cues.iter().find(|(row, _)| *row == cue.name()) else {
                continue;
            };
            match load_line(archives, &bank, streams, folders, name, walk) {
                Ok((timeline, files)) => {
                    self.report.push(format!(
                        "sfx: {name} -> {} from {entry} ({files})",
                        timeline.layers.len()
                    ));
                    self.sounds.insert(cue, loaded_of(&timeline));
                    self.timelines.insert(cue, vec![timeline]);
                }
                Err(e) => self.report.push(format!("sfx: {name} not played: {e:#}")),
            }
        }
    }
}

/// The stream folders to try, the player's language first.
pub(super) fn language_folders(language: Option<&str>, fallback: &str) -> Vec<String> {
    language
        .map(str::to_lowercase)
        .into_iter()
        .chain([fallback.to_string()])
        .collect()
}

/// How one caller's lines are walked.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct LineWalk {
    /// Cue variable 0, the pickup lines' team voice.
    pub voice: i8,
    /// Pass a `0x1a` 0 as adding no wait (`rand16 % 1`), which the Zone lines open on.
    pub zero_waits: bool,
    /// The countdown's walk: a wait nothing audible follows is passed and rear
    /// voices pan to the edge, as the named countdown's own banks are walked.
    pub countdown: bool,
}

/// One line of a streamed bank: its key, its cue name and what came of it.
pub(super) type StreamedLine<'a, K> = (K, &'a str, anyhow::Result<(Timeline, String)>);

/// Reads the streamed bank `entry` and walks each of `names` in it, decoding the
/// files now so nothing is read while the race runs. `Err` is why the bank
/// itself did not open.
pub(super) fn read_lines<'a, K: Copy>(
    archives: &mut Archives,
    entry: &str,
    streams: &oag_title::LineStreams,
    language: Option<&str>,
    levels: oag_title::group_volume::GroupVolumeLaw,
    walk: LineWalk,
    names: &[(K, &'a str)],
) -> Result<Vec<StreamedLine<'a, K>>, String> {
    let blob = archives
        .read_name(entry)
        .map_err(|e| format!("{entry} not read: {e}"))?;
    let mut bank =
        sblk::Bank::parse_streams(&blob).map_err(|e| format!("{entry} does not parse: {e}"))?;
    bank.linear_levels = levels == oag_title::group_volume::GroupVolumeLaw::Linear;
    let folders = language_folders(language, streams.fallback_language);
    Ok(names
        .iter()
        .map(|&(key, name)| {
            let line = load_line(archives, &bank, streams.folder, &folders, name, walk);
            (key, name, line)
        })
        .collect())
}

impl Banks {
    /// The named countdown out of a bank of streamed files: what
    /// [`Self::load_countdown`] does for a bank of waveforms.
    pub(super) fn load_streamed_start(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        streams: &oag_title::LineStreams,
        language: Option<&str>,
        cues: &[(Cue, &str)],
        report: &mut Vec<String>,
    ) {
        let walk = LineWalk {
            zero_waits: true,
            countdown: true,
            ..LineWalk::default()
        };
        let lines = match read_lines(archives, entry, streams, language, self.levels, walk, cues) {
            Ok(lines) => lines,
            Err(e) => {
                report.push(format!("sfx: {e}"));
                return;
            }
        };
        for (cue, name, line) in lines {
            match line {
                Ok((timeline, files)) => {
                    report.push(format!(
                        "sfx: {name} -> {} voice(s) from {entry} ({files})",
                        timeline.layers.len()
                    ));
                    self.sounds.insert(cue, loaded_of(&timeline));
                    self.timelines.insert(cue, vec![timeline]);
                }
                Err(e) => report.push(format!("sfx: {name} not played: {e:#}")),
            }
        }
    }
}

/// A timeline's waveforms as the flat set a [`Loaded`] keeps beside it.
pub(super) fn loaded_of(timeline: &Timeline) -> Loaded {
    Loaded {
        waveforms: timeline
            .layers
            .iter()
            .map(|layer| (Arc::clone(&layer.sound), false))
            .collect(),
        limits: Limits::default(),
    }
}

/// The cues a streamed table may name.
fn streamed_candidates() -> impl Iterator<Item = Cue> {
    PickupVoice::ALL
        .into_iter()
        .map(Cue::PickupVoice)
        .chain([
            Cue::PassVoice,
            Cue::ElitePassVoice,
            Cue::PerfectLap,
            Cue::NewLapRecord,
        ])
        .chain(RaceVoice::ALL.into_iter().map(Cue::RaceVoice))
}

/// `name`'s list walked with `voice` in cue variable 0, every file it keys read and decoded.
pub(super) fn load_line(
    archives: &mut Archives,
    bank: &sblk::Bank,
    streams: &str,
    folders: &[String],
    name: &str,
    walk: LineWalk,
) -> anyhow::Result<(Timeline, String)> {
    let tick = oag_title::SequenceTick::Vita;
    let ticks_per_second = tick
        .ticks_per_second()
        .ok_or_else(|| anyhow::anyhow!("no tick rate"))?;
    let cue = bank
        .cue_named_or_hashed(name)
        .ok_or_else(|| anyhow::anyhow!("the bank holds no such cue"))?;
    let model = WalkModel {
        goto_markers: true,
        globals: Some([0; sblk::timeline::GLOBAL_SLOTS]),
        parameters: [walk.voice, 0, 0, 0],
        vita: true,
        zero_waits: walk.zero_waits,
        tail_waits: walk.countdown,
        ..WalkModel::default()
    };
    let walked = bank.cue_timeline_modelled(&cue, &[], model);
    anyhow::ensure!(
        walked.is_complete() && !walked.grains.is_empty(),
        "its list keys nothing this walk reads (unread {:02x?})",
        walked.unread
    );
    let mut layers = Vec::with_capacity(walked.grains.len());
    let mut files = Vec::new();
    let rear = if walk.countdown {
        super::layers::RearPan::Edge
    } else {
        super::layers::RearPan::default()
    };
    let mut decoder = Decoder {
        rear,
        ..Decoder::default()
    };
    for grain in &walked.grains {
        // A stream bank still holds waveforms of its own (the countdown's 16-bit
        // PCM, behind the name pool), keyed by the ordinary key-on.
        if grain.sound.opcode != sblk::STREAM_KEY_ON {
            let layer = decoder
                .layer(bank, name, grain, ticks_per_second)?
                .ok_or_else(|| anyhow::anyhow!("a waveform decodes to nothing"))?;
            files.push(format!("waveform at {:#x}", grain.sound.offset));
            layers.push(layer);
            continue;
        }
        let file = bank
            .stream_name(&grain.sound)
            .ok_or_else(|| anyhow::anyhow!("a key-on names no file"))?;
        let (blob, folder) = read_stream(archives, streams, folders, file)?;
        let pcm = oag_music::at9::decode(&blob).map_err(|e| anyhow::anyhow!("{file}: {e:#}"))?;
        let gain = grain.scale * super::voice_level(bank, grain.cue_volume, grain.sound.volume);
        let sound = Sound::shared(Arc::new(pcm.samples), pcm.channels, pcm.sample_rate)?
            .with_pan_volume_gain(gain)
            .with_volume_group(grain.cue_group);
        files.push(format!(r"{folder}\{file}"));
        layers.push(Layer {
            sound: Arc::new(sound),
            looping: false,
            delay: f64::from(grain.tick) / ticks_per_second,
            angle: grain.angle,
            rear,
            bend: None,
            limits: Limits::default(),
            handler: 0,
        });
    }
    let timeline = Timeline {
        layers,
        bends: Vec::new(),
        modulated: Vec::new(),
    };
    Ok((timeline, files.join(", ")))
}

/// `file` out of the first of `folders` under `streams` that holds it.
fn read_stream(
    archives: &mut Archives,
    streams: &str,
    folders: &[String],
    file: &str,
) -> anyhow::Result<(Vec<u8>, String)> {
    let mut last = None;
    for folder in folders {
        match archives.read_name(&format!(r"{streams}\{folder}\{file}")) {
            Ok(blob) => return Ok((blob, folder.clone())),
            Err(e) => last = Some(e),
        }
    }
    Err(anyhow::anyhow!(
        "{file} is in no folder of {streams} ({folders:?}): {}",
        last.map_or_else(String::new, |e| e.to_string())
    ))
}

//! Announcer lines kept as streamed files: a bank whose key-ons name ATRAC9 files instead of
//! waveforms ([`oag_title::StreamedSpeech`], 2048's `Speech_NGP.bnk`).
//!
//! Each cue's list is walked as any 2048 list is, with the voice in cue variable 0, and every
//! file it keys is read and decoded here, at load: nothing is read while the race runs.

use std::sync::Arc;

use oag_assets::source::Archives;
use oag_audio::Sound;
use oag_formats::sblk::{self, timeline::WalkModel};
use oag_gameplay::cue::{Cue, PickupVoice};

use super::layers::{Layer, Timeline};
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
    ) {
        let blob = match archives.read_name(table.bank) {
            Ok(blob) => blob,
            Err(e) => {
                self.report
                    .push(format!("sfx: {} not read: {e}", table.bank));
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
                    .push(format!("sfx: {} does not parse: {e}", table.bank));
                return;
            }
        };
        let voice = team.map_or(0, |team| table.voice_of(team));
        let folders = language_folders(language, table.fallback_language);
        for cue in streamed_candidates() {
            let Some(&(_, name)) = table.cues.iter().find(|(row, _)| *row == cue.name()) else {
                continue;
            };
            match load_line(archives, &bank, table.streams, &folders, name, voice, false) {
                Ok((timeline, files)) => {
                    self.report.push(format!(
                        "sfx: {name} -> {} from {} ({files})",
                        timeline.layers.len(),
                        table.bank
                    ));
                    let waveforms = timeline
                        .layers
                        .iter()
                        .map(|layer| (Arc::clone(&layer.sound), false))
                        .collect();
                    self.sounds.insert(
                        cue,
                        Loaded {
                            waveforms,
                            limits: Limits::default(),
                        },
                    );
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

/// The cues a streamed table may name.
fn streamed_candidates() -> impl Iterator<Item = Cue> {
    PickupVoice::ALL
        .into_iter()
        .map(Cue::PickupVoice)
        .chain([Cue::PassVoice, Cue::ElitePassVoice])
}

/// `name`'s list walked with `voice` in cue variable 0, every file it keys read and decoded.
pub(super) fn load_line(
    archives: &mut Archives,
    bank: &sblk::Bank,
    streams: &str,
    folders: &[String],
    name: &str,
    voice: i8,
    // Pass a `0x1a` 0 as adding no wait (`rand16 % 1`), which the class lines open on.
    zero_waits: bool,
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
        parameters: [voice, 0, 0, 0],
        vita: true,
        zero_waits,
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
    for grain in &walked.grains {
        let file = bank
            .stream_name(&grain.sound)
            .ok_or_else(|| anyhow::anyhow!("a key-on names no file"))?;
        let (blob, folder) = read_stream(archives, streams, folders, file)?;
        let pcm = oag_music::at9::decode(&blob).map_err(|e| anyhow::anyhow!("{file}: {e:#}"))?;
        let gain = grain.scale * super::voice_level(bank, grain.cue_volume, grain.sound.volume);
        let sound = Sound::shared(Arc::new(pcm.samples), pcm.channels, pcm.sample_rate)?
            .with_pan_volume_gain(gain);
        files.push(format!(r"{folder}\{file}"));
        layers.push(Layer {
            sound: Arc::new(sound),
            looping: false,
            delay: f64::from(grain.tick) / ticks_per_second,
            angle: grain.angle,
            rear: super::layers::RearPan::default(),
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

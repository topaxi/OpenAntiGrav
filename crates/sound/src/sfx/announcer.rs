//! Zone mode's announcer: the milestone voice lines a title calls out as the run
//! passes each threshold in its own ladder.
//!
//! Split out of [`super`] like [`super::Engine`]: a law with its own load step
//! and name lookup, not a cue from [`super::Cue`]'s closed set.
//! [`oag_title::ZoneAnnouncer`] explains why the ladder is per-title data (Pulse,
//! Pure and HD each ship a different one).
//!
//! Evidence: `docs/formats/psp-audio.md#speech_zonebnk-names-the-zone-announcer-one-ladder-per-title`
//! and [`zone-mode.md`](../../../../../docs/ghidra/functions/psp-pulse-usa/zone-mode.md#the-ten-second-step):
//! confidence 95 that each named milestone's bank cue exists and decodes,
//! confidence 75 that the zone counter reaching that number is the trigger,
//! traced end to end only on Pulse (the table's thresholds and the bank's cue
//! order agree ordinally, but the final dispatch is outside this project's
//! Ghidra database).
//!
//! A title with no [`oag_title::ZoneAnnouncer`] loads an empty announcer and
//! plays nothing, as [`super::Banks`] does for an unresolved cue. A bank of
//! streamed files is read through `super::streamed`.
//!
//! [`ClassAnnouncer`] is the sibling keyed by speed-class stage, see
//! [`oag_title::ZoneClassAnnouncer`].

use std::collections::BTreeMap;
use std::sync::Arc;

use oag_assets::source::Archives;
use oag_audio::Sound;
use oag_core::Rng;
use oag_formats::sblk;

use super::banks::load_track_cue;
use super::compose::{Line, compose_sequence};
use super::layers::{self, CueVoice, Timeline};
use super::streamed::{LineWalk, loaded_of, read_lines};
use super::{Loaded, load_named_cue};

/// One title's decoded Zone announcer: every milestone its ladder names that
/// decoded, keyed by the zone number that plays it.
#[derive(Debug, Default, Clone)]
pub struct Announcer {
    lines: BTreeMap<u16, Loaded>,
    /// The timeline of each streamed line, which plays instead of a flat pick.
    timelines: BTreeMap<u16, Timeline>,
    /// An HD-lineage race's speed-class lines, by the zone that posts each.
    class_lines: BTreeMap<u16, Timeline>,
    /// What loading did, for the race's report (as [`super::Banks::report`]).
    pub report: Vec<String>,
}

impl Announcer {
    /// Reads and decodes every milestone [`oag_title::ZoneAnnouncer`] names.
    ///
    /// Never fails: no announcer, an unreadable bank or one undecodable cue is a
    /// report line and silence for that milestone, as in `Banks::load`.
    #[must_use]
    pub fn load(
        archives: &mut Archives,
        table: Option<&oag_title::ZoneAnnouncer>,
        levels: oag_title::group_volume::GroupVolumeLaw,
        language: Option<&str>,
    ) -> Self {
        let mut lines = BTreeMap::new();
        let mut timelines = BTreeMap::new();
        let mut report = Vec::new();

        let Some(table) = table else {
            return Self::default();
        };
        if let Some(streams) = table.streams {
            return Self::load_streamed(archives, table, &streams, levels, language);
        }

        let blob = match archives.read_name(table.bank) {
            Ok(blob) => blob,
            Err(e) => {
                report.push(format!("announcer: {} not read: {e}", table.bank));
                return Self {
                    lines,
                    report,
                    ..Self::default()
                };
            }
        };
        let mut bank = match sblk::Bank::parse(&blob) {
            Ok(bank) => bank,
            Err(e) => {
                report.push(format!("announcer: {} not decoded: {e}", table.bank));
                return Self {
                    lines,
                    report,
                    ..Self::default()
                };
            }
        };
        bank.linear_levels = levels == oag_title::group_volume::GroupVolumeLaw::Linear;
        // The lineage's `DLC1` banks hash their names under a block version that does not say so.
        bank.table_hashed = !table.milestones.iter().any(|&m| {
            bank.cue_named(&oag_title::ZoneAnnouncer::cue_name(m))
                .is_some()
        });

        for &milestone in table.milestones {
            let name = oag_title::ZoneAnnouncer::cue_name(milestone);
            // A sequence is played as one, not sampled: Pulse's `zone_N` is ZONE,
            // the number and CLEAR on authored delays (`super::compose`). Any other
            // shape keeps the flat pick below.
            match compose_sequence(&bank, &name, table.tick) {
                Ok(Some(sequence)) => {
                    let zone = milestone + table.post_offset;
                    let loaded = match sequence.line {
                        Line::Mixed(sound) => {
                            report.push(format!(
                                "announcer: {name} -> sequence of {} grain(s), {:.2}s",
                                sequence.grains,
                                sound.seconds()
                            ));
                            Loaded {
                                waveforms: vec![(sound, false)],
                                limits: Default::default(),
                            }
                        }
                        Line::Voices(timeline) => {
                            report.push(format!(
                                "announcer: {name} -> sequence of {} delayed voice(s)",
                                sequence.grains
                            ));
                            let loaded = loaded_of(&timeline);
                            timelines.insert(zone, timeline);
                            loaded
                        }
                    };
                    lines.insert(zone, loaded);
                    continue;
                }
                Ok(None) => {}
                Err(e) => {
                    report.push(format!("announcer: {name} not composed: {e}"));
                    continue;
                }
            }
            match load_track_cue(&bank, &name) {
                Ok((loaded, skipped)) => {
                    let undecoded = if skipped == 0 {
                        String::new()
                    } else {
                        format!(", {skipped} skipped: decoded to no samples")
                    };
                    report.push(format!(
                        "announcer: {name} -> {} waveform(s){undecoded}",
                        loaded.waveforms.len()
                    ));
                    lines.insert(milestone + table.post_offset, loaded);
                }
                Err(e) => report.push(format!("announcer: {name} not loaded: {e}")),
            }
        }

        Self {
            lines,
            timelines,
            report,
            ..Self::default()
        }
    }

    /// The ladder out of a bank that names streamed files.
    fn load_streamed(
        archives: &mut Archives,
        table: &oag_title::ZoneAnnouncer,
        streams: &oag_title::LineStreams,
        levels: oag_title::group_volume::GroupVolumeLaw,
        language: Option<&str>,
    ) -> Self {
        let mut out = Self::default();
        let cue_names: Vec<String> = table
            .milestones
            .iter()
            .map(|&milestone| oag_title::ZoneAnnouncer::cue_name(milestone))
            .collect();
        let names: Vec<(u16, &str)> = table
            .milestones
            .iter()
            .zip(&cue_names)
            .map(|(&milestone, name)| (milestone + table.post_offset, name.as_str()))
            .collect();
        let walk = LineWalk {
            zero_waits: true,
            ..LineWalk::default()
        };
        let lines = match read_lines(
            archives, table.bank, streams, language, levels, walk, &names,
        ) {
            Ok(lines) => lines,
            Err(e) => {
                out.report.push(format!("announcer: {e}"));
                return out;
            }
        };
        for (zone, name, line) in lines {
            match line {
                Ok((timeline, files)) => {
                    out.report.push(format!(
                        "announcer: {name} (posted at zone {zone}) -> {} voice(s) ({files})",
                        timeline.layers.len()
                    ));
                    out.lines.insert(zone, loaded_of(&timeline));
                    out.timelines.insert(zone, timeline);
                }
                Err(e) => out
                    .report
                    .push(format!("announcer: {name} not played: {e:#}")),
            }
        }
        out
    }

    /// Adds the speed-class lines `lines` posts by zone, out of the hashed-name bank `entry`
    /// ([`oag_title::lineage::LineageSounds::class_lines`]). A line the bank does not give is a
    /// report line and silence.
    pub fn load_class_lines(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        lines: &[(u16, &str)],
        tick: oag_title::SequenceTick,
        levels: oag_title::group_volume::GroupVolumeLaw,
    ) {
        let Some(blob) = read_bank(archives, entry, &mut self.report) else {
            return;
        };
        let mut bank = match sblk::Bank::parse(&blob) {
            Ok(bank) => bank,
            Err(e) => {
                self.report
                    .push(format!("announcer: {entry} not decoded: {e}"));
                return;
            }
        };
        bank.linear_levels = levels == oag_title::group_volume::GroupVolumeLaw::Linear;
        bank.table_hashed = true;
        let walking = layers::Walking {
            hashed: true,
            zero_waits: true,
            ..layers::Walking::default()
        };
        for &(zone, name) in lines {
            match layers::timelines(&bank, name, tick, walking) {
                Ok(Some(mut timelines)) if !timelines.is_empty() => {
                    self.report.push(format!(
                        "announcer: {name} -> posted at zone {zone} from {entry}"
                    ));
                    self.class_lines.insert(zone, timelines.swap_remove(0));
                }
                Ok(_) => self
                    .report
                    .push(format!("announcer: {name} not played: no timeline")),
                Err(e) => self
                    .report
                    .push(format!("announcer: {name} not played: {e:#}")),
            }
        }
    }

    /// The voices of the speed-class line posted at `zone`.
    #[must_use]
    pub fn class_voices(&self, zone: u16, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        self.class_lines
            .get(&zone)
            .map(|timeline| timeline.voices(rng))
    }

    /// The voices of the streamed line posted at `zone`, or `None` for a flat
    /// line ([`Self::pick`]) or a zone with none.
    #[must_use]
    pub fn line_voices(&self, zone: u16, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        self.timelines
            .get(&zone)
            .map(|timeline| timeline.voices(rng))
    }

    /// Whether this title's ladder decoded no milestones at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// One waveform for a milestone's line, chosen by `rng` among alternates;
    /// `None` when that cue did not load or the title names no such milestone.
    #[must_use]
    pub fn pick(&self, milestone: u16, rng: &mut Rng) -> Option<(Arc<Sound>, bool)> {
        let loaded = self.lines.get(&milestone)?;
        let index = match u32::try_from(loaded.waveforms.len()) {
            Ok(len) if len > 1 => rng.below(len) as usize,
            _ => 0,
        };
        let (sound, looping) = &loaded.waveforms[index];
        Some((Arc::clone(sound), *looping))
    }
}

/// One title's decoded Zone speed-class announcer, [`Announcer`]'s sibling keyed
/// by stage number. [`oag_title::ZoneClassAnnouncer`] holds the evidence for the
/// call site; the trigger is the [`oag_title::ZoneStages::stage_for`] edge the
/// HUD text and colour grade key off, computed by the caller.
#[derive(Debug, Default, Clone)]
pub struct ClassAnnouncer {
    /// Each stage's line as the flat set of its cue's waveforms.
    lines: BTreeMap<u32, Loaded>,
    /// Each stage's line as the timeline its cue authors (a lead-in, then the
    /// voices), where the walk was complete. A line with none here plays its
    /// flat pick.
    line_timelines: BTreeMap<u32, Vec<Timeline>>,
    /// The tone every class step plays beside its line,
    /// [`oag_title::ZoneClassAnnouncer::tone`], as its timeline variants.
    /// Empty when the title names none or it did not build: a tone has no flat
    /// stand-in, one waveform of a layered wash is not the sound.
    tone: Vec<Timeline>,
    /// Same shape as [`Announcer::report`].
    pub report: Vec<String>,
}

impl ClassAnnouncer {
    /// Reads and decodes every stage [`oag_title::ZoneClassAnnouncer`] names,
    /// when this title has one. Never fails - see [`Announcer::load`].
    ///
    /// Both banks are read by name, so the copy the archive set resolves first
    /// is the one used: on the Fury disc `DATA00`'s `speech_zone.bnk` and
    /// `env0_zone.bnk`, the copies a Zone race has loaded.
    #[must_use]
    pub fn load(
        archives: &mut Archives,
        table: Option<&oag_title::ZoneClassAnnouncer>,
        levels: oag_title::group_volume::GroupVolumeLaw,
        language: Option<&str>,
    ) -> Self {
        let mut out = Self::default();
        let Some(table) = table else {
            return out;
        };

        if let Some(streams) = table.streams {
            out.load_streamed(archives, table, streams, levels, language);
        } else if let Some(blob) = read_bank(archives, table.bank, &mut out.report)
            && let Some(bank) = parse_bank(&blob, table.bank, levels, &mut out.report)
        {
            for stage in 1..=u32::try_from(table.classes.len()).unwrap_or(0) {
                let Some(name) = table.cue_name(stage) else {
                    continue;
                };
                let label = format!("{name} (stage {stage})");
                if let Some(loaded) = load_reported(&bank, name, &label, &mut out.report) {
                    out.lines.insert(stage, loaded);
                }
                if let Some(timelines) =
                    timelines_reported(&bank, name, table.tick, false, &mut out.report)
                {
                    out.line_timelines.insert(stage, timelines);
                }
            }
        }

        if let Some(tone) = table.tone {
            out.tone = load_tone(archives, tone, levels, &mut out.report);
        }
        out
    }

    /// Each stage's line out of a bank that names streamed files. A line that
    /// will not load is a report line and silence.
    fn load_streamed(
        &mut self,
        archives: &mut Archives,
        table: &oag_title::ZoneClassAnnouncer,
        streams: oag_title::LineStreams,
        levels: oag_title::group_volume::GroupVolumeLaw,
        language: Option<&str>,
    ) {
        let names: Vec<(u32, &str)> = (1..=u32::try_from(table.classes.len()).unwrap_or(0))
            .filter_map(|stage| table.cue_name(stage).map(|name| (stage, name)))
            .collect();
        let walk = LineWalk {
            zero_waits: true,
            ..LineWalk::default()
        };
        let lines = match read_lines(
            archives, table.bank, &streams, language, levels, walk, &names,
        ) {
            Ok(lines) => lines,
            Err(e) => {
                self.report.push(format!("class announcer: {e}"));
                return;
            }
        };
        for (stage, name, line) in lines {
            match line {
                Ok((timeline, files)) => {
                    self.report.push(format!(
                        "class announcer: {name} (stage {stage}) -> {} voice(s) ({files})",
                        timeline.layers.len()
                    ));
                    self.lines.insert(stage, loaded_of(&timeline));
                    self.line_timelines.insert(stage, vec![timeline]);
                }
                Err(e) => self
                    .report
                    .push(format!("class announcer: {name} not played: {e:#}")),
            }
        }
    }

    /// The voices of one class-step tone, or `None` when the title names none
    /// or it did not load.
    #[must_use]
    pub fn tone_voices(&self, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        variant(&self.tone, rng).map(|timeline| timeline.voices(rng))
    }

    /// The voices of `stage`'s line: its authored timeline when it built one,
    /// else one waveform chosen as [`Self::pick`] does. `None` when the cue did
    /// not load or the title names none for the stage.
    #[must_use]
    pub fn line_voices(&self, stage: u32, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        if let Some(timelines) = self.line_timelines.get(&stage)
            && let Some(timeline) = variant(timelines, rng)
        {
            return Some(timeline.voices(rng));
        }
        let (sound, looping) = self.pick(stage, rng)?;
        Some(vec![CueVoice::plain(sound, looping)])
    }

    /// Whether this title's ladder decoded no speed classes at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.tone.is_empty()
    }

    /// One waveform for `stage`'s line, chosen by `rng` among alternates; `None`
    /// when the cue did not load or the title names none (stage `0`, `Start`, on
    /// every title measured so far).
    #[must_use]
    pub fn pick(&self, stage: u32, rng: &mut Rng) -> Option<(Arc<Sound>, bool)> {
        pick(self.lines.get(&stage)?, rng)
    }
}

/// One of `timelines`, drawn when the cue has alternates.
fn variant<'a>(timelines: &'a [Timeline], rng: &mut Rng) -> Option<&'a Timeline> {
    let index = match u32::try_from(timelines.len()) {
        Ok(0) | Err(_) => return None,
        Ok(1) => 0,
        Ok(len) => rng.below(len) as usize,
    };
    timelines.get(index)
}

fn pick(loaded: &Loaded, rng: &mut Rng) -> Option<(Arc<Sound>, bool)> {
    let index = match u32::try_from(loaded.waveforms.len()) {
        Ok(len) if len > 1 => rng.below(len) as usize,
        _ => 0,
    };
    let (sound, looping) = loaded.waveforms.get(index)?;
    Some((Arc::clone(sound), *looping))
}

/// The tone's timeline variants out of the copy of its bank the archive set
/// resolves first, which is the copy a race has loaded (`DATA00`'s on Fury:
/// 67 cues, `light_wipe` at cue 63; `docs/ghidra/functions/ps3-hdfury-eu/sound.md`,
/// "The class-step cues"). A tone that does not build is silence and a report
/// line.
fn load_tone(
    archives: &mut Archives,
    tone: oag_title::ZoneClassTone,
    levels: oag_title::group_volume::GroupVolumeLaw,
    report: &mut Vec<String>,
) -> Vec<Timeline> {
    let oag_title::ZoneClassTone {
        bank: bank_name,
        cue,
        tick,
    } = tone;
    let Some(blob) = read_bank(archives, bank_name, report) else {
        return Vec::new();
    };
    let Some(bank) = parse_bank(&blob, bank_name, levels, report) else {
        return Vec::new();
    };
    // 2048's banks keep some cue names as hashes.
    let hashed = tick.vita_handlers();
    let named = if hashed {
        bank.cue_named_or_hashed(cue)
    } else {
        bank.cue_named(cue)
    };
    if named.is_none() {
        report.push(format!("class announcer: {bank_name} names no {cue}"));
        return Vec::new();
    }
    // `light_wipe` keys voices in the rear half of the pan law, which the
    // mixer does not model; the front-end reading plays them centred
    // (`layers::timelines`'s `front_end`, which on the PS3 tick also reads a
    // `0x19` group's count in the high byte, as HD's handler does; this cue has
    // no `0x19`).
    timelines_reported(&bank, cue, tick, true, report).unwrap_or_default()
}

/// `name`'s timelines, with the load report's line for what came of it.
fn timelines_reported(
    bank: &sblk::Bank,
    name: &str,
    tick: oag_title::SequenceTick,
    front_end: bool,
    report: &mut Vec<String>,
) -> Option<Vec<Timeline>> {
    match layers::timelines(
        bank,
        name,
        tick,
        layers::Walking {
            front_end,
            hashed: tick.vita_handlers(),
            zero_waits: true,
            ..layers::Walking::default()
        },
    ) {
        Ok(Some(timelines)) => {
            report.push(format!(
                "class announcer: {name} plays its timeline: {} variant(s) of {} voice(s)",
                timelines.len(),
                timelines.iter().map(|t| t.layers.len()).max().unwrap_or(0)
            ));
            Some(timelines)
        }
        Ok(None) => {
            report.push(format!("class announcer: {name} has no timeline"));
            None
        }
        Err(e) => {
            report.push(format!("class announcer: {name} timeline not built: {e}"));
            None
        }
    }
}

fn read_bank(archives: &mut Archives, name: &str, report: &mut Vec<String>) -> Option<Vec<u8>> {
    archives
        .read_name(name)
        .map_err(|e| report.push(format!("class announcer: {name} not read: {e}")))
        .ok()
}

fn parse_bank<'a>(
    blob: &'a [u8],
    name: &str,
    levels: oag_title::group_volume::GroupVolumeLaw,
    report: &mut Vec<String>,
) -> Option<sblk::Bank<'a>> {
    sblk::Bank::parse(blob)
        .map(|mut bank| {
            bank.linear_levels = levels == oag_title::group_volume::GroupVolumeLaw::Linear;
            bank
        })
        .map_err(|e| report.push(format!("class announcer: {name} not decoded: {e}")))
        .ok()
}

fn load_reported(
    bank: &sblk::Bank,
    name: &str,
    label: &str,
    report: &mut Vec<String>,
) -> Option<Loaded> {
    match load_named_cue(bank, name) {
        Ok((loaded, skipped)) => {
            let undecoded = if skipped == 0 {
                String::new()
            } else {
                format!(", {skipped} skipped: decoded to no samples")
            };
            report.push(format!(
                "class announcer: {label} -> {} waveform(s){undecoded}",
                loaded.waveforms.len()
            ));
            Some(loaded)
        }
        Err(e) => {
            report.push(format!("class announcer: {name} not loaded: {e}"));
            None
        }
    }
}

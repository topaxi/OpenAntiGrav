//! The disc's music as a console streams it: the front end's song and the soundtrack's, each
//! decoded here, brought to the mixer's rate and encoded to PS-ADPCM (`n3ds_drive::music`).

use anyhow::{Context as _, Result};
use n3ds_drive::music;
use n3ds_drive::sound::RATE;
use oag_audio::Sound;
use oag_formats::psadpcm::{BLOCK_SAMPLES, Encoder};
use std::collections::HashMap;
use std::path::Path;

use crate::Store;
use crate::progress::{Meter, Stage};

type FilterTable = Vec<[f32; 2 * REACH]>;
type FilterCache = HashMap<(u32, u32), FilterTable>;

/// Input samples each output sample is made of, either side.
const REACH: usize = 16;
/// Positions between two input samples the filter is worked out for.
const PHASES: usize = 512;
/// The highest `PI_Track` id a voice-over is looked for under.
const CIRCUITS: u32 = 64;

/// Writes `music/`: the menu's song and the first `songs` of the soundtrack, or all of
/// them, and `voice/`: each circuit's voice-over of the flight over the grid. A disc
/// without music writes nothing.
pub fn pack(
    store: &dyn Store,
    meter: &mut Meter<'_>,
    image: &str,
    songs: Option<usize>,
) -> Result<()> {
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    let cache = store.cache();
    store.folder(Path::new("music"))?;
    let listing = oag_music::listing(disc.title, &mut disc.archives)?;
    let wanted = songs.unwrap_or(listing.len()).min(listing.len());
    let clips = voice_entries(&disc);
    let mut filters = FilterCache::new();
    meter.expect(Stage::Music, 1 + wanted);
    meter.expect(Stage::Voices, clips.len());
    meter.step(Stage::Music, "the menu's song")?;
    match oag_music::load_front_end(disc.title, &mut disc.archives, &cache)? {
        Some((name, sound)) => {
            meter.line(&write(store, music::MENU, &sound, &name, &mut filters)?.0)
        }
        None => meter.line("music: no front end song on this disc"),
    }
    for (index, entry) in listing.iter().take(wanted).enumerate() {
        meter.step(Stage::Music, &format!("song {} of {wanted}", index + 1))?;
        let sound = oag_music::load_entry(disc.title, &mut disc.archives, entry.at, &cache, None)
            .with_context(|| format!("song {}", index + 1))?;
        meter.line(&write(store, &music::track(index), &sound, "song", &mut filters)?.0);
    }
    let names = oag_music::song_names::names(disc.title, &mut disc.archives, &listing[..wanted])?;
    let named = names.iter().flatten().count();
    store.write(
        Path::new(music::NAMES),
        music::names_text(&names).as_bytes(),
    )?;
    meter.line(&format!(
        "  {}: {named} of {wanted} songs named",
        music::NAMES
    ));
    voices(store, meter, &mut disc, &clips, &cache, &mut filters)?;
    let _ = std::fs::remove_dir_all(cache);
    Ok(())
}

/// The voice-overs of the title's flights, those the disc holds.
fn voice_entries(disc: &oag_source::title::Opened) -> Vec<(u32, String)> {
    let Some(rule) = disc.title.pre_race else {
        return Vec::new();
    };
    (1..=CIRCUITS)
        .map_while(|id| Some((id, rule.voice_over_entry(&id.to_string())?)))
        .filter(|(_, entry)| disc.archives.locate(entry).is_some())
        .collect()
}

/// `voice/`, as [`music::voice`] names them.
fn voices(
    store: &dyn Store,
    meter: &mut Meter<'_>,
    disc: &mut oag_source::title::Opened,
    entries: &[(u32, String)],
    cache: &Path,
    filters: &mut FilterCache,
) -> Result<()> {
    let (mut clips, mut bytes) = (0, 0);
    for (id, entry) in entries {
        meter.step(Stage::Voices, &format!("voice-over {id}"))?;
        let sound = oag_music::load_named(&mut disc.archives, entry, cache)
            .with_context(|| format!("voice-over {id}"))?;
        let to = music::voice(entry);
        bytes += write(store, &to, &sound, "voice", filters)?.1;
        clips += 1;
    }
    if let Some(each) = (bytes / 1024).checked_div(clips) {
        meter.line(&format!(
            "  voice/: {clips} voice-overs, {} KiB, {each} KiB each on average",
            bytes / 1024
        ));
    }
    Ok(())
}

/// Encodes `sound` to `to`; the report's line and the bytes written.
fn write(
    store: &dyn Store,
    to: &str,
    sound: &Sound,
    name: &str,
    filters: &mut FilterCache,
) -> Result<(String, usize)> {
    let channels = usize::from(sound.channels()).max(1);
    let from = sound.samples();
    let rate = sound.sample_rate();
    let table = (rate != RATE).then(|| {
        filters
            .entry((rate, RATE))
            .or_insert_with(|| build_filters(rate, RATE))
    });
    let resampled: [Vec<i16>; 2] = core::array::from_fn(|channel| {
        let pick = channel.min(channels - 1);
        let one: Vec<i16> = from.iter().skip(pick).step_by(channels).copied().collect();
        match table.as_deref() {
            Some(taps) => resample_with(&one, rate, RATE, taps),
            None => one,
        }
    });
    let blocks = encode(&resampled);
    store.write(Path::new(to), &blocks)?;
    let line = format!(
        "  {to}: {name}, {:.0} s, {} KiB",
        resampled[0].len() as f64 / f64::from(RATE),
        blocks.len() / 1024
    );
    Ok((line, blocks.len()))
}

/// Pairs of blocks, left then right, the last filled out with silence.
fn encode(channels: &[Vec<i16>; 2]) -> Vec<u8> {
    let mut encoders = [Encoder::default(), Encoder::default()];
    let mut out = Vec::new();
    for block in 0..channels[0].len().div_ceil(BLOCK_SAMPLES) {
        for (samples, encoder) in channels.iter().zip(&mut encoders) {
            let next = core::array::from_fn(|i| {
                samples.get(block * BLOCK_SAMPLES + i).copied().unwrap_or(0)
            });
            out.extend(encoder.block(&next));
        }
    }
    out
}

fn build_filters(rate: u32, wanted: u32) -> FilterTable {
    let cut = 0.95 * (wanted as f32 / rate as f32).min(1.0);
    (0..PHASES)
        .map(|phase| {
            let between = phase as f32 / PHASES as f32;
            let mut taps: [f32; 2 * REACH] = core::array::from_fn(|i| {
                // The distance from the output sample to input sample `i`.
                let x = i as f32 - (REACH - 1) as f32 - between;
                let angle = core::f32::consts::PI * x * cut;
                let sinc = if x == 0.0 {
                    1.0
                } else {
                    oag_core::math::sin(angle) / angle
                };
                let edge =
                    oag_core::math::sin(core::f32::consts::FRAC_PI_2 * (1.0 + x / REACH as f32));
                sinc * edge * edge
            });
            let sum: f32 = taps.iter().sum();
            taps.iter_mut().for_each(|tap| *tap /= sum);
            taps
        })
        .collect()
}

/// `from`, at `rate`, as samples at `wanted`: a windowed sinc that cuts above what the lower
/// of the two rates can hold.
#[cfg(test)]
fn resample(from: &[i16], rate: u32, wanted: u32) -> Vec<i16> {
    if rate == wanted {
        return from.to_vec();
    }
    let filters = build_filters(rate, wanted);
    resample_with(from, rate, wanted, &filters)
}

fn resample_with(from: &[i16], rate: u32, wanted: u32, filters: &FilterTable) -> Vec<i16> {
    let frames = (from.len() as u64 * u64::from(wanted) / u64::from(rate)) as usize;
    let tap_count = 2 * REACH;
    (0..frames)
        .map(|frame| {
            let at = frame as u64 * u64::from(rate);
            let (whole, rest) = (at / u64::from(wanted), at % u64::from(wanted));
            let phase = (rest * PHASES as u64 / u64::from(wanted)) as usize;
            let first = whole as i64 - (REACH - 1) as i64;
            let taps = &filters[phase];
            let value: f32 = if first >= 0 && first as usize + tap_count <= from.len() {
                let window = &from[first as usize..first as usize + tap_count];
                taps.iter()
                    .zip(window)
                    .map(|(&tap, &sample)| tap * f32::from(sample))
                    .sum()
            } else {
                taps.iter()
                    .enumerate()
                    .map(|(i, &tap)| {
                        let index = usize::try_from(first + i as i64).ok();
                        let sample = index.and_then(|index| from.get(index));
                        tap * f32::from(sample.copied().unwrap_or(0))
                    })
                    .sum()
            };
            value.round().clamp(-32768.0, 32767.0) as i16
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The peak of a tone of `hertz` at half scale after conversion from 44,100 Hz.
    fn peak(hertz: f32) -> (usize, i16) {
        let tone: Vec<i16> = (0..44_100)
            .map(|i| {
                let turns = (i as f32 * hertz / 44_100.0).fract();
                (oag_core::math::sin(turns * core::f32::consts::TAU) * 16_384.0) as i16
            })
            .collect();
        let out = resample(&tone, 44_100, RATE);
        let peak = out[REACH..out.len() - REACH]
            .iter()
            .map(|sample| sample.saturating_abs())
            .max()
            .unwrap_or(0);
        (out.len(), peak)
    }

    #[test]
    fn a_second_stays_a_second_and_keeps_what_the_lower_rate_can_hold() {
        let (frames, heard) = peak(1_000.0);
        assert_eq!(frames, RATE as usize);
        assert!((16_000..16_600).contains(&heard), "{heard}");
        // Above half of 32,728 Hz: gone, not folded back as another tone.
        let (_, gone) = peak(19_500.0);
        assert!(gone < 1_600, "{gone}");
    }
}

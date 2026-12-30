//! The disc's music as a console streams it: the front end's song and the soundtrack's, each
//! decoded here, brought to the mixer's rate and encoded to PS-ADPCM (`n3ds_drive::music`).

use anyhow::{Context as _, Result};
use n3ds_drive::music;
use n3ds_drive::sound::RATE;
use oag_audio::Sound;
use oag_formats::psadpcm::{BLOCK_SAMPLES, Encoder};
use std::path::Path;

/// Input samples each output sample is made of, either side.
const REACH: usize = 16;
/// Positions between two input samples the filter is worked out for.
const PHASES: usize = 512;
/// The highest `PI_Track` id a voice-over is looked for under.
const CIRCUITS: u32 = 64;

/// Writes `out/music/`: the menu's song and the first `songs` of the soundtrack, or all of
/// them, and `out/voice/`: each circuit's voice-over of the flight over the grid. Returns the
/// lines for the converter to print; a disc without music writes nothing.
pub fn pack(out: &Path, image: &str, songs: Option<usize>) -> Result<Vec<String>> {
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    let cache = out.join(".music-cache");
    std::fs::create_dir_all(out.join("music"))?;
    let mut lines = Vec::new();
    match oag_music::load_front_end(disc.title, &mut disc.archives, &cache)? {
        Some((name, sound)) => lines.push(write(out, music::MENU, &sound, &name)?),
        None => lines.push("music: no front end song on this disc".to_owned()),
    }
    let listing = oag_music::listing(disc.title, &mut disc.archives)?;
    let wanted = songs.unwrap_or(listing.len()).min(listing.len());
    for (index, entry) in listing.iter().take(wanted).enumerate() {
        let sound = oag_music::load_entry(disc.title, &mut disc.archives, entry.at, &cache, None)
            .with_context(|| format!("song {}", index + 1))?;
        lines.push(write(out, &music::track(index), &sound, "song")?);
    }
    let names = oag_music::song_names::names(disc.title, &mut disc.archives, &listing[..wanted])?;
    let named = names.iter().flatten().count();
    std::fs::write(out.join(music::NAMES), music::names_text(&names))
        .context("writing the song names")?;
    lines.push(format!(
        "  {}: {named} of {wanted} songs named",
        music::NAMES
    ));
    lines.extend(voices(&mut disc, out, &cache)?);
    let _ = std::fs::remove_dir_all(cache);
    Ok(lines)
}

/// The voice-overs of the title's flights, those the disc holds: `voice/`, as
/// [`music::voice`] names them.
fn voices(disc: &mut oag_source::title::Opened, out: &Path, cache: &Path) -> Result<Vec<String>> {
    let Some(rule) = disc.title.pre_race else {
        return Ok(Vec::new());
    };
    let (mut clips, mut bytes) = (0, 0);
    for id in 1..=CIRCUITS {
        let Some(entry) = rule.voice_over_entry(&id.to_string()) else {
            break;
        };
        if disc.archives.locate(&entry).is_none() {
            continue;
        }
        let sound = oag_music::load_named(&mut disc.archives, &entry, cache)
            .with_context(|| format!("voice-over {id}"))?;
        let to = music::voice(&entry);
        std::fs::create_dir_all(out.join("voice"))?;
        write(out, &to, &sound, "voice")?;
        clips += 1;
        bytes += std::fs::metadata(out.join(to))?.len();
    }
    if clips == 0 {
        return Ok(Vec::new());
    }
    Ok(vec![format!(
        "  voice/: {clips} voice-overs, {} KiB, {} KiB each on average",
        bytes / 1024,
        bytes / 1024 / clips
    )])
}

fn write(out: &Path, to: &str, sound: &Sound, name: &str) -> Result<String> {
    let channels = usize::from(sound.channels()).max(1);
    let from = sound.samples();
    let resampled: [Vec<i16>; 2] = core::array::from_fn(|channel| {
        let pick = channel.min(channels - 1);
        let one: Vec<i16> = from.iter().skip(pick).step_by(channels).copied().collect();
        resample(&one, sound.sample_rate(), RATE)
    });
    let blocks = encode(&resampled);
    std::fs::write(out.join(to), &blocks).with_context(|| format!("writing {to}"))?;
    Ok(format!(
        "  {to}: {name}, {:.0} s, {} KiB",
        resampled[0].len() as f64 / f64::from(RATE),
        blocks.len() / 1024
    ))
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

/// `from`, at `rate`, as samples at `wanted`: a windowed sinc that cuts above what the lower
/// of the two rates can hold.
fn resample(from: &[i16], rate: u32, wanted: u32) -> Vec<i16> {
    if rate == wanted {
        return from.to_vec();
    }
    let cut = 0.95 * (wanted as f32 / rate as f32).min(1.0);
    let filters: Vec<[f32; 2 * REACH]> = (0..PHASES)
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
        .collect();
    let frames = (from.len() as u64 * u64::from(wanted) / u64::from(rate)) as usize;
    (0..frames)
        .map(|frame| {
            let at = frame as u64 * u64::from(rate);
            let (whole, rest) = (at / u64::from(wanted), at % u64::from(wanted));
            let phase = (rest * PHASES as u64 / u64::from(wanted)) as usize;
            let first = whole as i64 - (REACH - 1) as i64;
            let value: f32 = filters[phase]
                .iter()
                .enumerate()
                .map(|(i, &tap)| {
                    let index = usize::try_from(first + i as i64).ok();
                    let sample = index.and_then(|index| from.get(index));
                    tap * f32::from(sample.copied().unwrap_or(0))
                })
                .sum();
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

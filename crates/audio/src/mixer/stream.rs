//! Music streamed off a card as PS-ADPCM, for a port that cannot hold a whole song: the port
//! reads blocks on a thread of its own and pushes them here, and the mixer decodes them as it
//! renders, ahead of the limiter, on the music bus.
//!
//! The stream is stereo at the mixer's own rate, in pairs of blocks: the left channel's, then
//! the right's.

use super::{Bus, CHANNELS, Mixer};
use oag_formats::psadpcm::{BLOCK_LEN, BLOCK_SAMPLES, History, decode_block};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Bytes of one pair of blocks.
const PAIR: usize = BLOCK_LEN * CHANNELS;

#[derive(Debug, Default)]
struct Inner {
    queue: VecDeque<u8>,
    history: [History; CHANNELS],
    /// The pair last decoded, and the frames of it already played.
    frames: [[i16; CHANNELS]; BLOCK_SAMPLES],
    played: usize,
    /// Whether a frame of what was pushed since the last clear has been taken.
    running: bool,
    /// Frames asked for and not there, once running.
    starved: u64,
}

impl Inner {
    fn next(&mut self) -> Option<[i16; CHANNELS]> {
        if self.played == 0 {
            if self.queue.len() < PAIR {
                return None;
            }
            for (channel, history) in self.history.iter_mut().enumerate() {
                let mut block = [0; BLOCK_LEN];
                for byte in &mut block {
                    *byte = self.queue.pop_front().unwrap_or(0);
                }
                for (frame, sample) in self.frames.iter_mut().zip(decode_block(&block, history)) {
                    frame[channel] = sample;
                }
            }
        }
        self.running = true;
        let frame = self.frames[self.played];
        self.played = (self.played + 1) % BLOCK_SAMPLES;
        Some(frame)
    }
}

/// The queue between the thread that reads and the thread that mixes; cloning it shares it.
#[derive(Debug, Clone, Default)]
pub struct MusicStream(Arc<Mutex<Inner>>);

impl MusicStream {
    /// Bytes a second of stream takes at `sample_rate`.
    #[must_use]
    pub fn bytes_a_second(sample_rate: u32) -> usize {
        sample_rate as usize / BLOCK_SAMPLES * PAIR
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Appends blocks read from the card.
    pub fn push(&self, data: &[u8]) {
        self.inner().queue.extend(data);
    }

    /// Bytes waiting to be decoded.
    #[must_use]
    pub fn queued(&self) -> usize {
        self.inner().queue.len()
    }

    /// Drops what is waiting, for another song.
    pub fn clear(&self) {
        let mut inner = self.inner();
        inner.queue.clear();
        inner.played = 0;
        inner.running = false;
    }

    /// Frames the mixer asked for and did not get in the middle of a song.
    #[must_use]
    pub fn starved(&self) -> u64 {
        self.inner().starved
    }
}

impl Mixer {
    /// Plays `stream` on the music bus until it is taken away.
    pub fn set_music_stream(&mut self, stream: Option<MusicStream>) {
        self.stream = stream;
    }

    /// Stops the stream where it stands, and lets it on again.
    pub fn hold_music_stream(&mut self, held: bool) {
        self.stream_held = held;
    }

    /// Adds the stream to the frames of `out`, which begin at frame `from` of the buffer.
    pub(super) fn mix_stream(&mut self, out: &mut [f32], from: usize) {
        let Some(stream) = self.stream.as_ref().filter(|_| !self.stream_held) else {
            return;
        };
        let bus = Bus::Music.index();
        let gain = self.bus_gain[bus] * self.bus_trim[bus] * self.master_gain * self.master_trim;
        let tap = &mut self.music_tap[from..];
        let mut inner = stream.inner();
        for (at, frame) in out.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
            let Some(next) = inner.next() else {
                if inner.running {
                    inner.starved += (tap.len() - at) as u64;
                }
                break;
            };
            let heard = next.map(|sample| f32::from(sample) / 32_768.0);
            tap[at] += 0.5 * (heard[0] + heard[1]);
            for (to, sample) in frame.iter_mut().zip(heard) {
                *to += sample * gain;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_formats::psadpcm::Encoder;

    /// A second of a steady tone, the right channel half the left.
    fn stream() -> MusicStream {
        let mut channels = [Encoder::default(), Encoder::default()];
        let stream = MusicStream::default();
        for block in 0..100 {
            for (channel, encoder) in channels.iter_mut().enumerate() {
                let samples = core::array::from_fn(|i| {
                    let t = (block * BLOCK_SAMPLES + i) as f32;
                    (oag_core::math::sin(t * 0.2) * 16_000.0 / (channel + 1) as f32) as i16
                });
                stream.push(&encoder.block(&samples));
            }
        }
        stream
    }

    fn peaks(out: &[f32]) -> [f32; 2] {
        core::array::from_fn(|c| {
            out.iter()
                .skip(c)
                .step_by(2)
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
        })
    }

    #[test]
    fn the_stream_plays_on_the_music_bus_and_its_tap() {
        let mut mixer = Mixer::new(32_728);
        mixer.set_music_stream(Some(stream()));
        mixer.set_bus_gain(Bus::Music, 0.5);
        mixer.set_bus_gain(Bus::Sfx, 0.0);
        let mut out = vec![0.0; 512 * 2];
        mixer.render(&mut out);
        let [left, right] = peaks(&out);
        assert!((0.23..0.26).contains(&left), "{left}");
        assert!((0.11..0.13).contains(&right), "{right}");
        let tapped = mixer
            .music_tap()
            .iter()
            .fold(0.0_f32, |p, s| p.max(s.abs()));
        assert!((0.34..0.38).contains(&tapped), "{tapped}");
    }

    #[test]
    fn a_held_stream_keeps_its_place_and_an_empty_one_counts() {
        let mut mixer = Mixer::new(32_728);
        let stream = stream();
        mixer.set_music_stream(Some(stream.clone()));
        mixer.hold_music_stream(true);
        let queued = stream.queued();
        let mut out = vec![0.0; 512 * 2];
        mixer.render(&mut out);
        assert_eq!((stream.queued(), peaks(&out)), (queued, [0.0; 2]));
        mixer.hold_music_stream(false);
        stream.clear();
        mixer.render(&mut out);
        assert_eq!(stream.starved(), 0, "no song yet is not starving");
        stream.push(&vec![0; queued]);
        for _ in 0..6 {
            mixer.render(&mut out);
        }
        assert_eq!(stream.starved(), 6 * 512 - 100 * BLOCK_SAMPLES as u64);
    }
}

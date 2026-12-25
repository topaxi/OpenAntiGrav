//! [`Mixer::skip_tick`]: a tick of a mixer nobody hears, moved in one step a voice whatever the
//! tick's length. A console whose sound chip plays the voices keeps their time with it.

use super::playhead::{Playhead, Step};
use super::{Mixer, Voice};

impl Mixer {
    /// One simulation tick of voices whose samples nobody takes: delays, releases, loops and
    /// ends move on as [`Self::advance_tick`] moves a [silent](Self::set_silent) mixer's, a
    /// voice ending on the same tick. No sample is read and no frame is walked, so the cost
    /// grows with the voices and their modulators' steps and not with the frames in a tick.
    pub fn skip_tick(&mut self, tick_hz: u32) {
        let total = self.sample_rate + self.tick_frame_remainder;
        let tick_hz = tick_hz.max(1);
        self.tick_frame_remainder = total % tick_hz;
        self.music_tap.clear();
        let mut left = (total / tick_hz) as usize;
        while left > 0 {
            let span = self.modulators.span(left);
            self.skip_span(span);
            self.step_modulators(span);
            left -= span;
        }
    }

    fn skip_span(&mut self, frames: usize) {
        let rate = f64::from(self.sample_rate);
        for voice in &mut self.voices {
            if voice.held {
                continue;
            }
            let (Some(sound), Some(_)) = (&voice.sound, voice.bus) else {
                continue;
            };
            let step = Step::new(
                f64::from(sound.sample_rate()) / rate
                    * f64::from(voice.pitch * self.modulators.now(voice.modulator).rate),
            );
            let source = sound.frames();
            let (mut delay, mut release) = (voice.delay, voice.release);
            if skip(
                &mut voice.position,
                &mut delay,
                &mut release,
                step,
                source,
                voice.looping,
                frames,
            ) {
                *voice = Voice::default();
            } else {
                voice.release = release;
                voice.delay = delay;
            }
        }
    }
}

/// Moves one voice on by `count` output frames, as that many calls of
/// [`super::gate::voice_gate`] would. Returns whether it ended.
fn skip(
    position: &mut Playhead,
    delay: &mut u32,
    release: &mut Option<u32>,
    step: Step,
    frames: usize,
    looping: bool,
    count: usize,
) -> bool {
    let waited = (*delay as usize).min(count);
    *delay -= waited as u32;
    let count = count - waited;
    if count == 0 {
        return false;
    }
    if frames == 0 {
        return true;
    }
    let sounding = release.map_or(count, |left| count.min(left as usize));
    let ran_out = sounding < count;
    if let Some(left) = release {
        *left -= sounding as u32;
    }
    if sounding > 0 {
        // The last frame sounded: it wraps a loop, or ends a one-shot, before it is read.
        let mut last = *position;
        last.advance_by(step, sounding - 1);
        if last.past(frames) {
            if !looping {
                return true;
            }
            last.wrap(frames);
        }
        last.advance(step);
        *position = last;
    }
    ran_out
}

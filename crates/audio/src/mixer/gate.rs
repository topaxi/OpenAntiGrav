//! How one voice's playhead, delay, release and end move by one output frame.

#[cfg(doc)]
use super::Mixer;
use super::RELEASE_FRAMES;

/// What a voice does on its next output frame.
pub(super) enum Gate {
    /// Its start is still delayed ([`Mixer::delay_start`]).
    Waiting,
    /// It has ended: its sound ran out, or its release did.
    Ended,
    /// It sounds, with the release fade's level.
    Sounding { fade: f32 },
}

/// The per-frame bookkeeping of one voice, shared by mixing and by [`Mixer::set_silent`]'s
/// advance so the two end a voice on the same frame. `position` is moved only by the loop's
/// wrap; the caller adds the step once it has used the frame.
pub(super) fn voice_gate(
    delay: &mut u32,
    release: &mut Option<u32>,
    position: &mut f64,
    frames: usize,
    looping: bool,
) -> Gate {
    if *delay > 0 {
        *delay -= 1;
        return Gate::Waiting;
    }
    if frames == 0 {
        return Gate::Ended;
    }
    let fade = match *release {
        None => 1.0,
        Some(0) => return Gate::Ended,
        Some(left) => {
            *release = Some(left - 1);
            left as f32 / RELEASE_FRAMES as f32
        }
    };
    if *position >= frames as f64 {
        if looping {
            // Modulo rather than reset: at a step above one frame the overshoot is real
            // time, and dropping it makes a looped bed drift slow.
            *position %= frames as f64;
        } else {
            return Gate::Ended;
        }
    }
    Gate::Sounding { fade }
}

//! The `headphones` convolver where the `binaural` feature is off: nothing can be built, so no
//! mixer ever holds one and `headphones` sounds as the rear cue.

/// Frames a headphone voice is behind a plain one. Unused without a convolver.
pub const LATENCY: usize = 513;

/// No convolver exists without the `binaural` feature.
#[derive(Debug, Clone)]
pub enum Binaural {}

impl Binaural {
    /// Always fails.
    ///
    /// # Errors
    ///
    /// Always: this build has no convolver.
    pub fn new(_sample_rate: u32) -> anyhow::Result<Self> {
        anyhow::bail!("this build has no HRTF convolver (the `binaural` feature)")
    }
}

/// One voice's place in the convolver; never made.
#[derive(Debug, Clone)]
pub(crate) struct VoiceState;

impl VoiceState {
    pub(crate) fn new() -> Self {
        Self
    }

    pub(crate) fn push(&mut self, binaural: &mut Binaural, _: f32, _: f32, _: f32) -> (f32, f32) {
        match *binaural {}
    }

    pub(crate) fn flush(&mut self, binaural: &mut Binaural, _: f32, _: f32) -> Option<(f32, f32)> {
        match *binaural {}
    }
}

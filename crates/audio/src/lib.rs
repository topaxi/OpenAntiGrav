//! Mixing and playback.
//!
//! Nothing in the simulation may depend on this crate. The arrow points the
//! same way `oag-input`'s does - the simulation owns the types read here, and
//! `scripts/check-dependency-rules.py` fails the build if that is ever
//! reversed. See `docs/architecture/workspace-layout.md`.
//!
//! The crate owns no window, no event loop and no clock. It is split by what
//! each part needs to run, the way [`oag_fx::sparks`] splits its particle state from its GPU
//! pipeline:
//!
//! - [`mixer`] is plain data: a voice pool, two buses, and the sample loop.
//!   Testable with no hardware, and identical under a real stream, the offline
//!   dump and CI.
//! - [`spatial`] is the positional law: what distance and direction do to a
//!   cue's level and its place between the speakers, recovered from the
//!   original's own emitter records. Pure arithmetic, no voice and no device.
//! - [`route`] asks what the default output is (headphones or speakers), off
//!   the frame loop, so `auto` spatial audio can follow it.
//! - [`output`] is the device: a `cpal` stream, or none at all.
//! - [`spectrum`] is a coarse, render-facing frequency analysis of what the
//!   mixer is actually producing - the input Wipeout HD/Fury's Zone
//!   visualiser needs, computed here rather than invented at the shader.
//! - [`wav`] writes rendered samples out, which is how a headless run is
//!   checked at all.
//!
//! # Audio is not the simulation
//!
//! Cues are a per-tick *output* of the simulation, like `oag_race::Outcome` and
//! `oag_physics::Evaluated` - never `World` state. Putting one in `World` would
//! move the committed hashes in `oag_core::hash`, and those are never edited to
//! make a test pass. The mixer may therefore allocate, lock and thread freely:
//! `docs/architecture/determinism.md` puts audio outside the simulation
//! explicitly.
//!
//! What the mixer *does* guarantee is that the same control sequence renders
//! the same samples, because it never reads a clock - elapsed time is whatever
//! the caller renders. That is what lets `--dump-audio` reproduce a real-time
//! run rather than approximate it.

mod adpcm;
#[cfg(feature = "binaural")]
pub mod binaural;
#[cfg(not(feature = "binaural"))]
#[path = "binaural_absent.rs"]
pub mod binaural;
pub mod limiter;
pub mod mixer;
pub mod output;
pub mod route;
pub mod spatial;
pub mod spectrum;
pub mod wav;

pub use adpcm::Adpcm;
pub use mixer::{
    Bus, CopyId, CopyLimit, GROUPS, Mixer, Modulate, Modulation, ModulatorId, MusicStream, Play,
    Sound, VoiceId, VoiceNow,
};
#[cfg(feature = "device")]
pub use output::Tap;
pub use output::{MIN_BUFFER, MixerHandle, Output, TapSpec};
pub use route::{Route, RouteKind, RouteWatcher};
pub use spatial::{
    Cone, Doppler, Emitter, LISTENER_JUMP, Listener, Placed, SpatialChoice, SpatialMode,
};
pub use spectrum::{BANDS, Spectrum};

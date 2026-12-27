//! The simulation: one `World` of plain data, an input snapshot in, a state
//! snapshot out.
//!
//! This crate is the seam the whole architecture is built around. It knows about
//! `oag-physics`, `oag-weapons` and `oag-formats` and nothing else - no renderer, no audio, no
//! windowing, no disc I/O - which is what makes a race reproducible on a machine
//! with no GPU and comparable against a trace from the original. See
//! `docs/architecture/workspace-layout.md`.
//!
//! Gameplay state is a single struct of fixed-size arrays rather than an ECS, so
//! that snapshotting a race for a replay or a golden test is one
//! `memcpy`-shaped operation and there is no scheduler whose ordering could
//! become a determinism hazard. See
//! `docs/architecture/adr/0003-no-ecs.md`.

// Run-once functions are built for size on the consoles (`docs/tools/releases.md`,
// "What a console build leaves out").
#![cfg_attr(
    any(target_os = "psp", target_os = "horizon"),
    feature(optimize_attribute)
)]

pub mod cage;
pub mod collision;
pub mod controls;
pub mod craft;
pub mod cue;
pub mod grid_walk;
pub mod handling;
pub mod hash;
pub mod input;
pub mod pad_meter;
pub mod spawn;
pub mod triggers;
pub mod weapon_shield;
pub mod world;

pub use collision::collision_world;
pub use controls::{ControlScheme, ship_controls};
pub use handling::{AirbrakeGraphics, airbrake_graphics_for, handling_for};
pub use hash::hash_world;
pub use input::{InputSnapshot, PlayerInputs};
pub use spawn::{
    GRID_COLUMN_OFFSET, GRID_ROW_PITCH, GRID_SLOTS, Pose, grid_pose, orientation_on_sample,
    rank_from_back,
};
pub use world::{
    Controller, MAX_PLAYERS, MAX_SHIPS, Ship, Transit, World, ZoneBattleField, damage_rules,
};

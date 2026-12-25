//! What `camera.rs` takes from the simulation's math, as the `crate::math` of each program
//! that compiles it.

pub use oag_core::math::{Mat4, Vec3, camera};
pub use std::{vec, vec::Vec};

/// `std` has the methods `camera.rs` calls.
pub trait F32Ext {}

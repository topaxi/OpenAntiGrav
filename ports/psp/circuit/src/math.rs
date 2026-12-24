//! What `camera.rs` takes from the simulation's math, without `std`.

pub use alloc::{vec, vec::Vec};
pub use glam::{Mat4, Vec3};

pub mod camera {
    pub use glam::camera::rh::view::look_at_mat4 as look_at;
}

pub trait F32Ext {
    fn sqrt(self) -> f32;
    fn tan(self) -> f32;
    fn rem_euclid(self, by: f32) -> f32;
}

impl F32Ext for f32 {
    fn sqrt(self) -> f32 {
        libm::sqrtf(self)
    }
    fn tan(self) -> f32 {
        libm::tanf(self)
    }
    fn rem_euclid(self, by: f32) -> f32 {
        let rest = libm::fmodf(self, by);
        if rest < 0.0 { rest + by.abs() } else { rest }
    }
}

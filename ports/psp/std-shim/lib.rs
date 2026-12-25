//! A stand-in for `std` on the PSP, built in its place by `build-std`: `core`, `alloc`, the
//! prelude and the float methods that need a maths library. No files, clocks or threads, so
//! a crate that asks for one fails to compile here. The engine's crates need no change.
//!
//! `build-psp-std.sh` copies this into a copy of the toolchain's library sources, with
//! `f32.rs`, `f64.rs`, `cmath.rs` and the prelude taken from the real `std` beside it.

#![no_std]
#![allow(internal_features, incomplete_features, unused_features)]
#![feature(
    staged_api,
    rustc_attrs,
    rustdoc_internals,
    prelude_import,
    core_intrinsics,
    core_float_math,
    allow_internal_unstable,
    needs_panic_runtime,
    cfg_select,
    f16,
    f128,
    alloc_error_handler,
    test,
    custom_test_frameworks,
    alloc_io
)]
#![stable(feature = "rust1", since = "1.0.0")]
#![needs_panic_runtime]


#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc::{borrow, boxed, ffi, fmt, format, rc, slice, str, string, vec};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::{
    any, array, assert, assert_eq, assert_ne, cell, char, clone, cmp, compile_error, concat,
    convert, debug_assert, debug_assert_eq, debug_assert_ne, default, error, hash, hint,
    intrinsics, iter, marker, matches, mem, num, ops, option, pin, primitive, ptr, result,
    stringify, todo, unimplemented, unreachable, write, writeln,
};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::{cfg, column, env, file, include, include_bytes, include_str, line, module_path};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::{i8, i16, i32, i64, isize, u8, u16, u32, u64, usize};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::{option_env, panic};

#[stable(feature = "rust1", since = "1.0.0")]
pub mod f32 {
    //! `core`'s constants; the methods are in `num_std`.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use core::f32::*;
}
#[stable(feature = "rust1", since = "1.0.0")]
pub mod f64 {
    //! `core`'s constants; the methods are in `num_std`.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use core::f64::*;
}
mod num_std {
    mod f32;
    mod f64;
}
mod sys {
    pub mod cmath;
}

#[stable(feature = "rust1", since = "1.0.0")]
pub mod collections;

#[stable(feature = "rust1", since = "1.0.0")]
pub mod sync {
    //! `alloc`'s and `core`'s. No locks.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use alloc::sync::*;
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use core::sync::atomic;
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use crate::once::OnceLock;
}

mod once;
#[stable(feature = "rust1", since = "1.0.0")]
pub mod io {
    //! `alloc`'s readers and writers, which the real `std` also hands on.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use alloc::io::*;
}
#[stable(feature = "rust1", since = "1.0.0")]
pub mod time {
    //! `Duration`, and a wall clock that is only a name: nothing here can read one.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use core::time::Duration;

    /// A point in time, as a gzip header stores it.
    #[stable(feature = "rust1", since = "1.0.0")]
    #[derive(Debug, Clone, Copy)]
    pub struct SystemTime(Duration);

    /// 1970.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const UNIX_EPOCH: SystemTime = SystemTime(Duration::ZERO);

    #[stable(feature = "rust1", since = "1.0.0")]
    impl core::ops::Add<Duration> for SystemTime {
        type Output = SystemTime;
        fn add(self, by: Duration) -> SystemTime {
            SystemTime(self.0 + by)
        }
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
pub mod path;
#[stable(feature = "rust1", since = "1.0.0")]
pub mod backtrace {
    //! Named by `thiserror`; nothing takes one.
    #[stable(feature = "rust1", since = "1.0.0")]
    #[derive(Debug)]
    pub struct Backtrace;
}

pub mod prelude;

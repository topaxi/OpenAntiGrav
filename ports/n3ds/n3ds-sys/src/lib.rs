//! The system calls newlib, `libctru` and `std` leave to the program on the 3DS. The file layer
//! is plain Rust over the device table, so a PC tests it with a made-up device; `edge` is the C
//! face of it on the console.

pub mod abi;
pub mod device;
pub mod dir;
pub mod files;
pub mod handles;
pub mod heap;
pub mod lock;
pub mod path;

#[cfg(target_os = "horizon")]
mod edge;

//! The `sceSasCore` calls the race's sound makes, declared from the PSP's public homebrew
//! documentation; each import's number is the first four bytes of its name's SHA-1, the
//! first byte lowest. `build-race.sh` adds this file to the patched `psp` crate.

use crate::eabi::{i5, i6};
use paste::paste;

use core::ffi::c_void;

psp_extern! {
    #![name = "sceSasCore"]
    #![flags = 0x4009]
    #![version = (0x00, 0x00)]

    #[psp(0x42778A9F, i5)]
    pub fn __sceSasInit(core: *mut c_void, grain: i32, voices: i32, mode: i32, rate: i32) -> i32;

    #[psp(0xA3589D81)]
    pub fn __sceSasCore(core: *mut c_void, out: *mut i16) -> i32;

    #[psp(0x99944089, i5)]
    pub fn __sceSasSetVoice(core: *mut c_void, voice: i32, vag: *const u8, size: i32, looping: i32) -> i32;

    #[psp(0xAD84D37F)]
    pub fn __sceSasSetPitch(core: *mut c_void, voice: i32, pitch: i32) -> i32;

    #[psp(0x440CA7D8, i6)]
    pub fn __sceSasSetVolume(core: *mut c_void, voice: i32, left: i32, right: i32, wet_left: i32, wet_right: i32) -> i32;

    #[psp(0x76F01ACA)]
    pub fn __sceSasSetKeyOn(core: *mut c_void, voice: i32) -> i32;

    #[psp(0xA0CF2FA4)]
    pub fn __sceSasSetKeyOff(core: *mut c_void, voice: i32) -> i32;

    #[psp(0xCBCD4F79)]
    pub fn __sceSasSetSimpleADSR(core: *mut c_void, voice: i32, attack_decay: i32, sustain_release: i32) -> i32;

    #[psp(0x68A46B95)]
    pub fn __sceSasGetEndFlag(core: *mut c_void) -> i32;
}
